pub mod academy;
pub mod analysis;
pub mod backup;
pub mod books;
pub mod catalog;
pub mod coach;
pub mod education;
pub mod endgames;
pub mod engine;
pub mod engines_hub;
pub mod intelligence;
pub mod library;
pub mod normalization;
pub mod onboarding;
pub mod online;
pub mod openings;
pub mod opponents;
pub mod persistence;
pub mod pro_db;
pub mod profiles;
pub mod reports;
pub mod strategy;
pub mod syzygy;
pub mod tactics;
pub mod tournaments;

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Manager, State};

pub type AppResult<T> = Result<T, String>;

pub(crate) async fn background<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "Não foi possível concluir a operação local.".to_string())?
}

fn database(app: &AppHandle) -> AppResult<PathBuf> {
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|error| format!("Pasta de dados indisponível: {error}"))?;
    Ok(folder.join("chessforge.sqlite3"))
}

#[tauri::command]
async fn load_local(app: AppHandle) -> AppResult<persistence::LocalData> {
    let path = database(&app)?;
    background(move || persistence::load(&path)).await
}

#[tauri::command]
async fn save_workspace(app: AppHandle, workspace: persistence::Workspace) -> AppResult<()> {
    let path = database(&app)?;
    background(move || persistence::save_workspace(&path, &workspace)).await
}

#[tauri::command]
async fn import_catalog_games(
    app: AppHandle,
    games: Vec<catalog::GameInput>,
) -> AppResult<catalog::ImportCounts> {
    let path = database(&app)?;
    background(move || catalog::import(&path, games)).await
}

#[tauri::command]
async fn list_catalog_games(
    app: AppHandle,
    query: catalog::GameQuery,
) -> AppResult<catalog::GamePage> {
    let path = database(&app)?;
    background(move || catalog::list(&path, query)).await
}

#[tauri::command]
async fn load_catalog_game(app: AppHandle, id: i64) -> AppResult<String> {
    let path = database(&app)?;
    background(move || catalog::game_pgn(&path, id)).await
}

#[tauri::command]
async fn delete_catalog_game(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || catalog::delete_game(&path, id)).await
}

#[tauri::command]
async fn load_studio_overview(app: AppHandle) -> AppResult<catalog::StudioOverview> {
    let path = database(&app)?;
    background(move || catalog::overview(&path)).await
}

#[tauri::command]
async fn list_player_profiles(app: AppHandle) -> AppResult<Vec<profiles::PlayerProfile>> {
    let path = database(&app)?;
    background(move || profiles::list_profiles(&path)).await
}

#[tauri::command]
async fn save_player_profile(
    app: AppHandle,
    profile: profiles::ProfileInput,
) -> AppResult<profiles::PlayerProfile> {
    let path = database(&app)?;
    background(move || profiles::save_profile(&path, profile)).await
}

#[tauri::command]
async fn delete_player_profile(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || profiles::delete_profile(&path, id)).await
}

#[tauri::command]
async fn upsert_player_account(
    app: AppHandle,
    account: profiles::AccountInput,
) -> AppResult<profiles::PlayerAccount> {
    let path = database(&app)?;
    background(move || profiles::upsert_account(&path, account)).await
}

#[tauri::command]
async fn delete_player_account(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || profiles::delete_account(&path, id)).await
}

#[tauri::command]
async fn set_game_ownership(
    app: AppHandle,
    game_id: i64,
    ownership: profiles::GameOwnership,
    profile_id: Option<i64>,
    player_color: Option<profiles::PlayerColor>,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        profiles::set_game_ownership(&path, game_id, ownership, profile_id, player_color)
    })
    .await
}

#[tauri::command]
async fn sync_public_games(
    app: AppHandle,
    state: State<'_, online::SyncState>,
    request: online::SyncRequest,
    updates: tauri::ipc::Channel<online::Update>,
) -> AppResult<online::SyncReport> {
    let path = database(&app)?;
    state.sync(path, request, updates).await
}

#[tauri::command]
fn validate_sync_batch(
    state: State<'_, online::SyncState>,
    run: u32,
    batch: u32,
    rows: Vec<Option<catalog::GameInput>>,
) -> AppResult<()> {
    state.validated(run, batch, rows)
}

#[tauri::command]
fn cancel_public_sync(state: State<'_, online::SyncState>, run: u32) {
    state.cancel(run);
}

#[tauri::command]
async fn list_sync_runs(
    app: AppHandle,
    limit: Option<usize>,
) -> AppResult<Vec<online::storage::SyncRunRecord>> {
    let path = database(&app)?;
    background(move || online::storage::list_sync_runs(&path, limit.unwrap_or(20))).await
}

#[tauri::command]
async fn list_rejected_sync_games(
    app: AppHandle,
    limit: Option<usize>,
) -> AppResult<Vec<online::storage::RejectedSyncGame>> {
    let path = database(&app)?;
    background(move || online::storage::list_rejected_games(&path, limit.unwrap_or(50))).await
}

#[tauri::command]
async fn retry_rejected_sync_game(
    app: AppHandle,
    id: i64,
    game: Option<catalog::GameInput>,
) -> AppResult<bool> {
    let path = database(&app)?;
    background(move || online::retry_rejected_game(&path, id, game)).await
}

#[tauri::command]
async fn dismiss_rejected_sync_game(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || online::storage::resolve_rejected_game(&path, id)).await
}

#[tauri::command]
async fn list_deleted_tombstones(
    app: AppHandle,
    limit: Option<usize>,
) -> AppResult<Vec<catalog::DeletedTombstone>> {
    let path = database(&app)?;
    background(move || catalog::list_deleted_tombstones(&path, limit.unwrap_or(50))).await
}

#[tauri::command]
async fn restore_deleted_tombstone(
    app: AppHandle,
    platform: String,
    external_id: String,
    game: Option<catalog::GameInput>,
) -> AppResult<bool> {
    let path = database(&app)?;
    background(move || catalog::restore_deleted_tombstone(&path, &platform, &external_id, game))
        .await
}

#[tauri::command]
async fn save_settings(app: AppHandle, settings: persistence::Settings) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        if let Some(engine_path) = &settings.engine_path {
            engine::check_executable(engine_path)?;
        }
        persistence::save_settings(&path, &settings)
    })
    .await
}

// Cada argumento corresponde a um campo explícito do contrato IPC enviado pela interface.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn analyze_position(
    app: AppHandle,
    state: State<'_, engine::EngineSlot>,
    fen: String,
    options: engine::Options,
    history: Option<engine::PositionHistory>,
    request_id: Option<u64>,
    new_game: Option<bool>,
    updates: tauri::ipc::Channel<engine::AnalysisStreamEvent>,
) -> AppResult<engine::Analysis> {
    let path = database(&app)?;
    let engine_slot = state.inner().clone();
    background(move || {
        let cfg = persistence::settings(&path)?;
        let executable = cfg
            .engine_path
            .ok_or("Selecione o executável do Stockfish em Configurações.")?;
        let mut bounded = options;
        bounded.threads = bounded.threads.min(cfg.analysis_threads.max(1));
        bounded.hash_mb = bounded.hash_mb.min(cfg.analysis_hash_mb.max(16));
        let callback = Box::new(move |event: engine::AnalysisStreamEvent| {
            let _ = updates.send(event);
        }) as Box<dyn FnMut(engine::AnalysisStreamEvent) + Send>;
        engine_slot.search(engine::SearchRequest {
            request_id,
            executable,
            fen,
            history,
            options: bounded,
            priority: engine::SearchPriority::Interactive,
            new_game: new_game.unwrap_or(false),
            external_cancel: None,
            on_event: Some(callback),
        })
    })
    .await
}

#[tauri::command]
fn cancel_analysis(state: State<'_, engine::EngineSlot>, request_id: Option<u64>) {
    state.cancel_request(request_id);
}

#[tauri::command]
fn engine_status(state: State<'_, engine::EngineSlot>) -> engine::EngineStatusSnapshot {
    state.status()
}

#[tauri::command]
async fn load_game_analysis(
    app: AppHandle,
    game_id: i64,
) -> AppResult<Option<analysis::cache::GameAnalysisDetail>> {
    let path = database(&app)?;
    background(move || analysis::cache::load_game_analysis(&path, game_id)).await
}

#[tauri::command]
async fn export_annotated_pgn(app: AppHandle, game_id: i64) -> AppResult<String> {
    let path = database(&app)?;
    background(move || {
        let detail = analysis::cache::load_game_analysis(&path, game_id)?
            .ok_or("Esta partida ainda não possui análise salva para exportação anotada.")?;
        Ok(analysis::pgn_export::export_annotated_pgn(&detail))
    })
    .await
}

#[tauri::command]
async fn enqueue_analysis_games(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
    request: analysis::EnqueueAnalysisRequest,
) -> AppResult<usize> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.enqueue(&path, request)).await
}

#[tauri::command]
async fn enqueue_unanalyzed_games(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
    profile_name: String,
    options: engine::Options,
    limit: Option<usize>,
) -> AppResult<usize> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || {
        queue_state.enqueue_unanalyzed(&path, &profile_name, options, limit.unwrap_or(100))
    })
    .await
}

#[tauri::command]
async fn get_analysis_queue(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
) -> AppResult<analysis::QueueSnapshot> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.snapshot(&path)).await
}

#[tauri::command]
async fn pause_analysis_queue(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
) -> AppResult<()> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.pause(&path)).await
}

#[tauri::command]
async fn resume_analysis_queue(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
) -> AppResult<()> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.resume(&path)).await
}

#[tauri::command]
async fn cancel_analysis_job(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
    job_id: i64,
) -> AppResult<()> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.cancel_job(&path, job_id)).await
}

#[tauri::command]
async fn cancel_all_analysis_jobs(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
) -> AppResult<usize> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.cancel_all(&path)).await
}

#[tauri::command]
async fn clear_finished_analysis_jobs(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
) -> AppResult<usize> {
    let path = database(&app)?;
    let queue_state = queue.inner().clone();
    background(move || queue_state.clear_finished(&path)).await
}

#[tauri::command]
async fn clear_position_eval_cache(app: AppHandle) -> AppResult<u64> {
    let path = database(&app)?;
    background(move || analysis::cache::clear_eval_cache(&path)).await
}

#[tauri::command]
async fn load_player_intelligence(
    app: AppHandle,
    query: intelligence::aggregator::IntelligenceQuery,
) -> AppResult<intelligence::recommender::PlayerIntelligenceReport> {
    let path = database(&app)?;
    background(move || intelligence::generate_report(&path, &query)).await
}

#[tauri::command]
async fn reindex_player_intelligence(app: AppHandle) -> AppResult<usize> {
    let path = database(&app)?;
    background(move || intelligence::indexer::ensure_all_analyzed_games_indexed(&path)).await
}

#[tauri::command]
fn get_opening_dataset_metadata() -> openings::book::OpeningDatasetMetadata {
    openings::book::opening_book().metadata()
}

#[tauri::command]
async fn explore_opening(
    app: AppHandle,
    query: openings::explorer::OpeningExplorerQuery,
) -> AppResult<openings::explorer::OpeningExplorerResult> {
    let path = database(&app)?;
    background(move || openings::explorer::explore_opening_position(&path, &query)).await
}

#[tauri::command]
async fn list_repertoires(
    app: AppHandle,
) -> AppResult<Vec<openings::repertoire::RepertoireSummary>> {
    let path = database(&app)?;
    background(move || openings::repertoire::list_repertoires(&path)).await
}

#[tauri::command]
async fn save_repertoire(
    app: AppHandle,
    input: openings::repertoire::RepertoireInput,
) -> AppResult<openings::repertoire::RepertoireSummary> {
    let path = database(&app)?;
    background(move || openings::repertoire::save_repertoire(&path, input)).await
}

#[tauri::command]
async fn delete_repertoire(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || openings::repertoire::delete_repertoire(&path, id)).await
}

#[tauri::command]
async fn load_repertoire_tree(
    app: AppHandle,
    repertoire_id: i64,
) -> AppResult<openings::repertoire::RepertoireTree> {
    let path = database(&app)?;
    background(move || openings::repertoire::load_repertoire_tree(&path, repertoire_id)).await
}

#[tauri::command]
async fn add_repertoire_move(
    app: AppHandle,
    request: openings::repertoire::AddMoveRequest,
) -> AppResult<openings::repertoire::RepertoireEdge> {
    let path = database(&app)?;
    background(move || openings::repertoire::add_repertoire_move(&path, request)).await
}

#[tauri::command]
async fn remove_repertoire_edge(app: AppHandle, repertoire_id: i64, edge_id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || openings::repertoire::remove_repertoire_edge(&path, repertoire_id, edge_id))
        .await
}

#[tauri::command]
async fn promote_repertoire_edge(
    app: AppHandle,
    repertoire_id: i64,
    edge_id: i64,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || openings::repertoire::promote_repertoire_edge(&path, repertoire_id, edge_id))
        .await
}

#[tauri::command]
async fn update_repertoire_edge(
    app: AppHandle,
    repertoire_id: i64,
    edge_id: i64,
    comment: String,
    nag: String,
    is_preferred: bool,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        openings::repertoire::update_repertoire_edge(
            &path,
            repertoire_id,
            edge_id,
            &comment,
            &nag,
            is_preferred,
        )
    })
    .await
}

#[tauri::command]
async fn update_repertoire_node(
    app: AppHandle,
    repertoire_id: i64,
    pos_key: String,
    comment: String,
    markings: Vec<openings::repertoire::BoardMarking>,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        openings::repertoire::update_repertoire_node(
            &path,
            repertoire_id,
            &pos_key,
            &comment,
            &markings,
        )
    })
    .await
}

#[tauri::command]
async fn link_repertoire_reference_game(
    app: AppHandle,
    repertoire_id: i64,
    pos_key: String,
    game_id: i64,
    note: String,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        openings::repertoire::link_reference_game(&path, repertoire_id, &pos_key, game_id, &note)
    })
    .await
}

#[tauri::command]
async fn unlink_repertoire_reference_game(
    app: AppHandle,
    repertoire_id: i64,
    pos_key: String,
    game_id: i64,
) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        openings::repertoire::unlink_reference_game(&path, repertoire_id, &pos_key, game_id)
    })
    .await
}

#[tauri::command]
async fn import_repertoire_pgn(
    app: AppHandle,
    repertoire_id: i64,
    pgn: String,
) -> AppResult<openings::repertoire::RepertoireImportReport> {
    let path = database(&app)?;
    background(move || openings::repertoire::import_pgn_into_repertoire(&path, repertoire_id, &pgn))
        .await
}

#[tauri::command]
async fn export_repertoire_pgn(app: AppHandle, repertoire_id: i64) -> AppResult<String> {
    let path = database(&app)?;
    background(move || openings::repertoire::export_repertoire_pgn(&path, repertoire_id)).await
}

#[tauri::command]
async fn sync_srs_training_cards(
    app: AppHandle,
    repertoire_id: Option<i64>,
    profile_id: Option<i64>,
) -> AppResult<openings::training::SrsSyncCounts> {
    let path = database(&app)?;
    background(move || {
        let rep_synced = match repertoire_id {
            Some(rid) => openings::training::sync_repertoire_srs_cards(&path, rid)?,
            None => 0,
        };
        let _ = openings::explorer::ensure_games_opening_indexed(&path);
        let err_synced = openings::training::sync_opening_error_srs_cards(&path, profile_id)?;
        Ok(openings::training::SrsSyncCounts {
            repertoire_cards_synced: rep_synced,
            opening_error_cards_synced: err_synced,
        })
    })
    .await
}

#[tauri::command]
async fn list_srs_deck(
    app: AppHandle,
    repertoire_id: Option<i64>,
    source_kind: Option<String>,
    include_upcoming: Option<bool>,
) -> AppResult<openings::training::SrsDeckSummary> {
    let path = database(&app)?;
    background(move || {
        openings::training::list_srs_deck(
            &path,
            repertoire_id,
            source_kind.as_deref(),
            include_upcoming.unwrap_or(false),
        )
    })
    .await
}

#[tauri::command]
async fn submit_srs_review(
    app: AppHandle,
    request: openings::training::SubmitSrsReviewRequest,
) -> AppResult<openings::training::SubmitSrsReviewResult> {
    let path = database(&app)?;
    background(move || openings::training::submit_srs_review(&path, request)).await
}

#[tauri::command]
async fn get_academy_overview(app: AppHandle) -> AppResult<academy::evaluator::AcademyOverview> {
    let path = database(&app)?;
    background(move || academy::evaluator::get_academy_overview(&path)).await
}

#[tauri::command]
async fn list_academy_exercises(
    app: AppHandle,
    query: Option<academy::evaluator::AcademyQuery>,
) -> AppResult<Vec<academy::AcademyExercise>> {
    let path = database(&app)?;
    let q = query.unwrap_or_default();
    background(move || academy::evaluator::list_academy_exercises(&path, &q)).await
}

#[tauri::command]
async fn import_lichess_puzzles_file(
    app: AppHandle,
    file_path: String,
    filter: Option<academy::lichess_import::LichessImportFilter>,
) -> AppResult<academy::lichess_import::LichessImportReport> {
    let path = database(&app)?;
    let f = filter.unwrap_or_default();
    background(move || {
        academy::lichess_import::import_lichess_puzzles_file(&path, &PathBuf::from(file_path), &f)
    })
    .await
}

#[tauri::command]
async fn import_lichess_puzzles_subset(
    app: AppHandle,
    filter: Option<academy::lichess_import::LichessImportFilter>,
) -> AppResult<academy::lichess_import::LichessImportReport> {
    let path = database(&app)?;
    let f = filter.unwrap_or_default();
    academy::lichess_import::import_lichess_puzzles_subset(&path, f).await
}

#[tauri::command]
async fn generate_own_game_exercises(
    app: AppHandle,
    max_exercises: Option<usize>,
) -> AppResult<academy::generator::ExerciseGenerationAudit> {
    let path = database(&app)?;
    let max_ex = max_exercises.unwrap_or(100);
    background(move || academy::generator::generate_own_game_exercises(&path, max_ex)).await
}

#[tauri::command]
async fn evaluate_academy_attempt(
    app: AppHandle,
    request: academy::evaluator::EvaluateAttemptRequest,
) -> AppResult<academy::evaluator::EvaluateAttemptResult> {
    let path = database(&app)?;
    background(move || academy::evaluator::evaluate_exercise_attempt(&path, request)).await
}

#[tauri::command]
async fn play_engine_practice_move(
    app: AppHandle,
    slot: State<'_, engine::EngineSlot>,
    request: academy::evaluator::EnginePracticeMoveRequest,
) -> AppResult<academy::evaluator::EnginePracticeMoveResponse> {
    let path = database(&app)?;
    let slot_clone = slot.inner().clone();
    background(move || academy::evaluator::play_engine_practice_move(&path, &slot_clone, request))
        .await
}

#[tauri::command]
async fn get_coach_profile(app: AppHandle) -> AppResult<coach::CoachProfile> {
    let path = database(&app)?;
    background(move || coach::get_coach_profile(&path)).await
}

#[tauri::command]
async fn save_coach_profile(
    app: AppHandle,
    profile: coach::CoachProfile,
) -> AppResult<coach::AdaptiveCoachPlan> {
    let path = database(&app)?;
    background(move || coach::save_coach_profile(&path, profile)).await
}

#[tauri::command]
async fn generate_adaptive_coach_plan(
    app: AppHandle,
    trigger_reason: Option<String>,
) -> AppResult<coach::AdaptiveCoachPlan> {
    let path = database(&app)?;
    let reason = trigger_reason.unwrap_or_else(|| "manual_recalculate".into());
    background(move || coach::generate_adaptive_plan(&path, &reason)).await
}

#[tauri::command]
async fn get_coach_report(app: AppHandle) -> AppResult<coach::CoachEvolutionReport> {
    let path = database(&app)?;
    background(move || coach::get_coach_report(&path)).await
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: &'static str,
    pub is_mobile: bool,
    pub is_android: bool,
    pub is_windows: bool,
    pub supports_external_engine_exe: bool,
    pub supports_embedded_mobile_engine: bool,
    pub embedded_engine_available: bool,
    pub embedded_engine_path: Option<String>,
    pub backend_name: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicalDiagnosticsView {
    pub app_version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub sqlite_schema_version: i32,
    pub database_bytes: u64,
    pub total_games: i64,
    pub personal_profiles: i64,
    pub linked_accounts: i64,
    pub analyzed_games: i64,
    pub books_installed: i64,
    pub tournaments_count: i64,
    pub due_reviews_count: i64,
    pub embedded_engine_available: bool,
    pub engine_configured: bool,
    pub engine_backend: String,
    pub engine_name: Option<String>,
    pub privacy_notice: &'static str,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardRatingRow {
    pub platform: String,
    pub modality: String,
    pub latest_rating: i64,
    pub games_count: i64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardOpeningRow {
    pub eco: String,
    pub name: String,
    pub games_count: i64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshotView {
    pub active_profile_name: Option<String>,
    pub linked_accounts_count: i64,
    pub personal_games_count: i64,
    pub wins: i64,
    pub draws: i64,
    pub losses: i64,
    pub avg_accuracy_pct: Option<f64>,
    pub analyzed_games_count: i64,
    pub ratings: Vec<DashboardRatingRow>,
    pub top_openings: Vec<DashboardOpeningRow>,
    pub due_reviews_total: i64,
    pub books_installed: i64,
    pub books_read_units: i64,
    pub edu_completed_lessons: i64,
    pub tournaments_count: i64,
    pub next_tournament_name: Option<String>,
    pub recommended_action: String,
}

#[tauri::command]
fn get_platform_info(slot: State<'_, engine::EngineSlot>) -> PlatformInfo {
    let embedded = engine::detect_bundled_stockfish();
    let is_android = cfg!(target_os = "android");
    let is_ios = cfg!(target_os = "ios");
    let is_windows = cfg!(target_os = "windows");
    let is_mobile = is_android || is_ios;
    PlatformInfo {
        os: std::env::consts::OS,
        is_mobile,
        is_android,
        is_windows,
        supports_external_engine_exe: !is_mobile,
        supports_embedded_mobile_engine: is_mobile,
        embedded_engine_available: embedded.is_some(),
        embedded_engine_path: embedded,
        backend_name: slot.status().backend,
    }
}

#[tauri::command]
async fn get_technical_diagnostics(
    app: AppHandle,
    slot: State<'_, engine::EngineSlot>,
) -> AppResult<TechnicalDiagnosticsView> {
    let path = database(&app)?;
    let status = slot.status();
    background(move || {
        let conn = persistence::connect(&path)?;
        let _ = books::seed::ensure_books_seeded(&conn);
        let sqlite_schema_version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap_or(0);
        let database_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let q_count = |sql: &str| -> i64 {
            conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0)
        };
        let cfg = persistence::settings(&path).ok();
        let embedded = engine::detect_bundled_stockfish();
        let now_ms = analysis::cache::now_ms();
        let due_books: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM book_review_schedule WHERE srs_due_at_ms <= ?1",
                [now_ms],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let due_edu: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM edu_review_schedule WHERE srs_due_at_ms <= ?1",
                [now_ms],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok(TechnicalDiagnosticsView {
            app_version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            sqlite_schema_version,
            database_bytes,
            total_games: q_count("SELECT COUNT(*) FROM games"),
            personal_profiles: q_count("SELECT COUNT(*) FROM player_profiles"),
            linked_accounts: q_count("SELECT COUNT(*) FROM player_accounts"),
            analyzed_games: q_count("SELECT COUNT(*) FROM game_analyses"),
            books_installed: q_count("SELECT COUNT(*) FROM books WHERE is_installed = 1"),
            tournaments_count: q_count("SELECT COUNT(*) FROM tournaments"),
            due_reviews_count: due_books + due_edu,
            embedded_engine_available: embedded.is_some(),
            engine_configured: cfg.and_then(|c| c.engine_path).is_some(),
            engine_backend: status.backend,
            engine_name: status.engine_name.or_else(|| {
                if embedded.is_some() {
                    Some("Stockfish 19 (embutido)".into())
                } else {
                    None
                }
            }),
            privacy_notice: "Relatório 100% local e sanitizado: nenhum PGN pessoal, credencial, token ou PDF privado foi incluído.",
        })
    })
    .await
}

#[tauri::command]
async fn load_dashboard_snapshot(app: AppHandle) -> AppResult<DashboardSnapshotView> {
    let path = database(&app)?;
    background(move || {
        let conn = persistence::connect(&path)?;
        let _ = books::seed::ensure_books_seeded(&conn);
        let now_ms = analysis::cache::now_ms();

        let active_profile_name: Option<String> = conn
            .query_row(
                "SELECT display_name FROM player_profiles ORDER BY is_primary DESC, id ASC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok();
        let linked_accounts_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM player_accounts", [], |r| r.get(0))
            .unwrap_or(0);
        let personal_games_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM games WHERE ownership = 'personal'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let (wins, draws, losses): (i64, i64, i64) = conn
            .query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN (player_color='white' AND result='1-0') OR (player_color='black' AND result='0-1') THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN result='1/2-1/2' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN (player_color='white' AND result='0-1') OR (player_color='black' AND result='1-0') THEN 1 ELSE 0 END), 0)
                 FROM games WHERE ownership = 'personal'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap_or((0, 0, 0));

        let analyzed_games_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM game_analyses", [], |r| r.get(0))
            .unwrap_or(0);
        let avg_accuracy_pct: Option<f64> = conn
            .query_row(
                "SELECT AVG(CASE
                    WHEN g.player_color='white' THEN a.white_accuracy
                    WHEN g.player_color='black' THEN a.black_accuracy
                    ELSE (a.white_accuracy + a.black_accuracy) / 2.0
                 END)
                 FROM game_analyses a
                 JOIN games g ON g.id = a.game_id",
                [],
                |r| r.get(0),
            )
            .ok()
            .flatten();

        let mut ratings = Vec::new();
        if let Ok(mut st) = conn.prepare(
            "SELECT
                CASE WHEN gs.source = 'chesscom' THEN 'Chess.com' WHEN gs.source = 'lichess' THEN 'Lichess' ELSE 'PGN' END AS plat,
                COALESCE(NULLIF(g.modality, ''), 'unknown') AS modl,
                MAX(CASE WHEN g.player_color='black' THEN g.black_rating ELSE g.white_rating END) AS latest_elo,
                COUNT(DISTINCT g.id) AS cnt
             FROM games g
             LEFT JOIN game_sources gs ON gs.game_id = g.id
             WHERE g.ownership = 'personal'
               AND COALESCE(CASE WHEN g.player_color='black' THEN g.black_rating ELSE g.white_rating END, 0) > 0
             GROUP BY plat, modl
             ORDER BY cnt DESC
             LIMIT 6",
        ) {
            if let Ok(rows) = st.query_map([], |r| {
                Ok(DashboardRatingRow {
                    platform: r.get(0)?,
                    modality: r.get(1)?,
                    latest_rating: r.get(2)?,
                    games_count: r.get(3)?,
                })
            }) {
                for row in rows.flatten() {
                    ratings.push(row);
                }
            }
        }

        let mut top_openings = Vec::new();
        if let Ok(mut st) = conn.prepare(
            "SELECT COALESCE(NULLIF(eco, ''), '—'), COALESCE(NULLIF(opening, ''), 'Sem abertura'), COUNT(*) AS cnt
             FROM games
             WHERE ownership = 'personal' AND (eco != '' OR opening != '')
             GROUP BY eco, opening
             ORDER BY cnt DESC
             LIMIT 3",
        ) {
            if let Ok(rows) = st.query_map([], |r| {
                Ok(DashboardOpeningRow {
                    eco: r.get(0)?,
                    name: r.get(1)?,
                    games_count: r.get(2)?,
                })
            }) {
                for row in rows.flatten() {
                    top_openings.push(row);
                }
            }
        }

        let due_books: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM book_review_schedule WHERE srs_due_at_ms <= ?1",
                [now_ms],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let due_edu: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM edu_review_schedule WHERE srs_due_at_ms <= ?1",
                [now_ms],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let books_installed: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM books WHERE is_installed = 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let books_read_units: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM book_attempts WHERE passed = 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let edu_completed_lessons: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM edu_lesson_progress WHERE mastery_status = 'mastered'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let tournaments_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tournaments", [], |r| r.get(0))
            .unwrap_or(0);
        let next_tournament_name: Option<String> = conn
            .query_row(
                "SELECT name FROM tournaments WHERE status != 'completed' ORDER BY start_date ASC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok();

        let recommended_action = if due_books + due_edu > 0 {
            format!(
                "Concluir {} revisão(ões) espaçada(s) FSRS-5 pendente(s) na aba Revisões ou Livros.",
                due_books + due_edu
            )
        } else if personal_games_count == 0 {
            "Conecte sua conta Chess.com/Lichess em Integrações ou inicie os Cadernos Táticos na aba Livros.".into()
        } else if analyzed_games_count == 0 {
            "Analise suas partidas recentes com o Stockfish 19 embutido para ativar o Diagnóstico Pessoal.".into()
        } else {
            "Siga seu plano diário no Treinador Pessoal com base nas partidas já analisadas.".into()
        };

        Ok(DashboardSnapshotView {
            active_profile_name,
            linked_accounts_count,
            personal_games_count,
            wins,
            draws,
            losses,
            avg_accuracy_pct: avg_accuracy_pct.map(|v| (v * 10.0).round() / 10.0),
            analyzed_games_count,
            ratings,
            top_openings,
            due_reviews_total: due_books + due_edu,
            books_installed,
            books_read_units,
            edu_completed_lessons,
            tournaments_count,
            next_tournament_name,
            recommended_action,
        })
    })
    .await
}

#[tauri::command]
async fn import_lichess_puzzles_text(
    app: AppHandle,
    csv_text: String,
    source_name: String,
    filter: Option<academy::lichess_import::LichessImportFilter>,
) -> AppResult<academy::lichess_import::LichessImportReport> {
    let path = database(&app)?;
    let f = filter.unwrap_or_default();
    background(move || {
        let reader = std::io::Cursor::new(csv_text.into_bytes());
        academy::lichess_import::import_from_reader(
            &path,
            reader,
            "local_file",
            &source_name,
            "lichess-db-saf-csv",
            &f,
        )
    })
    .await
}

#[tauri::command]
async fn log_coach_session(
    app: AppHandle,
    request: coach::LogCoachSessionRequest,
) -> AppResult<coach::CoachSessionLogRow> {
    let path = database(&app)?;
    background(move || coach::log_coach_session(&path, request)).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupJsonExport {
    json: String,
    report: backup::schema::BackupExportReport,
}

#[tauri::command]
async fn export_portable_backup_json(
    app: AppHandle,
    passphrase: Option<String>,
) -> AppResult<BackupJsonExport> {
    let path = database(&app)?;
    background(move || {
        let (json, report) = backup::export::export_backup_json(&path, passphrase.as_deref())?;
        Ok(BackupJsonExport { json, report })
    })
    .await
}

#[tauri::command]
async fn export_portable_backup_to_file(
    app: AppHandle,
    output_path: String,
    passphrase: Option<String>,
) -> AppResult<backup::schema::BackupExportReport> {
    let path = database(&app)?;
    background(move || {
        backup::export::export_backup_to_file(
            &path,
            std::path::Path::new(&output_path),
            passphrase.as_deref(),
        )
    })
    .await
}

#[tauri::command]
async fn inspect_portable_backup_json(
    app: AppHandle,
    raw_json: String,
    passphrase: Option<String>,
) -> AppResult<backup::schema::BackupPreviewReport> {
    let path = database(&app)?;
    background(move || backup::inspect_backup_json(&path, &raw_json, passphrase.as_deref())).await
}

#[tauri::command]
async fn inspect_portable_backup_file(
    app: AppHandle,
    file_path: String,
    passphrase: Option<String>,
) -> AppResult<backup::schema::BackupPreviewReport> {
    let path = database(&app)?;
    background(move || {
        backup::inspect_backup_file(
            &path,
            std::path::Path::new(&file_path),
            passphrase.as_deref(),
        )
    })
    .await
}

#[tauri::command]
async fn apply_portable_backup_json(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
    raw_json: String,
    options: backup::ApplyBackupOptions,
) -> AppResult<backup::schema::BackupApplyReport> {
    let path = database(&app)?;
    let queue_handle = queue.inner().clone();
    background(move || {
        if matches!(options.mode, backup::schema::BackupMode::Restore) {
            let _ = queue_handle.pause(&path);
        }
        backup::apply_backup_json(&path, &raw_json, options)
    })
    .await
}

#[tauri::command]
async fn apply_portable_backup_file(
    app: AppHandle,
    queue: State<'_, analysis::AnalysisQueueState>,
    file_path: String,
    options: backup::ApplyBackupOptions,
) -> AppResult<backup::schema::BackupApplyReport> {
    let path = database(&app)?;
    let queue_handle = queue.inner().clone();
    background(move || {
        if matches!(options.mode, backup::schema::BackupMode::Restore) {
            let _ = queue_handle.pause(&path);
        }
        backup::apply_backup_file(&path, std::path::Path::new(&file_path), options)
    })
    .await
}

// ============================================================================
// Banco Profissional (FTS5, Posição Exata, Estrutura de Peões, Sequências)
// ============================================================================

#[tauri::command]
async fn get_pro_index_status(app: AppHandle) -> AppResult<pro_db::ProIndexStatus> {
    let path = database(&app)?;
    background(move || pro_db::get_pro_index_status(&path)).await
}

#[tauri::command]
async fn index_pro_database(
    app: AppHandle,
    batch_limit: Option<usize>,
) -> AppResult<pro_db::ProIndexReport> {
    let path = database(&app)?;
    let lim = batch_limit.unwrap_or(500);
    background(move || pro_db::index_pro_database(&path, lim)).await
}

#[tauri::command]
async fn search_pro_database(
    app: AppHandle,
    query: pro_db::ProSearchQuery,
) -> AppResult<pro_db::ProSearchResult> {
    let path = database(&app)?;
    background(move || pro_db::search_pro_database(&path, query)).await
}

// ============================================================================
// Preparação para Torneios
// ============================================================================

#[tauri::command]
async fn list_tournaments(app: AppHandle) -> AppResult<Vec<tournaments::TournamentSummary>> {
    let path = database(&app)?;
    background(move || tournaments::list_tournaments(&path)).await
}

#[tauri::command]
async fn save_tournament(
    app: AppHandle,
    input: tournaments::TournamentInput,
) -> AppResult<tournaments::TournamentDetail> {
    let path = database(&app)?;
    background(move || tournaments::save_tournament(&path, input)).await
}

#[tauri::command]
async fn get_tournament_detail(
    app: AppHandle,
    tournament_id: i64,
) -> AppResult<tournaments::TournamentDetail> {
    let path = database(&app)?;
    background(move || tournaments::get_tournament_detail(&path, tournament_id)).await
}

#[tauri::command]
async fn regenerate_tournament_prep_plan(
    app: AppHandle,
    tournament_id: i64,
) -> AppResult<tournaments::TournamentDetail> {
    let path = database(&app)?;
    background(move || tournaments::regenerate_tournament_prep_plan(&path, tournament_id)).await
}

#[tauri::command]
async fn update_tournament_prep_item(
    app: AppHandle,
    request: tournaments::UpdatePrepItemRequest,
) -> AppResult<tournaments::TournamentDetail> {
    let path = database(&app)?;
    background(move || tournaments::update_tournament_prep_item(&path, request)).await
}

#[tauri::command]
async fn save_tournament_round(
    app: AppHandle,
    input: tournaments::TournamentRoundInput,
) -> AppResult<tournaments::TournamentDetail> {
    let path = database(&app)?;
    background(move || tournaments::save_tournament_round(&path, input)).await
}

#[tauri::command]
async fn delete_tournament(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || tournaments::delete_tournament(&path, id)).await
}

// ============================================================================
// Preparação contra Adversários
// ============================================================================

#[tauri::command]
async fn list_opponents(app: AppHandle) -> AppResult<Vec<opponents::OpponentProfile>> {
    let path = database(&app)?;
    background(move || opponents::list_opponents(&path)).await
}

#[tauri::command]
async fn save_opponent(
    app: AppHandle,
    input: opponents::OpponentInput,
) -> AppResult<opponents::OpponentProfile> {
    let path = database(&app)?;
    background(move || opponents::save_opponent(&path, input)).await
}

#[tauri::command]
async fn delete_opponent(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || opponents::delete_opponent(&path, id)).await
}

#[tauri::command]
async fn import_opponent_games(
    app: AppHandle,
    opponent_id: i64,
    games: Vec<catalog::GameInput>,
) -> AppResult<opponents::OpponentImportReport> {
    let path = database(&app)?;
    background(move || opponents::import_opponent_games(&path, opponent_id, games)).await
}

#[tauri::command]
async fn generate_opponent_prep_report(
    app: AppHandle,
    opponent_id: i64,
    modality: Option<String>,
) -> AppResult<opponents::OpponentPrepReport> {
    let path = database(&app)?;
    background(move || {
        opponents::generate_opponent_prep_report(&path, opponent_id, modality.as_deref())
    })
    .await
}

// ============================================================================
// Múltiplas Engines UCI e Tablebases Syzygy Locais
// ============================================================================

#[tauri::command]
async fn list_configured_engines(app: AppHandle) -> AppResult<Vec<engines_hub::ConfiguredEngine>> {
    let path = database(&app)?;
    background(move || engines_hub::list_configured_engines(&path)).await
}

#[tauri::command]
async fn save_configured_engine(
    app: AppHandle,
    input: engines_hub::ConfiguredEngineInput,
) -> AppResult<engines_hub::ConfiguredEngine> {
    let path = database(&app)?;
    background(move || engines_hub::save_configured_engine(&path, input)).await
}

#[tauri::command]
async fn delete_configured_engine(app: AppHandle, id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || engines_hub::delete_configured_engine(&path, id)).await
}

#[tauri::command]
async fn compare_engines_on_position(
    app: AppHandle,
    request: engines_hub::CompareEnginesRequest,
) -> AppResult<engines_hub::EngineComparisonReport> {
    let path = database(&app)?;
    background(move || engines_hub::compare_engines_on_position(&path, request)).await
}

#[tauri::command]
async fn play_sparring_move(
    app: AppHandle,
    request: engines_hub::SparringMoveRequest,
) -> AppResult<engines_hub::SparringMoveResponse> {
    let path = database(&app)?;
    background(move || engines_hub::play_sparring_move(&path, request)).await
}

#[tauri::command]
async fn inspect_syzygy_inventory(app: AppHandle) -> AppResult<syzygy::SyzygyInventory> {
    let path = database(&app)?;
    background(move || syzygy::inspect_syzygy_inventory(&path)).await
}

#[tauri::command]
async fn save_syzygy_settings(
    app: AppHandle,
    settings: syzygy::SyzygySettings,
) -> AppResult<syzygy::SyzygyInventory> {
    let path = database(&app)?;
    background(move || syzygy::save_syzygy_settings(&path, settings)).await
}

#[tauri::command]
async fn probe_syzygy_position(
    app: AppHandle,
    fen: String,
    fifty_move_rule: Option<bool>,
) -> AppResult<syzygy::SyzygyProbeResult> {
    let path = database(&app)?;
    background(move || syzygy::probe_syzygy_position(&path, &fen, fifty_move_rule)).await
}

// ============================================================================
// Relatórios Exportáveis
// ============================================================================

#[tauri::command]
async fn generate_competitive_report(
    app: AppHandle,
    request: reports::ExportReportRequest,
) -> AppResult<reports::GeneratedReport> {
    let path = database(&app)?;
    background(move || reports::generate_competitive_report(&path, request)).await
}

#[tauri::command]
async fn save_competitive_report_to_file(
    app: AppHandle,
    request: reports::ExportReportRequest,
    output_path: String,
) -> AppResult<reports::GeneratedReport> {
    let path = database(&app)?;
    background(move || {
        reports::save_report_to_file(&path, request, std::path::Path::new(&output_path))
    })
    .await
}

// ============================================================================
// Plataforma Educacional & Pacotes Curriculares (cf-edu-pack-v1)
// ============================================================================

#[tauri::command]
async fn list_edu_packages(app: AppHandle) -> AppResult<Vec<education::schema::EduPackageSummary>> {
    let path = database(&app)?;
    background(move || education::list_edu_packages(&path)).await
}

#[tauri::command]
async fn validate_edu_package_json(
    raw_json: String,
) -> AppResult<education::schema::EduValidationReport> {
    background(move || education::validate_edu_package_json(&raw_json)).await
}

#[tauri::command]
async fn import_edu_package_json(
    app: AppHandle,
    raw_json: String,
) -> AppResult<education::schema::EduValidationReport> {
    let path = database(&app)?;
    background(move || education::import_edu_package_json(&path, &raw_json)).await
}

#[tauri::command]
async fn install_builtin_optional_edu_package(
    app: AppHandle,
    package_id: String,
) -> AppResult<education::schema::EduValidationReport> {
    let path = database(&app)?;
    background(move || education::install_builtin_optional_package(&path, &package_id)).await
}

#[tauri::command]
async fn uninstall_edu_package(app: AppHandle, package_id: String) -> AppResult<()> {
    let path = database(&app)?;
    background(move || education::uninstall_edu_package(&path, &package_id)).await
}

#[tauri::command]
async fn export_edu_package_template_json(package_id: String) -> AppResult<String> {
    background(move || education::export_builtin_package_template_json(&package_id)).await
}

#[tauri::command]
async fn list_edu_courses(
    app: AppHandle,
    domain: Option<String>,
    level: Option<String>,
) -> AppResult<Vec<education::schema::EduCourseOverview>> {
    let path = database(&app)?;
    background(move || education::list_edu_courses(&path, domain.as_deref(), level.as_deref()))
        .await
}

#[tauri::command]
async fn get_edu_lesson_detail(
    app: AppHandle,
    lesson_id: String,
) -> AppResult<education::schema::EduLessonDetail> {
    let path = database(&app)?;
    background(move || education::get_edu_lesson_detail(&path, &lesson_id)).await
}

#[tauri::command]
async fn mark_edu_lesson_read(
    app: AppHandle,
    lesson_id: String,
) -> AppResult<education::schema::EduMasteryBreakdown> {
    let path = database(&app)?;
    background(move || education::mark_edu_lesson_read(&path, &lesson_id)).await
}

#[tauri::command]
async fn save_edu_lesson_notes(
    app: AppHandle,
    lesson_id: String,
    notes: String,
) -> AppResult<education::schema::EduMasteryBreakdown> {
    let path = database(&app)?;
    background(move || education::save_edu_lesson_notes(&path, &lesson_id, &notes)).await
}

#[tauri::command]
async fn submit_edu_activity_attempt(
    app: AppHandle,
    request: education::schema::SubmitActivityAttemptRequest,
) -> AppResult<education::schema::SubmitActivityAttemptResult> {
    let path = database(&app)?;
    background(move || education::submit_edu_activity_attempt(&path, request)).await
}

#[tauri::command]
async fn list_due_edu_reviews(
    app: AppHandle,
) -> AppResult<Vec<education::schema::EduLessonOverview>> {
    let path = database(&app)?;
    background(move || education::list_due_edu_reviews(&path)).await
}

#[tauri::command]
async fn get_diagnostic_questions() -> AppResult<Vec<education::schema::EduDiagnosticQuestion>> {
    Ok(education::get_diagnostic_assessment_questions())
}

#[tauri::command]
async fn submit_diagnostic_assessment(
    app: AppHandle,
    answers: Vec<education::schema::EduDiagnosticAnswer>,
) -> AppResult<education::schema::EduDiagnosticResult> {
    let path = database(&app)?;
    background(move || education::submit_diagnostic_assessment(&path, answers)).await
}

#[tauri::command]
async fn get_latest_diagnostic_assessment(
    app: AppHandle,
) -> AppResult<Option<education::schema::EduDiagnosticResult>> {
    let path = database(&app)?;
    background(move || education::get_latest_diagnostic_assessment(&path)).await
}

// ============================================================================
// ChessForge Tactical Academy (31 Trilhas, 12 Modos, Ciclos, Lichess Cancelável)
// ============================================================================

#[tauri::command]
async fn get_tactical_academy_overview(
    app: AppHandle,
    modality: Option<String>,
) -> AppResult<tactics::schema::TacticalAcademyOverview> {
    let path = database(&app)?;
    background(move || tactics::get_tactical_academy_overview(&path, modality.as_deref())).await
}

#[tauri::command]
async fn install_offline_tactical_pack(app: AppHandle, pack_id: String) -> AppResult<usize> {
    let path = database(&app)?;
    background(move || tactics::tracks::install_offline_tactical_pack(&path, &pack_id)).await
}

#[tauri::command]
async fn uninstall_offline_tactical_pack(app: AppHandle, pack_id: String) -> AppResult<usize> {
    let path = database(&app)?;
    background(move || tactics::tracks::uninstall_offline_tactical_pack(&path, &pack_id)).await
}

#[tauri::command]
async fn import_tactical_lichess_file_cancelable(
    app: AppHandle,
    cancel_state: State<'_, academy::lichess_import::TacticalImportCancelState>,
    file_path: String,
    filter: academy::lichess_import::LichessImportFilter,
) -> AppResult<academy::lichess_import::LichessImportReport> {
    let path = database(&app)?;
    let flag = cancel_state.reset();
    background(move || {
        let rep = academy::lichess_import::import_lichess_puzzles_file_cancelable(
            &path,
            std::path::Path::new(&file_path),
            &filter,
            Some(flag),
        )?;
        let _ = tactics::tracks::sync_tactical_theme_index(&path);
        Ok(rep)
    })
    .await
}

#[tauri::command]
async fn import_tactical_lichess_subset_cancelable(
    app: AppHandle,
    cancel_state: State<'_, academy::lichess_import::TacticalImportCancelState>,
    filter: academy::lichess_import::LichessImportFilter,
) -> AppResult<academy::lichess_import::LichessImportReport> {
    let path = database(&app)?;
    let flag = cancel_state.reset();
    let rep = academy::lichess_import::import_lichess_puzzles_subset_cancelable(
        &path,
        filter,
        Some(flag),
    )
    .await?;
    let path_idx = path.clone();
    let _ = background(move || tactics::tracks::sync_tactical_theme_index(&path_idx)).await;
    Ok(rep)
}

#[tauri::command]
fn cancel_tactical_import(
    cancel_state: State<'_, academy::lichess_import::TacticalImportCancelState>,
) {
    cancel_state.cancel();
}

#[tauri::command]
async fn start_tactical_session(
    app: AppHandle,
    request: tactics::schema::StartTacticalSessionRequest,
) -> AppResult<tactics::schema::TacticalSessionDetail> {
    let path = database(&app)?;
    background(move || tactics::start_tactical_session(&path, request)).await
}

#[tauri::command]
async fn get_tactical_session(
    app: AppHandle,
    session_id: i64,
) -> AppResult<tactics::schema::TacticalSessionDetail> {
    let path = database(&app)?;
    background(move || tactics::get_tactical_session(&path, session_id)).await
}

#[tauri::command]
async fn submit_tactical_session_move(
    app: AppHandle,
    request: tactics::schema::SubmitTacticalSessionMoveRequest,
) -> AppResult<tactics::schema::TacticalValidationOutcome> {
    let path = database(&app)?;
    background(move || tactics::submit_tactical_session_move(&path, request)).await
}

#[tauri::command]
async fn update_tactical_session_status(
    app: AppHandle,
    session_id: i64,
    status: String,
) -> AppResult<tactics::schema::TacticalSessionDetail> {
    let path = database(&app)?;
    background(move || tactics::update_tactical_session_status(&path, session_id, &status)).await
}

#[tauri::command]
async fn verify_tactical_alternative_with_engine(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    exercise_id: i64,
    candidate_move_uci: String,
) -> AppResult<tactics::schema::VerifyAlternativeWithEngineResult> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || {
        let conn = persistence::connect(&path)?;
        let ex = academy::evaluator::load_exercise_by_id(&conn, exercise_id, academy::now_ms())?
            .ok_or_else(|| "Exercício tático não encontrado.".to_owned())?;
        drop(conn);
        tactics::validator::verify_alternative_with_engine(&path, &slot, &ex, &candidate_move_uci)
    })
    .await
}

#[tauri::command]
async fn create_repetition_set(
    app: AppHandle,
    request: tactics::schema::CreateRepetitionSetRequest,
) -> AppResult<tactics::schema::RepetitionSetSummary> {
    let path = database(&app)?;
    background(move || tactics::cycles::create_repetition_set(&path, request)).await
}

#[tauri::command]
async fn list_repetition_sets(
    app: AppHandle,
) -> AppResult<Vec<tactics::schema::RepetitionSetSummary>> {
    let path = database(&app)?;
    background(move || tactics::cycles::list_repetition_sets(&path)).await
}

#[tauri::command]
async fn start_next_repetition_cycle(
    app: AppHandle,
    set_id: i64,
) -> AppResult<tactics::schema::RepetitionCycleDetail> {
    let path = database(&app)?;
    background(move || tactics::cycles::start_next_repetition_cycle(&path, set_id)).await
}

#[tauri::command]
async fn get_repetition_cycle_detail(
    app: AppHandle,
    cycle_id: i64,
) -> AppResult<tactics::schema::RepetitionCycleDetail> {
    let path = database(&app)?;
    background(move || tactics::cycles::get_repetition_cycle_detail(&path, cycle_id)).await
}

#[tauri::command]
async fn submit_repetition_cycle_attempt(
    app: AppHandle,
    request: tactics::schema::SubmitRepetitionCycleAttemptRequest,
) -> AppResult<tactics::schema::SubmitRepetitionCycleAttemptResult> {
    let path = database(&app)?;
    background(move || tactics::cycles::submit_repetition_cycle_attempt(&path, request)).await
}

#[tauri::command]
async fn delete_repetition_set(app: AppHandle, set_id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || tactics::cycles::delete_repetition_set(&path, set_id)).await
}

#[tauri::command]
async fn compute_tactical_priorities(
    app: AppHandle,
    modality: Option<String>,
) -> AppResult<Vec<tactics::schema::TacticalPriorityTheme>> {
    let path = database(&app)?;
    background(move || tactics::priorities::compute_tactical_priorities(&path, modality.as_deref()))
        .await
}

// ============================================================================
// ChessForge Opening Academy (37 famílias, prática adaptativa, lacunas e pipeline editorial)
// ============================================================================

#[tauri::command]
async fn get_opening_academy_overview(
    app: AppHandle,
) -> AppResult<openings::academy_schema::OpeningAcademyOverview> {
    let path = database(&app)?;
    background(move || openings::academy::get_opening_academy_overview(&path)).await
}

#[tauri::command]
async fn get_opening_course_detail(
    app: AppHandle,
    slug: String,
) -> AppResult<openings::academy_schema::OpeningCourseDetail> {
    let path = database(&app)?;
    background(move || openings::academy::get_opening_course_detail(&path, &slug)).await
}

#[tauri::command]
async fn mark_opening_level_studied(
    app: AppHandle,
    slug: String,
    level: String,
) -> AppResult<openings::academy_schema::OpeningCourseProgressView> {
    let path = database(&app)?;
    background(move || openings::academy::mark_opening_level_studied(&path, &slug, &level)).await
}

#[tauri::command]
async fn save_opening_course_notes(
    app: AppHandle,
    slug: String,
    notes: String,
) -> AppResult<openings::academy_schema::OpeningCourseProgressView> {
    let path = database(&app)?;
    background(move || openings::academy::save_opening_course_notes(&path, &slug, &notes)).await
}

#[tauri::command]
async fn analyze_repertoire_vs_real_games(
    app: AppHandle,
    repertoire_id: i64,
    generate_srs_cards: bool,
) -> AppResult<openings::academy_schema::RepertoireComparisonReport> {
    let path = database(&app)?;
    background(move || {
        openings::academy::analyze_repertoire_vs_real_games(
            &path,
            repertoire_id,
            generate_srs_cards,
        )
    })
    .await
}

#[tauri::command]
async fn next_opening_practice_prompt(
    app: AppHandle,
    request: openings::academy_schema::OpeningPracticeRequest,
) -> AppResult<openings::academy_schema::OpeningPracticePrompt> {
    let path = database(&app)?;
    background(move || openings::academy::next_opening_practice_prompt(&path, request)).await
}

#[tauri::command]
async fn submit_opening_practice_move(
    app: AppHandle,
    request: openings::academy_schema::SubmitOpeningPracticeMoveRequest,
) -> AppResult<openings::academy_schema::SubmitOpeningPracticeMoveResult> {
    let path = database(&app)?;
    background(move || openings::academy::submit_opening_practice_move(&path, request)).await
}

#[tauri::command]
async fn list_opening_editorial_items(
    app: AppHandle,
    opening_slug: Option<String>,
) -> AppResult<Vec<openings::academy_schema::OpeningEditorialItem>> {
    let path = database(&app)?;
    background(move || {
        openings::academy::list_opening_editorial_items(&path, opening_slug.as_deref())
    })
    .await
}

#[tauri::command]
async fn create_opening_editorial_item(
    app: AppHandle,
    request: openings::academy_schema::CreateEditorialItemRequest,
) -> AppResult<openings::academy_schema::OpeningEditorialItem> {
    let path = database(&app)?;
    background(move || openings::academy::create_opening_editorial_item(&path, request)).await
}

#[tauri::command]
async fn auto_validate_opening_editorial_item(
    app: AppHandle,
    item_id: i64,
) -> AppResult<openings::academy_schema::OpeningEditorialItem> {
    let path = database(&app)?;
    background(move || openings::academy::auto_validate_opening_editorial_item(&path, item_id))
        .await
}

#[tauri::command]
async fn check_opening_editorial_item_with_stockfish(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    item_id: i64,
) -> AppResult<openings::academy_schema::OpeningEditorialItem> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || {
        openings::academy::check_opening_editorial_item_with_stockfish(&path, &slot, item_id)
    })
    .await
}

#[tauri::command]
async fn transition_opening_editorial_status(
    app: AppHandle,
    item_id: i64,
    next_status: String,
    reviewer_note: String,
) -> AppResult<openings::academy_schema::OpeningEditorialItem> {
    let path = database(&app)?;
    background(move || {
        openings::academy::transition_opening_editorial_status(
            &path,
            item_id,
            &next_status,
            &reviewer_note,
        )
    })
    .await
}

// ============================================================================
// ChessForge Endgame Academy (40 módulos, 10 modos, Syzygy/Stockfish e integração real)
// ============================================================================

#[tauri::command]
async fn get_endgame_academy_overview(
    app: AppHandle,
) -> AppResult<endgames::schema::EndgameAcademyOverview> {
    let path = database(&app)?;
    background(move || endgames::get_endgame_academy_overview(&path)).await
}

#[tauri::command]
async fn get_endgame_module_detail(
    app: AppHandle,
    slug: String,
) -> AppResult<endgames::schema::EndgameModuleDetail> {
    let path = database(&app)?;
    background(move || endgames::get_endgame_module_detail(&path, &slug)).await
}

#[tauri::command]
async fn complete_endgame_study_step(
    app: AppHandle,
    slug: String,
    step_kind: String,
) -> AppResult<endgames::schema::EndgameModuleProgressView> {
    let path = database(&app)?;
    background(move || endgames::complete_endgame_study_step(&path, &slug, &step_kind)).await
}

#[tauri::command]
async fn save_endgame_notes(
    app: AppHandle,
    slug: String,
    notes: String,
) -> AppResult<endgames::schema::EndgameModuleProgressView> {
    let path = database(&app)?;
    background(move || endgames::save_endgame_notes(&path, &slug, &notes)).await
}

#[tauri::command]
async fn start_endgame_session(
    app: AppHandle,
    request: endgames::schema::StartEndgameSessionRequest,
) -> AppResult<endgames::schema::EndgameSessionDetail> {
    let path = database(&app)?;
    background(move || endgames::start_endgame_session(&path, request)).await
}

#[tauri::command]
async fn get_endgame_session(
    app: AppHandle,
    session_id: i64,
) -> AppResult<endgames::schema::EndgameSessionDetail> {
    let path = database(&app)?;
    background(move || endgames::get_endgame_session(&path, session_id)).await
}

#[tauri::command]
async fn submit_endgame_move(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    request: endgames::schema::SubmitEndgameMoveRequest,
) -> AppResult<endgames::schema::EndgameMoveEvaluation> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || endgames::submit_endgame_move(&path, &slot, request)).await
}

#[tauri::command]
async fn play_endgame_vs_engine_move(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    request: endgames::schema::PlayEndgameVsEngineRequest,
) -> AppResult<endgames::schema::PlayEndgameVsEngineResponse> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || endgames::play_vs_engine(&path, &slot, request)).await
}

#[tauri::command]
async fn analyze_player_endgames(
    app: AppHandle,
    auto_generate_exercises: bool,
) -> AppResult<endgames::schema::PlayerEndgameDiagnosticReport> {
    let path = database(&app)?;
    background(move || {
        endgames::player_analysis::analyze_player_endgames(&path, auto_generate_exercises)
    })
    .await
}

// ============================================================================
// ChessForge Strategy Academy (28 conceitos, Lab. de Cálculo, Adivinhe o Lance)
// ============================================================================

#[tauri::command]
async fn get_strategy_academy_overview(
    app: AppHandle,
) -> AppResult<strategy::schema::StrategyAcademyOverview> {
    let path = database(&app)?;
    background(move || strategy::get_strategy_academy_overview(&path)).await
}

#[tauri::command]
async fn get_strategy_concept_detail(
    app: AppHandle,
    slug: String,
) -> AppResult<strategy::schema::StrategyConceptDetail> {
    let path = database(&app)?;
    background(move || strategy::get_strategy_concept_detail(&path, &slug)).await
}

#[tauri::command]
async fn complete_strategy_step(
    app: AppHandle,
    slug: String,
    step_kind: String,
) -> AppResult<strategy::schema::StrategyConceptProgressView> {
    let path = database(&app)?;
    background(move || strategy::complete_strategy_step(&path, &slug, &step_kind)).await
}

#[tauri::command]
async fn save_strategy_notes(
    app: AppHandle,
    slug: String,
    notes: String,
) -> AppResult<strategy::schema::StrategyConceptProgressView> {
    let path = database(&app)?;
    background(move || strategy::save_strategy_notes(&path, &slug, &notes)).await
}

#[tauri::command]
async fn list_calculation_exercises(
    category: Option<String>,
) -> AppResult<Vec<strategy::schema::CalculationExerciseItem>> {
    background(move || strategy::list_calculation_exercises(category.as_deref())).await
}

#[tauri::command]
async fn submit_calculation_proposal(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    request: strategy::schema::SubmitCalculationProposalRequest,
) -> AppResult<strategy::schema::CalculationProposalResult> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || strategy::submit_calculation_proposal(&path, &slot, request)).await
}

#[tauri::command]
async fn submit_guess_move(
    app: AppHandle,
    engine_slot: State<'_, engine::EngineSlot>,
    request: strategy::schema::SubmitGuessMoveRequest,
) -> AppResult<strategy::schema::GuessMoveResult> {
    let path = database(&app)?;
    let slot = engine_slot.inner().clone();
    background(move || strategy::submit_guess_move(&path, &slot, request)).await
}

#[tauri::command]
async fn analyze_player_strategy_integration(
    app: AppHandle,
) -> AppResult<strategy::schema::StrategyPlayerIntegrationReport> {
    let path = database(&app)?;
    background(move || strategy::analyze_player_strategy_integration(&path)).await
}

// ============================================================================
// ChessForge Library (Acervo Histórico, Livros de Referência, Biblioteca Privada PDFs,
// Conversor de Notação com Revisão Humana e Pipeline Editorial)
// ============================================================================

#[tauri::command]
async fn search_library_overview(
    app: AppHandle,
    request: library::schema::LibrarySearchRequest,
) -> AppResult<library::schema::LibraryOverview> {
    let path = database(&app)?;
    background(move || library::search_library_overview(&path, request)).await
}

#[tauri::command]
async fn get_library_game_detail(
    app: AppHandle,
    game_id: String,
) -> AppResult<library::schema::LibraryGameDetail> {
    let path = database(&app)?;
    background(move || library::get_library_game_detail(&path, &game_id)).await
}

#[tauri::command]
async fn toggle_library_favorite(
    app: AppHandle,
    item_kind: String,
    item_id: String,
) -> AppResult<bool> {
    let path = database(&app)?;
    background(move || library::toggle_library_favorite(&path, &item_kind, &item_id)).await
}

#[tauri::command]
async fn update_library_progress(
    app: AppHandle,
    request: library::schema::UpdateLibraryProgressRequest,
) -> AppResult<library::schema::LibraryStudyProgressView> {
    let path = database(&app)?;
    background(move || library::update_library_progress(&path, request)).await
}

#[tauri::command]
async fn add_library_comment(
    app: AppHandle,
    request: library::schema::AddLibraryCommentRequest,
) -> AppResult<library::schema::LibraryCommentView> {
    let path = database(&app)?;
    background(move || library::add_library_comment(&path, request)).await
}

#[tauri::command]
async fn submit_library_guess_move(
    app: AppHandle,
    request: library::schema::LibraryGuessMoveRequest,
) -> AppResult<library::schema::LibraryGuessMoveResult> {
    let path = database(&app)?;
    background(move || library::submit_library_guess_move(&path, request)).await
}

#[tauri::command]
async fn export_library_game_pgn(app: AppHandle, game_id: String) -> AppResult<String> {
    let path = database(&app)?;
    background(move || library::export_library_game_pgn(&path, &game_id)).await
}

#[tauri::command]
async fn import_private_pdf(
    app: AppHandle,
    request: library::schema::ImportPrivatePdfRequest,
) -> AppResult<library::schema::PrivatePdfView> {
    let path = database(&app)?;
    background(move || library::private_pdf::import_private_pdf(&path, request)).await
}

#[tauri::command]
async fn list_private_pdfs(app: AppHandle) -> AppResult<Vec<library::schema::PrivatePdfView>> {
    let path = database(&app)?;
    background(move || library::private_pdf::list_private_pdfs(&path)).await
}

#[tauri::command]
async fn read_private_pdf_base64(app: AppHandle, pdf_id: String) -> AppResult<String> {
    let path = database(&app)?;
    background(move || library::private_pdf::read_private_pdf_base64(&path, &pdf_id)).await
}

#[tauri::command]
async fn update_private_pdf_state(
    app: AppHandle,
    request: library::schema::UpdatePrivatePdfStateRequest,
) -> AppResult<library::schema::PrivatePdfView> {
    let path = database(&app)?;
    background(move || library::private_pdf::update_private_pdf_state(&path, request)).await
}

#[tauri::command]
async fn add_private_pdf_link(
    app: AppHandle,
    request: library::schema::AddPrivatePdfLinkRequest,
) -> AppResult<library::schema::PrivatePdfView> {
    let path = database(&app)?;
    background(move || library::private_pdf::add_private_pdf_link(&path, request)).await
}

#[tauri::command]
async fn delete_private_pdf(app: AppHandle, pdf_id: String) -> AppResult<()> {
    let path = database(&app)?;
    background(move || library::private_pdf::delete_private_pdf(&path, &pdf_id)).await
}

#[tauri::command]
async fn convert_chess_notation(
    app: AppHandle,
    request: library::schema::ConvertChessNotationRequest,
) -> AppResult<library::schema::NotationConversionView> {
    let path = database(&app)?;
    background(move || library::notation::convert_chess_notation(&path, request)).await
}

#[tauri::command]
async fn approve_notation_conversion(
    app: AppHandle,
    conversion_id: i64,
    edited_pgn: String,
    reviewer_notes: String,
) -> AppResult<library::schema::NotationConversionView> {
    let path = database(&app)?;
    background(move || {
        library::notation::approve_notation_conversion(
            &path,
            conversion_id,
            &edited_pgn,
            &reviewer_notes,
        )
    })
    .await
}

#[tauri::command]
async fn import_editorial_pgn_batch(
    app: AppHandle,
    input: library::schema::EditorialManifestInput,
) -> AppResult<library::schema::EditorialBatchImportReport> {
    let path = database(&app)?;
    background(move || library::editorial::import_editorial_pgn_batch(&path, input)).await
}

#[tauri::command]
async fn list_editorial_packages(
    app: AppHandle,
) -> AppResult<Vec<library::schema::EditorialPackageView>> {
    let path = database(&app)?;
    background(move || library::editorial::list_editorial_packages(&path)).await
}

#[tauri::command]
async fn publish_editorial_package(
    app: AppHandle,
    package_id: String,
) -> AppResult<library::schema::EditorialPackageView> {
    let path = database(&app)?;
    background(move || library::editorial::publish_editorial_package(&path, &package_id)).await
}

#[tauri::command]
async fn list_books_shelf_overview(
    app: AppHandle,
    filter: books::schema::BooksShelfFilter,
) -> AppResult<books::schema::BooksShelfOverview> {
    let path = database(&app)?;
    background(move || books::list_books_shelf_overview(&path, filter)).await
}

#[tauri::command]
async fn get_book_detail(
    app: AppHandle,
    book_id: String,
) -> AppResult<books::schema::BookDetailView> {
    let path = database(&app)?;
    background(move || books::get_book_detail(&path, &book_id)).await
}

#[tauri::command]
async fn toggle_book_favorite(app: AppHandle, book_id: String) -> AppResult<bool> {
    let path = database(&app)?;
    background(move || books::toggle_book_favorite(&path, &book_id)).await
}

#[tauri::command]
async fn set_book_installed(
    app: AppHandle,
    book_id: String,
    installed: bool,
) -> AppResult<books::schema::BookSummaryView> {
    let path = database(&app)?;
    background(move || books::set_book_installed(&path, &book_id, installed)).await
}

#[tauri::command]
async fn export_demo_book_pack_json(book_id: Option<String>) -> AppResult<String> {
    background(move || books::export_demo_book_pack_json(book_id.as_deref())).await
}

#[tauri::command]
async fn import_book_pack_json(
    app: AppHandle,
    raw_json: String,
) -> AppResult<books::schema::BookImportJobView> {
    let path = database(&app)?;
    background(move || books::import_book_pack_json(&path, &raw_json)).await
}

#[tauri::command]
async fn save_book_checkpoint(
    app: AppHandle,
    req: books::schema::SaveBookCheckpointRequest,
) -> AppResult<books::schema::BookProgressView> {
    let path = database(&app)?;
    background(move || books::save_book_checkpoint(&path, req)).await
}

#[tauri::command]
async fn add_book_annotation(
    app: AppHandle,
    req: books::schema::AddBookAnnotationRequest,
) -> AppResult<books::schema::BookAnnotationView> {
    let path = database(&app)?;
    background(move || books::add_book_annotation(&path, req)).await
}

#[tauri::command]
async fn link_book_pdf_and_page(
    app: AppHandle,
    req: books::schema::LinkBookPdfAndPageRequest,
) -> AppResult<books::schema::BookPageReferenceView> {
    let path = database(&app)?;
    background(move || books::link_book_pdf_and_page(&path, req)).await
}

#[tauri::command]
async fn submit_book_attempt(
    app: AppHandle,
    req: books::schema::SubmitBookAttemptRequest,
) -> AppResult<books::schema::SubmitBookAttemptResult> {
    let path = database(&app)?;
    background(move || books::submit_book_attempt(&path, req)).await
}

#[tauri::command]
async fn list_book_review_queue(
    app: AppHandle,
    book_id: Option<String>,
) -> AppResult<Vec<books::schema::BookReviewItemView>> {
    let path = database(&app)?;
    background(move || books::list_book_review_queue(&path, book_id.as_deref())).await
}

#[tauri::command]
async fn get_onboarding_state(
    app: AppHandle,
    profile_key: Option<i64>,
) -> AppResult<onboarding::OnboardingStateView> {
    let path = database(&app)?;
    background(move || onboarding::get_onboarding_state(&path, profile_key)).await
}

#[tauri::command]
async fn save_onboarding_draft(
    app: AppHandle,
    req: onboarding::SaveOnboardingDraftRequest,
) -> AppResult<onboarding::OnboardingStateView> {
    let path = database(&app)?;
    background(move || onboarding::save_onboarding_draft(&path, req)).await
}

#[tauri::command]
async fn complete_onboarding(
    app: AppHandle,
    req: onboarding::CompleteOnboardingRequest,
) -> AppResult<onboarding::OnboardingStateView> {
    let path = database(&app)?;
    background(move || onboarding::complete_onboarding(&path, req)).await
}

#[tauri::command]
async fn skip_onboarding(
    app: AppHandle,
    profile_key: Option<i64>,
) -> AppResult<onboarding::OnboardingStateView> {
    let path = database(&app)?;
    background(move || onboarding::skip_onboarding(&path, profile_key)).await
}

#[tauri::command]
async fn add_rating_entry(
    app: AppHandle,
    input: onboarding::RatingEntryInput,
) -> AppResult<onboarding::PlayerRatingEntry> {
    let path = database(&app)?;
    background(move || onboarding::add_rating_entry(&path, input)).await
}

#[tauri::command]
async fn list_rating_history(
    app: AppHandle,
    profile_key: Option<i64>,
) -> AppResult<Vec<onboarding::PlayerRatingEntry>> {
    let path = database(&app)?;
    background(move || onboarding::list_rating_history(&path, profile_key)).await
}

#[tauri::command]
async fn save_training_goal(
    app: AppHandle,
    input: onboarding::TrainingGoalInput,
) -> AppResult<onboarding::TrainingGoalEntry> {
    let path = database(&app)?;
    background(move || onboarding::save_training_goal(&path, input)).await
}

#[tauri::command]
async fn delete_training_goal(app: AppHandle, goal_id: i64) -> AppResult<()> {
    let path = database(&app)?;
    background(move || onboarding::delete_training_goal(&path, goal_id)).await
}

#[tauri::command]
async fn save_training_availability(
    app: AppHandle,
    profile_key: Option<i64>,
    days: Vec<onboarding::DayAvailabilityEntry>,
) -> AppResult<Vec<onboarding::DayAvailabilityEntry>> {
    let path = database(&app)?;
    background(move || onboarding::save_training_availability(&path, profile_key, days)).await
}

#[tauri::command]
async fn get_today_workout(
    app: AppHandle,
    profile_key: Option<i64>,
    date_ymd: Option<String>,
) -> AppResult<onboarding::TodayWorkoutView> {
    let path = database(&app)?;
    background(move || onboarding::get_today_workout(&path, profile_key, date_ymd)).await
}

#[tauri::command]
async fn update_daily_task(
    app: AppHandle,
    req: onboarding::UpdateDailyTaskRequest,
) -> AppResult<onboarding::TodayWorkoutView> {
    let path = database(&app)?;
    background(move || onboarding::update_daily_task(&path, req)).await
}

#[tauri::command]
async fn get_evolution_overview(
    app: AppHandle,
    profile_key: Option<i64>,
) -> AppResult<onboarding::EvolutionOverviewView> {
    let path = database(&app)?;
    background(move || onboarding::get_evolution_overview(&path, profile_key)).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shutdown_started = AtomicBool::new(false);
    let engine_slot = engine::EngineSlot::default();
    let analysis_queue = analysis::AnalysisQueueState::new(engine_slot.clone());

    tauri::Builder::default()
        .setup(|app| {
            engine::register_bundled_resource_dir(app.path().resource_dir().ok());
            Ok(())
        })
        .manage(engine_slot)
        .manage(analysis_queue)
        .manage(online::SyncState::default())
        .manage(academy::lichess_import::TacticalImportCancelState::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_platform_info,
            get_technical_diagnostics,
            load_dashboard_snapshot,
            load_local,
            save_workspace,
            import_catalog_games,
            list_catalog_games,
            load_catalog_game,
            delete_catalog_game,
            load_studio_overview,
            list_player_profiles,
            save_player_profile,
            delete_player_profile,
            upsert_player_account,
            delete_player_account,
            set_game_ownership,
            sync_public_games,
            validate_sync_batch,
            cancel_public_sync,
            list_sync_runs,
            list_rejected_sync_games,
            retry_rejected_sync_game,
            dismiss_rejected_sync_game,
            list_deleted_tombstones,
            restore_deleted_tombstone,
            save_settings,
            analyze_position,
            cancel_analysis,
            engine_status,
            load_game_analysis,
            export_annotated_pgn,
            enqueue_analysis_games,
            enqueue_unanalyzed_games,
            get_analysis_queue,
            pause_analysis_queue,
            resume_analysis_queue,
            cancel_analysis_job,
            cancel_all_analysis_jobs,
            clear_finished_analysis_jobs,
            clear_position_eval_cache,
            load_player_intelligence,
            reindex_player_intelligence,
            get_opening_dataset_metadata,
            explore_opening,
            list_repertoires,
            save_repertoire,
            delete_repertoire,
            load_repertoire_tree,
            add_repertoire_move,
            remove_repertoire_edge,
            promote_repertoire_edge,
            update_repertoire_edge,
            update_repertoire_node,
            link_repertoire_reference_game,
            unlink_repertoire_reference_game,
            import_repertoire_pgn,
            export_repertoire_pgn,
            sync_srs_training_cards,
            list_srs_deck,
            submit_srs_review,
            get_academy_overview,
            list_academy_exercises,
            import_lichess_puzzles_file,
            import_lichess_puzzles_text,
            import_lichess_puzzles_subset,
            generate_own_game_exercises,
            evaluate_academy_attempt,
            play_engine_practice_move,
            get_coach_profile,
            save_coach_profile,
            generate_adaptive_coach_plan,
            get_coach_report,
            log_coach_session,
            export_portable_backup_json,
            export_portable_backup_to_file,
            inspect_portable_backup_json,
            inspect_portable_backup_file,
            apply_portable_backup_json,
            apply_portable_backup_file,
            get_pro_index_status,
            index_pro_database,
            search_pro_database,
            list_tournaments,
            save_tournament,
            get_tournament_detail,
            regenerate_tournament_prep_plan,
            update_tournament_prep_item,
            save_tournament_round,
            delete_tournament,
            list_opponents,
            save_opponent,
            delete_opponent,
            import_opponent_games,
            generate_opponent_prep_report,
            list_configured_engines,
            save_configured_engine,
            delete_configured_engine,
            compare_engines_on_position,
            play_sparring_move,
            inspect_syzygy_inventory,
            save_syzygy_settings,
            probe_syzygy_position,
            generate_competitive_report,
            save_competitive_report_to_file,
            list_edu_packages,
            validate_edu_package_json,
            import_edu_package_json,
            install_builtin_optional_edu_package,
            uninstall_edu_package,
            export_edu_package_template_json,
            list_edu_courses,
            get_edu_lesson_detail,
            mark_edu_lesson_read,
            save_edu_lesson_notes,
            submit_edu_activity_attempt,
            list_due_edu_reviews,
            get_diagnostic_questions,
            submit_diagnostic_assessment,
            get_latest_diagnostic_assessment,
            get_tactical_academy_overview,
            install_offline_tactical_pack,
            uninstall_offline_tactical_pack,
            import_tactical_lichess_file_cancelable,
            import_tactical_lichess_subset_cancelable,
            cancel_tactical_import,
            start_tactical_session,
            get_tactical_session,
            submit_tactical_session_move,
            update_tactical_session_status,
            verify_tactical_alternative_with_engine,
            create_repetition_set,
            list_repetition_sets,
            start_next_repetition_cycle,
            get_repetition_cycle_detail,
            submit_repetition_cycle_attempt,
            delete_repetition_set,
            compute_tactical_priorities,
            get_opening_academy_overview,
            get_opening_course_detail,
            mark_opening_level_studied,
            save_opening_course_notes,
            analyze_repertoire_vs_real_games,
            next_opening_practice_prompt,
            submit_opening_practice_move,
            list_opening_editorial_items,
            create_opening_editorial_item,
            auto_validate_opening_editorial_item,
            check_opening_editorial_item_with_stockfish,
            transition_opening_editorial_status,
            get_endgame_academy_overview,
            get_endgame_module_detail,
            complete_endgame_study_step,
            save_endgame_notes,
            start_endgame_session,
            get_endgame_session,
            submit_endgame_move,
            play_endgame_vs_engine_move,
            analyze_player_endgames,
            get_strategy_academy_overview,
            get_strategy_concept_detail,
            complete_strategy_step,
            save_strategy_notes,
            list_calculation_exercises,
            submit_calculation_proposal,
            submit_guess_move,
            analyze_player_strategy_integration,
            search_library_overview,
            get_library_game_detail,
            toggle_library_favorite,
            update_library_progress,
            add_library_comment,
            submit_library_guess_move,
            export_library_game_pgn,
            import_private_pdf,
            list_private_pdfs,
            read_private_pdf_base64,
            update_private_pdf_state,
            add_private_pdf_link,
            delete_private_pdf,
            convert_chess_notation,
            approve_notation_conversion,
            import_editorial_pgn_batch,
            list_editorial_packages,
            publish_editorial_package,
            list_books_shelf_overview,
            get_book_detail,
            toggle_book_favorite,
            set_book_installed,
            export_demo_book_pack_json,
            import_book_pack_json,
            save_book_checkpoint,
            add_book_annotation,
            link_book_pdf_and_page,
            submit_book_attempt,
            list_book_review_queue,
            get_onboarding_state,
            save_onboarding_draft,
            complete_onboarding,
            skip_onboarding,
            add_rating_entry,
            list_rating_history,
            save_training_goal,
            delete_training_goal,
            save_training_availability,
            get_today_workout,
            update_daily_task,
            get_evolution_overview
        ])
        .build(tauri::generate_context!())
        .expect("Falha ao iniciar ChessForge")
        .run(move |app, event| {
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) && !shutdown_started.swap(true, Ordering::SeqCst)
            {
                app.state::<analysis::AnalysisQueueState>().shutdown();
                app.state::<engine::EngineSlot>().shutdown();
                app.state::<online::SyncState>().shutdown();
            }
        });
}
