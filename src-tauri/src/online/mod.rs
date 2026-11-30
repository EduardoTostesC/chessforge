mod http;
mod providers;
mod storage;

use std::{
    future::Future,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tokio::sync::{oneshot, watch};

use crate::{
    background,
    catalog::{self, GameInput, GameResult, SourceGame},
    persistence::MAX_PGN_BYTES,
    AppResult,
};

const CANCELLED: &str = "Sincronização cancelada.";
const MAX_BATCH: usize = 20;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Chesscom,
    Lichess,
}

impl Platform {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Chesscom => "chesscom",
            Self::Lichess => "lichess",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Chesscom => "Chess.com",
            Self::Lichess => "Lichess",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    platform: Platform,
    username: String,
    full_history: bool,
}

fn username(input: &str) -> AppResult<String> {
    let name = input.trim();
    if !(1..=50).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || !name.bytes().any(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("Informe um nome de usuário com letras, números, hífen ou sublinhado.".into());
    }
    Ok(name.to_ascii_lowercase())
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub inserted: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub rejected: usize,
    pub cached_archives: usize,
    pub cancelled: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Update {
    Started {
        run: u32,
    },
    Status {
        text: String,
    },
    Validate {
        run: u32,
        batch: u32,
        pgns: Vec<String>,
    },
    Progress {
        counts: SyncReport,
    },
}

type Validated = Vec<Option<GameInput>>;

struct Pending {
    sequence: u32,
    reply: oneshot::Sender<Validated>,
}

struct Active {
    run: u32,
    stop: watch::Sender<bool>,
    pending: Option<Pending>,
}

#[derive(Default)]
struct Runs {
    sequence: u32,
    active: Option<Active>,
}

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Clone, Default)]
pub struct SyncState(Arc<(Mutex<Runs>, Condvar)>);

impl SyncState {
    fn reserve(
        &self,
        path: PathBuf,
        platform: Platform,
        updates: Channel<Update>,
    ) -> AppResult<Job> {
        let mut state = lock_or_recover(&self.0 .0);
        if state.active.is_some() {
            return Err("Já existe uma sincronização em andamento.".into());
        }
        let (stop, cancelled) = watch::channel(false);
        state.sequence = state.sequence.wrapping_add(1);
        let run = state.sequence;
        state.active = Some(Active {
            run,
            stop,
            pending: None,
        });
        Ok(Job {
            owner: self.clone(),
            run,
            batch: 0,
            path,
            platform,
            updates,
            cancelled,
            counts: SyncReport::default(),
        })
    }

    pub fn cancel(&self, run: u32) {
        if let Some(active) = lock_or_recover(&self.0 .0)
            .active
            .as_ref()
            .filter(|active| active.run == run)
        {
            let _ = active.stop.send(true);
        }
    }

    pub fn shutdown(&self) {
        let (runs, finished) = &*self.0;
        let guard = lock_or_recover(runs);
        if let Some(active) = guard.active.as_ref() {
            let _ = active.stop.send(true);
        }
        let _ = finished.wait_timeout_while(guard, Duration::from_secs(2), |s| s.active.is_some());
    }

    pub fn validated(&self, run: u32, batch: u32, rows: Validated) -> AppResult<()> {
        if rows.len() > MAX_BATCH {
            return Err("Lote de validação maior que o esperado.".into());
        }
        let mut state = lock_or_recover(&self.0 .0);
        let active = state
            .active
            .as_mut()
            .filter(|active| active.run == run && !*active.stop.borrow())
            .ok_or("A sincronização já foi encerrada.")?;
        if active
            .pending
            .as_ref()
            .is_none_or(|pending| pending.sequence != batch)
        {
            return Err("Lote de sincronização já recebido ou desconhecido.".into());
        }
        active
            .pending
            .take()
            .unwrap()
            .reply
            .send(rows)
            .map_err(|_| "A sincronização já foi encerrada.".into())
    }

    pub async fn sync(
        &self,
        path: PathBuf,
        request: SyncRequest,
        updates: Channel<Update>,
    ) -> AppResult<SyncReport> {
        let name = username(&request.username)?;
        let mut job = self.reserve(path, request.platform, updates)?;
        job.send(Update::Started { run: job.run })?;
        let transport = http::Transport::new()?;
        let result = match request.platform {
            Platform::Chesscom => {
                providers::chesscom(&mut job, &transport, &name, request.full_history).await
            }
            Platform::Lichess => {
                providers::lichess(&mut job, &transport, &name, request.full_history).await
            }
        };
        if let Err(error) = result {
            if error != CANCELLED {
                return Err(error);
            }
            job.counts.cancelled = true;
        }
        Ok(job.counts)
    }
}

struct Record {
    pgn: String,
    source: SourceGame,
}

struct Job {
    owner: SyncState,
    run: u32,
    batch: u32,
    path: PathBuf,
    platform: Platform,
    updates: Channel<Update>,
    cancelled: watch::Receiver<bool>,
    counts: SyncReport,
}

impl Drop for Job {
    fn drop(&mut self) {
        let (runs, finished) = &*self.owner.0;
        let mut state = lock_or_recover(runs);
        if state
            .active
            .as_ref()
            .is_some_and(|active| active.run == self.run)
        {
            state.active = None;
            finished.notify_all();
        }
    }
}

impl Job {
    fn send(&self, update: Update) -> AppResult<()> {
        self.updates
            .send(update)
            .map_err(|_| "A janela de sincronização foi encerrada.".into())
    }

    fn status(&self, text: String) -> AppResult<()> {
        self.send(Update::Status { text })
    }

    fn progress(&self) -> AppResult<()> {
        self.send(Update::Progress {
            counts: self.counts,
        })
    }

    fn check_cancel(&self) -> AppResult<()> {
        if *self.cancelled.borrow() {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    async fn interrupt<F: Future>(&mut self, operation: F) -> AppResult<F::Output> {
        self.check_cancel()?;
        tokio::select! {
            biased;
            _ = self.cancelled.wait_for(|cancelled| *cancelled) => Err(CANCELLED.into()),
            result = operation => Ok(result),
        }
    }

    async fn local<T, F>(&self, operation: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce(PathBuf) -> AppResult<T> + Send + 'static,
    {
        let path = self.path.clone();
        background(move || operation(path)).await
    }

    async fn save(&mut self, records: Vec<Record>) -> AppResult<()> {
        self.check_cancel()?;
        if records.is_empty() {
            return self.progress();
        }

        // Pré-filtra identidades remotas já salvas ou excluídas (tombstones) antes do Web Worker.
        let platform = self.platform.key();
        let ids: Vec<String> = records
            .iter()
            .map(|row| row.source.external_id.clone())
            .collect();
        let known = self
            .local(move |path| catalog::existing_source_ids(&path, platform, &ids))
            .await?;
        let mut unseen = Vec::with_capacity(records.len());
        for record in records {
            if known.active.contains(&record.source.external_id) {
                self.counts.duplicates += 1;
            } else if known.deleted.contains(&record.source.external_id) {
                self.counts.skipped += 1;
            } else {
                unseen.push(record);
            }
        }
        if unseen.is_empty() {
            return self.progress();
        }

        self.batch += 1;
        let (sender, receiver) = oneshot::channel();
        {
            let mut state = lock_or_recover(&self.owner.0 .0);
            state.active.as_mut().unwrap().pending = Some(Pending {
                sequence: self.batch,
                reply: sender,
            });
        }
        self.send(Update::Validate {
            run: self.run,
            batch: self.batch,
            pgns: unseen.iter().map(|row| row.pgn.clone()).collect(),
        })?;

        let rows = self
            .interrupt(tokio::time::timeout(Duration::from_secs(60), receiver))
            .await?
            .map_err(|_| "A validação do lote não respondeu.")?
            .map_err(|_| "A validação do lote foi interrompida.")?;
        if rows.len() != unseen.len() {
            return Err("A validação retornou uma quantidade inesperada de partidas.".into());
        }

        let mut games = Vec::new();
        for (row, record) in rows.into_iter().zip(unseen) {
            match row {
                Some(game) if game.pgn != record.pgn => {
                    return Err("O PGN validado mudou durante a importação.".into())
                }
                Some(game) if !matches!(game.result, GameResult::Unfinished) => {
                    games.push((game, record.source))
                }
                _ => self.counts.rejected += 1,
            }
        }
        self.check_cancel()?;
        if !games.is_empty() {
            // Aguarda a conclusão da transação antes de confirmar o cancelamento.
            let counts = self
                .local(move |path| catalog::import_remote(&path, platform, games))
                .await?;
            self.counts.inserted += counts.inserted;
            self.counts.duplicates += counts.duplicates;
            self.counts.skipped += counts.skipped;
            self.counts.rejected += counts.rejected;
        }
        self.progress()
    }
}

#[derive(Default)]
struct Batch {
    records: Vec<Record>,
    bytes: usize,
}

impl Batch {
    async fn push(&mut self, job: &mut Job, mut record: Record) -> AppResult<()> {
        record.pgn = record
            .pgn
            .trim()
            .trim_start_matches('\u{feff}')
            .trim_start()
            .to_string();
        let size = record.pgn.len();
        if size == 0 || size > MAX_PGN_BYTES {
            job.counts.rejected += 1;
            return Ok(());
        }
        if self.records.len() >= MAX_BATCH || self.bytes + size > MAX_BYTES {
            self.flush(job).await?;
        }
        self.bytes += size;
        self.records.push(record);
        Ok(())
    }

    async fn flush(&mut self, job: &mut Job) -> AppResult<()> {
        self.bytes = 0;
        job.save(std::mem::take(&mut self.records)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_normalize_without_allowing_url_components() {
        assert_eq!(username("  User-01_ok ").unwrap(), "user-01_ok");
        for input in ["../alice", "alice?x=1", "me@lichess.org", "%2F", "", "_"] {
            assert!(username(input).is_err(), "{input}");
        }
    }

    #[tokio::test]
    async fn rejects_stale_replies_and_cancels_pending_work_before_releasing_the_slot() {
        let state = SyncState::default();
        let mut job = state
            .reserve(PathBuf::new(), Platform::Lichess, Channel::new(|_| Ok(())))
            .unwrap();
        assert!(state
            .reserve(PathBuf::new(), Platform::Chesscom, Channel::new(|_| Ok(())))
            .is_err());
        let (sender, receiver) = oneshot::channel();
        lock_or_recover(&state.0 .0)
            .active
            .as_mut()
            .unwrap()
            .pending = Some(Pending {
            sequence: 3,
            reply: sender,
        });
        assert!(state.validated(job.run, 2, vec![]).is_err());
        state.validated(job.run, 3, vec![]).unwrap();
        assert!(receiver.await.unwrap().is_empty());
        let clone = state.clone();
        let run = job.run;
        tokio::spawn(async move { clone.cancel(run) });
        assert_eq!(
            job.interrupt(std::future::pending::<()>()).await,
            Err(CANCELLED.into())
        );
        assert!(state.validated(run, 3, vec![]).is_err());
        drop(job);
        assert!(state
            .reserve(PathBuf::new(), Platform::Lichess, Channel::new(|_| Ok(())))
            .is_ok());
    }
}
