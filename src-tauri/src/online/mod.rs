mod http;
mod providers;
pub mod storage;

use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::Duration,
};

use rusqlite::TransactionBehavior;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tokio::sync::{oneshot, watch};

use crate::{
    background,
    catalog::{self, GameInput, GameResult, SourceGame},
    normalization::{now_utc_ms, NormalizedModality},
    persistence::{connect, db_error, MAX_PGN_BYTES},
    profiles::{
        detect_player_color, find_account_by_platform_username, mark_account_synced, GameOwnership,
    },
    AppResult,
};

const CANCELLED: &str = "Sincronização cancelada.";
const MAX_BATCH: usize = 20;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Chesscom,
    Lichess,
}

impl Platform {
    pub fn key(self) -> &'static str {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncMode {
    Incremental,
    Full,
    Reconcile,
    Startup,
}

impl SyncMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Incremental => "incremental",
            Self::Full => "full",
            Self::Reconcile => "reconcile",
            Self::Startup => "startup",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    pub platform: Platform,
    pub username: String,
    #[serde(default)]
    pub full_history: bool,
    #[serde(default)]
    pub account_id: Option<i64>,
    #[serde(default)]
    pub mode: Option<SyncMode>,
    #[serde(default)]
    pub resume_run_id: Option<i64>,
    #[serde(default)]
    pub modalities: Option<Vec<NormalizedModality>>,
}

pub fn validate_username(input: &str) -> AppResult<String> {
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
    #[allow(clippy::too_many_arguments)]
    fn reserve(
        &self,
        path: PathBuf,
        platform: Platform,
        username: String,
        account_id: Option<i64>,
        profile_id: Option<i64>,
        db_run_id: Option<i64>,
        modalities: Option<Vec<NormalizedModality>>,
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
            db_run_id,
            batch: 0,
            path,
            platform,
            username,
            account_id,
            profile_id,
            modalities,
            resume_cursor: String::new(),
            last_status: String::new(),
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
        let name = validate_username(&request.username)?;
        let mode = request.mode.unwrap_or(if request.full_history {
            SyncMode::Full
        } else {
            SyncMode::Incremental
        });

        // Resolve conta vinculada (se existir) e cursor de retomada (se solicitado).
        let lookup_path = path.clone();
        let platform_key = request.platform.key().to_owned();
        let lookup_name = name.clone();
        let resume_id = request.resume_run_id;
        let requested_account = request.account_id;
        let (account_id, profile_id, resume_cursor) = background(move || {
            let mut conn = connect(&lookup_path)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Deferred)
                .map_err(db_error)?;
            let linked = find_account_by_platform_username(&tx, &platform_key, &lookup_name)?;
            let acc_id = requested_account.or_else(|| linked.as_ref().map(|m| m.account_id));
            let prof_id = linked.map(|m| m.profile_id);
            drop(tx);
            let cursor = if let Some(id) = resume_id {
                storage::sync_run_by_id(&lookup_path, id)?
                    .filter(|r| {
                        r.platform == platform_key
                            && r.username == lookup_name
                            && !r.resume_cursor.is_empty()
                    })
                    .map(|r| r.resume_cursor)
            } else {
                None
            };
            Ok((acc_id, prof_id, cursor))
        })
        .await?;

        let started_at_ms = now_utc_ms();
        let run_path = path.clone();
        let run_plat = request.platform.key().to_owned();
        let run_name = name.clone();
        let run_mode = mode.as_str().to_owned();
        let db_run_id = background(move || {
            storage::start_sync_run(
                &run_path,
                account_id,
                &run_plat,
                &run_name,
                &run_mode,
                started_at_ms,
            )
        })
        .await?;

        let mut job = self.reserve(
            path.clone(),
            request.platform,
            name.clone(),
            account_id,
            profile_id,
            Some(db_run_id),
            request.modalities,
            updates,
        )?;
        job.send(Update::Started { run: job.run })?;
        let transport = http::Transport::new()?;
        let result = match request.platform {
            Platform::Chesscom => {
                providers::chesscom(&mut job, &transport, &name, mode, resume_cursor.as_deref())
                    .await
            }
            Platform::Lichess => {
                providers::lichess(&mut job, &transport, &name, mode, resume_cursor.as_deref())
                    .await
            }
        };

        let finished_at_ms = now_utc_ms();
        match result {
            Ok(()) => {
                let counts = job.counts;
                let msg = if job.last_status.is_empty() {
                    "Sincronização concluída.".to_owned()
                } else {
                    job.last_status.clone()
                };
                let _ = job
                    .local(move |p| {
                        storage::finish_sync_run(
                            &p,
                            db_run_id,
                            "completed",
                            counts,
                            "",
                            &msg,
                            "",
                            finished_at_ms,
                        )?;
                        if let Some(acc_id) = account_id {
                            mark_account_synced(
                                &p,
                                acc_id,
                                finished_at_ms,
                                matches!(mode, SyncMode::Reconcile | SyncMode::Full),
                            )?;
                        }
                        Ok(())
                    })
                    .await;
                Ok(job.counts)
            }
            Err(error) if error == CANCELLED => {
                job.counts.cancelled = true;
                let counts = job.counts;
                let cursor = job.resume_cursor.clone();
                let _ = job
                    .local(move |p| {
                        storage::finish_sync_run(
                            &p,
                            db_run_id,
                            "cancelled",
                            counts,
                            &cursor,
                            "Sincronização cancelada.",
                            "",
                            finished_at_ms,
                        )
                    })
                    .await;
                Ok(job.counts)
            }
            Err(error) => {
                let counts = job.counts;
                let cursor = job.resume_cursor.clone();
                let err_copy = error.clone();
                let _ = job
                    .local(move |p| {
                        storage::finish_sync_run(
                            &p,
                            db_run_id,
                            "failed",
                            counts,
                            &cursor,
                            "Sincronização interrompida.",
                            &err_copy,
                            finished_at_ms,
                        )
                    })
                    .await;
                Err(error)
            }
        }
    }
}

pub(crate) struct Record {
    pub pgn: String,
    pub source: SourceGame,
}

struct Job {
    owner: SyncState,
    run: u32,
    db_run_id: Option<i64>,
    batch: u32,
    path: PathBuf,
    platform: Platform,
    username: String,
    account_id: Option<i64>,
    profile_id: Option<i64>,
    modalities: Option<Vec<NormalizedModality>>,
    resume_cursor: String,
    last_status: String,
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

    fn status(&mut self, text: String) -> AppResult<()> {
        self.last_status = text.clone();
        self.send(Update::Status { text })
    }

    fn set_resume_cursor(&mut self, cursor: String) {
        self.resume_cursor = cursor;
    }

    async fn progress(&self) -> AppResult<()> {
        if let Some(db_run_id) = self.db_run_id {
            let counts = self.counts;
            let cursor = self.resume_cursor.clone();
            let msg = self.last_status.clone();
            let _ = self
                .local(move |p| {
                    storage::update_sync_run_progress(&p, db_run_id, counts, &cursor, &msg)
                })
                .await;
        }
        self.send(Update::Progress {
            counts: self.counts,
        })
    }

    async fn record_rejected(
        &self,
        external_id: String,
        source_url: String,
        raw_pgn: String,
        reason: String,
    ) {
        let db_run_id = self.db_run_id;
        let account_id = self.account_id;
        let platform = self.platform.key().to_owned();
        let username = self.username.clone();
        let _ = self
            .local(move |p| {
                storage::record_rejected_game(
                    &p,
                    db_run_id,
                    account_id,
                    &platform,
                    &username,
                    &external_id,
                    &source_url,
                    &raw_pgn,
                    &reason,
                )
            })
            .await;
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
            return self.progress().await;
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
        let mut max_committed_ts: Option<i64> = None;
        for record in records {
            if let Some(ts) = record.source.started_at_ms.or(record.source.played_at_ms) {
                max_committed_ts = Some(max_committed_ts.map_or(ts, |curr| curr.max(ts)));
            }
            if known.active.contains(&record.source.external_id) {
                self.counts.duplicates += 1;
            } else if known.deleted.contains(&record.source.external_id) {
                self.counts.skipped += 1;
            } else {
                unseen.push(record);
            }
        }
        if unseen.is_empty() {
            if self.platform == Platform::Lichess {
                if let Some(ts) = max_committed_ts {
                    self.set_resume_cursor(format!("since:{ts}"));
                }
            }
            return self.progress().await;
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
        for (row, mut record) in rows.into_iter().zip(unseen) {
            match row {
                Some(game) if game.pgn != record.pgn => {
                    return Err("O PGN validado mudou durante a importação.".into())
                }
                Some(game) if !matches!(game.result, GameResult::Unfinished) => {
                    // Associa automaticamente conta, perfil, propriedade e cor do jogador.
                    record.source.account_id = self.account_id;
                    record.source.profile_id = self.profile_id;
                    record.source.player_color =
                        detect_player_color(&game.white, &game.black, &self.username);
                    record.source.ownership = Some(if self.profile_id.is_some() {
                        GameOwnership::Personal
                    } else {
                        GameOwnership::Opponent
                    });
                    games.push((game, record.source));
                }
                Some(_) => {
                    self.record_rejected(
                        record.source.external_id,
                        record.source.source_url.unwrap_or_default(),
                        record.pgn,
                        "Partida sem resultado final (em andamento ou incompleta).".into(),
                    )
                    .await;
                    self.counts.rejected += 1;
                }
                None => {
                    self.record_rejected(
                        record.source.external_id,
                        record.source.source_url.unwrap_or_default(),
                        record.pgn,
                        "PGN inválido, fora do xadrez clássico ou sem lances válidos.".into(),
                    )
                    .await;
                    self.counts.rejected += 1;
                }
            }
        }
        self.check_cancel()?;
        if !games.is_empty() {
            // Aguarda a conclusão da transação antes de confirmar o cancelamento ou atualizar cursor.
            let counts = self
                .local(move |path| catalog::import_remote(&path, platform, games))
                .await?;
            self.counts.inserted += counts.inserted;
            self.counts.duplicates += counts.duplicates;
            self.counts.skipped += counts.skipped;
            self.counts.rejected += counts.rejected;
        }
        if self.platform == Platform::Lichess {
            if let Some(ts) = max_committed_ts {
                self.set_resume_cursor(format!("since:{ts}"));
            }
        }
        self.progress().await
    }
}

pub fn retry_rejected_game(
    path: &Path,
    rejected_id: i64,
    validated_game: Option<GameInput>,
) -> AppResult<bool> {
    let Some(entry) = storage::get_rejected_game(path, rejected_id)? else {
        return Err("Registro rejeitado não encontrado.".into());
    };
    let Some(game) = validated_game else {
        storage::bump_rejected_game_error(
            path,
            rejected_id,
            "Nova tentativa falhou: PGN continua inválido na validação local.",
        )?;
        return Ok(false);
    };

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(db_error)?;
    let linked = find_account_by_platform_username(&tx, &entry.platform, &entry.username)?;
    drop(tx);

    let source = SourceGame {
        external_id: entry.external_id.clone(),
        source_url: (!entry.source_url.is_empty()).then_some(entry.source_url.clone()),
        account_id: entry
            .account_id
            .or_else(|| linked.as_ref().map(|m| m.account_id)),
        profile_id: linked.as_ref().map(|m| m.profile_id),
        player_color: detect_player_color(&game.white, &game.black, &entry.username),
        ownership: Some(if linked.is_some() {
            GameOwnership::Personal
        } else {
            GameOwnership::Opponent
        }),
        ..Default::default()
    };

    let report = catalog::import_remote(path, &entry.platform, vec![(game, source)])?;
    if report.inserted > 0 || report.duplicates > 0 {
        storage::resolve_rejected_game(path, rejected_id)?;
        Ok(true)
    } else {
        storage::bump_rejected_game_error(
            path,
            rejected_id,
            "Nova tentativa falhou na revalidação nativa (cozy-chess) ou registro está em tombstone.",
        )?;
        Ok(false)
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
            job.record_rejected(
                record.source.external_id,
                record.source.source_url.unwrap_or_default(),
                String::new(),
                "PGN vazio ou acima do limite de 256 KiB.".into(),
            )
            .await;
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
        assert_eq!(validate_username("  User-01_ok ").unwrap(), "user-01_ok");
        for input in ["../alice", "alice?x=1", "me@lichess.org", "%2F", "", "_"] {
            assert!(validate_username(input).is_err(), "{input}");
        }
    }

    #[tokio::test]
    async fn rejects_stale_replies_and_cancels_pending_work_before_releasing_the_slot() {
        let state = SyncState::default();
        let mut job = state
            .reserve(
                PathBuf::new(),
                Platform::Lichess,
                "alice".into(),
                None,
                None,
                None,
                None,
                Channel::new(|_| Ok(())),
            )
            .unwrap();
        assert!(state
            .reserve(
                PathBuf::new(),
                Platform::Chesscom,
                "alice".into(),
                None,
                None,
                None,
                None,
                Channel::new(|_| Ok(()))
            )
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
            .reserve(
                PathBuf::new(),
                Platform::Lichess,
                "alice".into(),
                None,
                None,
                None,
                None,
                Channel::new(|_| Ok(()))
            )
            .is_ok());
    }
}
