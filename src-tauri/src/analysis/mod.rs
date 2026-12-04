pub mod cache;
pub mod metrics;
pub mod pgn_export;
pub mod pgn_parser;

use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    engine::{Analysis, EngineSlot, Options, PositionHistory, SearchPriority, SearchRequest},
    persistence, AppResult,
};

use self::{
    cache::{
        AnalysisBudget, AnalysisQueueJob, CacheKeyInput, CacheStats, GameAnalysisDetail,
        SaveGameAnalysisInput,
    },
    metrics::{evaluate_ply, summarize_game_metrics, EvaluatePlyInput, ANALYSIS_ALGO_VERSION},
    pgn_parser::{parse_pgn_mainline, positional_fen_key},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueAnalysisRequest {
    pub game_ids: Vec<i64>,
    pub profile_name: String,
    pub options: Options,
    #[serde(default)]
    pub force_reprocess: bool,
    #[serde(default)]
    pub prioritize: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub paused: bool,
    pub interactive_preempted: bool,
    pub active_job_id: Option<i64>,
    pub active_game_id: Option<i64>,
    pub active_ply: usize,
    pub active_total_plies: usize,
    pub jobs: Vec<AnalysisQueueJob>,
    pub cache_stats: CacheStats,
    pub algo_version: String,
}

/// Parâmetros de uma análise lance a lance de uma partida do catálogo.
#[derive(Clone, Copy, Debug)]
pub struct GameAnalysisJob<'a> {
    pub executable: &'a str,
    pub game_id: i64,
    pub profile_name: &'a str,
    pub options: Options,
    pub force_reprocess: bool,
    pub priority: SearchPriority,
}

/// Executa análise completa lance a lance de uma partida do catálogo, usando cache persistente,
/// reutilizando a sessão UCI persistente e respeitando cancelamento/preempção interativa.
pub fn analyze_game_with_engine(
    db_path: &Path,
    engine: &EngineSlot,
    job: &GameAnalysisJob<'_>,
    cancel: &Arc<AtomicBool>,
    mut on_ply_progress: impl FnMut(usize, usize),
) -> AppResult<GameAnalysisDetail> {
    let GameAnalysisJob {
        executable,
        game_id,
        profile_name,
        options,
        force_reprocess,
        priority,
    } = *job;
    options.validate()?;
    let identity = engine.probe_identity(executable)?;
    let nnue = identity.nnue_network.as_deref().unwrap_or("");
    let budget = AnalysisBudget::from_options(profile_name, options);

    if !force_reprocess
        && cache::has_matching_completed_analysis(
            db_path,
            game_id,
            &identity.engine_name,
            nnue,
            &budget,
        )?
    {
        if let Some(existing) = cache::load_game_analysis(db_path, game_id)? {
            return Ok(existing);
        }
    }

    let pgn = cache::load_game_pgn_for_analysis(db_path, game_id)?;
    let parsed = parse_pgn_mainline(&pgn)?;
    let total_plies = parsed.plies.len();

    let started = Instant::now();
    // Avaliamos N+1 posições: posição inicial (índice 0) + após cada meio-lance (1..=N).
    let mut position_evals: Vec<Option<Analysis>> = vec![None; total_plies + 1];
    let mut cache_hits = 0u32;
    let mut total_nodes = 0u64;
    let mut cancelled_midway = false;
    let mut first_new_game = true;

    for pos_idx in 0..=total_plies {
        if cancel.load(Ordering::SeqCst) {
            cancelled_midway = true;
            break;
        }
        // Em modo segundo plano, cede imediatamente se o usuário pediu análise interativa na mesa.
        if priority == SearchPriority::Background {
            while engine.has_interactive_demand() {
                if cancel.load(Ordering::SeqCst) {
                    cancelled_midway = true;
                    break;
                }
                thread::sleep(Duration::from_millis(40));
            }
            if cancelled_midway {
                break;
            }
        }

        let (fen, halfmove, hist_fp) = if pos_idx == 0 {
            if let Some(first) = parsed.plies.first() {
                (
                    first.fen_before.clone(),
                    first.halfmove_before,
                    first.history_fingerprint_before.clone(),
                )
            } else {
                let pos_key = positional_fen_key(&parsed.root_fen);
                (
                    parsed.root_fen.clone(),
                    pgn_parser::fen_halfmove_clock(&parsed.root_fen),
                    pgn_parser::compute_history_fingerprint(&[pos_key]),
                )
            }
        } else {
            let ply = &parsed.plies[pos_idx - 1];
            (
                ply.fen_after.clone(),
                ply.halfmove_after,
                ply.history_fingerprint_after.clone(),
            )
        };

        let pos_key = positional_fen_key(&fen);
        let cache_input = CacheKeyInput {
            position_fen: &pos_key,
            halfmove_clock: halfmove,
            history_fingerprint: &hist_fp,
            engine_name: &identity.engine_name,
            nnue_network: nnue,
            options,
            budget: &budget,
            algo_version: ANALYSIS_ALGO_VERSION,
        };
        let (cache_key, _, _) = cache::compute_cache_key(&cache_input);

        if let Some(cached) = cache::lookup_cached_eval(db_path, &cache_key)? {
            cache_hits += 1;
            total_nodes = total_nodes.saturating_add(cached.nodes.unwrap_or(0));
            position_evals[pos_idx] = Some(cached);
            on_ply_progress(pos_idx, total_plies);
            continue;
        }

        let history = if pos_idx == 0 {
            None
        } else {
            Some(PositionHistory {
                root_fen: parsed.root_fen.clone(),
                moves: parsed.uci_moves[..pos_idx].to_vec(),
            })
        };

        // Se uma análise interativa interromper a posição de fundo, aguardamos e tentamos novamente a mesma posição.
        let mut attempts = 0u8;
        let eval_result = loop {
            attempts += 1;
            let res = engine.search(SearchRequest {
                request_id: None,
                executable: executable.to_owned(),
                fen: fen.clone(),
                history: history.clone(),
                options,
                priority,
                new_game: first_new_game,
                external_cancel: Some(Arc::clone(cancel)),
                on_event: None,
            });
            first_new_game = false;
            match res {
                Ok(analysis) => break Ok(analysis),
                Err(err)
                    if err == "Análise cancelada."
                        && priority == SearchPriority::Background
                        && !cancel.load(Ordering::SeqCst)
                        && attempts < 4 =>
                {
                    // Foi preemptada por análise interativa; espera a interativa concluir e retoma!
                    while engine.has_interactive_demand() && !cancel.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(50));
                    }
                    if cancel.load(Ordering::SeqCst) {
                        break Err("Análise cancelada.".into());
                    }
                }
                Err(err) => break Err(err),
            }
        };

        match eval_result {
            Ok(analysis) => {
                total_nodes = total_nodes.saturating_add(analysis.nodes.unwrap_or(0));
                let _ = cache::store_cached_eval(db_path, &cache_input, &analysis);
                position_evals[pos_idx] = Some(analysis);
                on_ply_progress(pos_idx, total_plies);
            }
            Err(err) if err == "Análise cancelada." => {
                cancelled_midway = true;
                break;
            }
            Err(err) => {
                return Err(err);
            }
        }
    }

    let mut ply_evals = Vec::with_capacity(total_plies);
    for (idx, ply) in parsed.plies.iter().enumerate() {
        let before = position_evals[idx].as_ref();
        let after = position_evals[idx + 1].as_ref();
        ply_evals.push(evaluate_ply(EvaluatePlyInput {
            ply: ply.ply,
            side: ply.side,
            move_uci: &ply.move_uci,
            move_san: &ply.move_san,
            fen_before: &ply.fen_before,
            fen_after: &ply.fen_after,
            analysis_before: before,
            analysis_after: after,
            clock_sec: ply.clock_sec,
            time_spent_sec: ply.time_spent_sec,
        }));
    }

    let summary = summarize_game_metrics(&ply_evals);
    let status = if cancelled_midway {
        if summary.evaluated_plies > 0 {
            "partial"
        } else {
            "cancelled"
        }
    } else if summary.evaluated_plies < summary.total_plies {
        "partial"
    } else {
        "completed"
    };

    cache::save_game_analysis(
        db_path,
        &SaveGameAnalysisInput {
            game_id,
            engine_name: &identity.engine_name,
            nnue_network: nnue,
            profile_name,
            options,
            budget: &budget,
            status,
            summary: &summary,
            moves: &ply_evals,
            elapsed_ms: started.elapsed().as_millis() as u64,
            total_nodes,
            cache_hits,
            error_message: "",
        },
    )?;

    let detail = cache::load_game_analysis(db_path, game_id)?
        .ok_or_else(|| "Falha ao recarregar análise persistida da partida.".to_string())?;
    let _ = crate::intelligence::indexer::index_game_analysis(db_path, &detail);
    Ok(detail)
}

// ============================================================================
// Fila persistente de processamento em segundo plano
// ============================================================================

struct QueueRuntime {
    db_path: Option<PathBuf>,
    paused: bool,
    shutdown: bool,
    worker_started: bool,
    active_job_id: Option<i64>,
    active_game_id: Option<i64>,
    active_ply: usize,
    active_total_plies: usize,
    active_cancel: Option<Arc<AtomicBool>>,
}

struct QueueInner {
    engine: EngineSlot,
    state: Mutex<QueueRuntime>,
    wake: Condvar,
    worker: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Clone)]
pub struct AnalysisQueueState {
    inner: Arc<QueueInner>,
}

impl AnalysisQueueState {
    pub fn new(engine: EngineSlot) -> Self {
        Self {
            inner: Arc::new(QueueInner {
                engine,
                state: Mutex::new(QueueRuntime {
                    db_path: None,
                    paused: false,
                    shutdown: false,
                    worker_started: false,
                    active_job_id: None,
                    active_game_id: None,
                    active_ply: 0,
                    active_total_plies: 0,
                    active_cancel: None,
                }),
                wake: Condvar::new(),
                worker: Mutex::new(None),
            }),
        }
    }

    pub fn ensure_started(&self, db_path: &Path) {
        let mut guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if guard.db_path.is_none() {
            let _ = cache::recover_interrupted_jobs(db_path);
            guard.db_path = Some(db_path.to_path_buf());
        }
        if !guard.worker_started && !guard.shutdown {
            guard.worker_started = true;
            let inner = Arc::clone(&self.inner);
            let handle = thread::Builder::new()
                .name("chessforge-analysis-queue".into())
                .spawn(move || queue_worker_loop(inner))
                .expect("falha ao iniciar worker da fila de análise");
            *self
                .inner
                .worker
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = Some(handle);
        }
        self.inner.wake.notify_all();
    }

    pub fn enqueue(&self, db_path: &Path, request: EnqueueAnalysisRequest) -> AppResult<usize> {
        request.options.validate()?;
        self.ensure_started(db_path);
        let boost = if request.prioritize {
            1_000_000_000_000i64
        } else {
            0
        };
        let count = cache::enqueue_games(
            db_path,
            &request.game_ids,
            &request.profile_name,
            request.options,
            request.force_reprocess,
            boost,
        )?;
        self.inner.wake.notify_all();
        Ok(count)
    }

    pub fn enqueue_unanalyzed(
        &self,
        db_path: &Path,
        profile_name: &str,
        options: Options,
        limit: usize,
    ) -> AppResult<usize> {
        options.validate()?;
        self.ensure_started(db_path);
        let count = cache::enqueue_unanalyzed_games(db_path, profile_name, options, limit)?;
        self.inner.wake.notify_all();
        Ok(count)
    }

    pub fn pause(&self, db_path: &Path) -> AppResult<()> {
        self.ensure_started(db_path);
        {
            let mut guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.paused = true;
            if let Some(flag) = guard.active_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
        }
        cache::pause_active_jobs(db_path)?;
        self.inner.wake.notify_all();
        Ok(())
    }

    pub fn resume(&self, db_path: &Path) -> AppResult<()> {
        self.ensure_started(db_path);
        cache::resume_paused_jobs(db_path)?;
        {
            let mut guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.paused = false;
        }
        self.inner.wake.notify_all();
        Ok(())
    }

    pub fn cancel_job(&self, db_path: &Path, job_id: i64) -> AppResult<()> {
        self.ensure_started(db_path);
        cache::cancel_job(db_path, job_id)?;
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if guard.active_job_id == Some(job_id) {
            if let Some(flag) = guard.active_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
        }
        self.inner.wake.notify_all();
        Ok(())
    }

    pub fn cancel_all(&self, db_path: &Path) -> AppResult<usize> {
        self.ensure_started(db_path);
        let count = cache::cancel_all_pending_jobs(db_path)?;
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(flag) = guard.active_cancel.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
        self.inner.wake.notify_all();
        Ok(count)
    }

    pub fn clear_finished(&self, db_path: &Path) -> AppResult<usize> {
        self.ensure_started(db_path);
        cache::clear_finished_jobs(db_path)
    }

    pub fn snapshot(&self, db_path: &Path) -> AppResult<QueueSnapshot> {
        self.ensure_started(db_path);
        let jobs = cache::list_queue_jobs(db_path, 60)?;
        let stats = cache::cache_stats(db_path)?;
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        Ok(QueueSnapshot {
            paused: guard.paused,
            interactive_preempted: guard.active_job_id.is_some()
                && self.inner.engine.has_interactive_demand(),
            active_job_id: guard.active_job_id,
            active_game_id: guard.active_game_id,
            active_ply: guard.active_ply,
            active_total_plies: guard.active_total_plies,
            jobs,
            cache_stats: stats,
            algo_version: ANALYSIS_ALGO_VERSION.to_owned(),
        })
    }

    pub fn shutdown(&self) {
        {
            let mut guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.shutdown = true;
            if let Some(flag) = guard.active_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
            self.inner.wake.notify_all();
        }
        if let Some(handle) = self
            .inner
            .worker
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }
}

fn queue_worker_loop(inner: Arc<QueueInner>) {
    loop {
        let (db_path, paused) = {
            let mut guard = inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            loop {
                if guard.shutdown {
                    return;
                }
                if !guard.paused {
                    if let Some(path) = guard.db_path.clone() {
                        break (path, false);
                    }
                }
                guard = inner
                    .wake
                    .wait(guard)
                    .unwrap_or_else(|poison| poison.into_inner());
            }
        };
        if paused {
            continue;
        }

        // Aguarda análise interativa na mesa antes de iniciar o próximo job da fila.
        if inner.engine.has_interactive_demand() {
            thread::sleep(Duration::from_millis(60));
            continue;
        }

        let job = match cache::claim_next_queued_job(&db_path) {
            Ok(Some(job)) => job,
            Ok(None) => {
                let mut guard = inner
                    .state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if !guard.shutdown {
                    let (new_guard, _) = inner
                        .wake
                        .wait_timeout(guard, Duration::from_millis(500))
                        .unwrap_or_else(|poison| poison.into_inner());
                    guard = new_guard;
                }
                if guard.shutdown {
                    return;
                }
                continue;
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(250));
                continue;
            }
        };

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut guard = inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.active_job_id = Some(job.id);
            guard.active_game_id = Some(job.game_id);
            guard.active_ply = 0;
            guard.active_total_plies = job.total_plies;
            guard.active_cancel = Some(Arc::clone(&cancel));
        }

        let settings = persistence::settings(&db_path);
        let outcome = match settings {
            Ok(cfg) => match cfg.engine_path {
                Some(executable) => {
                    // Respeita o limite configurável de recursos para análises em segundo plano.
                    let mut bg_options = job.options;
                    bg_options.threads = bg_options
                        .threads
                        .min(cfg.background_analysis_threads.max(1));
                    bg_options.hash_mb = bg_options.hash_mb.min(cfg.analysis_hash_mb.max(16));

                    analyze_game_with_engine(
                        &db_path,
                        &inner.engine,
                        &GameAnalysisJob {
                            executable: &executable,
                            game_id: job.game_id,
                            profile_name: &job.profile_name,
                            options: bg_options,
                            force_reprocess: job.force_reprocess,
                            priority: SearchPriority::Background,
                        },
                        &cancel,
                        |ply, total| {
                            {
                                let mut guard = inner
                                    .state
                                    .lock()
                                    .unwrap_or_else(|poison| poison.into_inner());
                                guard.active_ply = ply;
                                guard.active_total_plies = total;
                            }
                            let _ = cache::update_job_progress(&db_path, job.id, ply, total);
                        },
                    )
                }
                None => Err("Selecione o executável do Stockfish em Configurações.".into()),
            },
            Err(err) => Err(err),
        };

        let (was_paused, was_shutdown) = {
            let mut guard = inner
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.active_job_id = None;
            guard.active_game_id = None;
            guard.active_ply = 0;
            guard.active_total_plies = 0;
            guard.active_cancel = None;
            (guard.paused, guard.shutdown)
        };

        if was_shutdown {
            // Mantém em fila (`queued`) para retomada após reinício.
            let _ = cache::set_job_status(&db_path, job.id, "queued", "");
            return;
        }

        match outcome {
            Ok(detail) if detail.status == "completed" => {
                let _ = cache::set_job_status(&db_path, job.id, "completed", "");
            }
            Ok(_) if was_paused => {
                let _ = cache::set_job_status(&db_path, job.id, "paused", "");
            }
            Ok(detail) if detail.status == "partial" => {
                // Se foi cancelado manualmente, preserva status cancelled; senão completed parcial.
                let _ = cache::set_job_status(&db_path, job.id, "cancelled", "");
            }
            Ok(_) => {
                let _ = cache::set_job_status(&db_path, job.id, "cancelled", "");
            }
            Err(err) => {
                if was_paused {
                    let _ = cache::set_job_status(&db_path, job.id, "paused", "");
                } else {
                    let _ = cache::set_job_status(&db_path, job.id, "failed", &err);
                }
            }
        }
    }
}
