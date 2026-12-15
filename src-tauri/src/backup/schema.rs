use serde::{Deserialize, Serialize};

pub const BACKUP_FORMAT_VERSION: &str = "cf-backup-v1";
pub const CURRENT_SCHEMA_VERSION: i32 = 19;
pub const MIN_COMPATIBLE_SCHEMA: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupMode {
    Import,
    Merge,
    Restore,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecordCounts {
    pub profiles: usize,
    pub accounts: usize,
    pub games: usize,
    pub game_sources: usize,
    pub tombstones: usize,
    pub analyses: usize,
    pub move_analyses: usize,
    pub intelligence_tags: usize,
    pub repertoires: usize,
    pub repertoire_nodes: usize,
    pub repertoire_edges: usize,
    pub srs_cards: usize,
    pub srs_review_logs: usize,
    pub academy_exercises: usize,
    pub academy_attempts: usize,
    pub coach_plans: usize,
    pub coach_sessions: usize,
    #[serde(default)]
    pub book_progress_items: usize,
    #[serde(default)]
    pub book_annotations: usize,
    #[serde(default)]
    pub book_attempts: usize,
    #[serde(default)]
    pub book_reviews: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format_version: String,
    pub app_version: String,
    pub schema_version: i32,
    pub min_compatible_schema: i32,
    pub source_platform: String,
    pub created_at_ms: i64,
    pub encrypted: bool,
    #[serde(default)]
    pub kdf: Option<String>,
    #[serde(default)]
    pub cipher: Option<String>,
    #[serde(default)]
    pub salt_b64: Option<String>,
    #[serde(default)]
    pub nonce_b64: Option<String>,
    pub payload_sha256: String,
    pub payload_bytes: usize,
    pub record_counts: BackupRecordCounts,
    #[serde(default)]
    pub excluded_fields: Vec<String>,
}

impl BackupManifest {
    /// Gera o AAD canônico autenticado junto ao texto cifrado para impedir adulteração do manifesto.
    pub fn canonical_aad(&self) -> Vec<u8> {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.format_version,
            self.schema_version,
            self.source_platform,
            self.created_at_ms,
            self.payload_sha256,
            self.payload_bytes
        )
        .into_bytes()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEnvelope {
    pub manifest: BackupManifest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<BackupPayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ciphertext_b64: Option<String>,
}

/// Preferências estritamente portáveis entre Windows e Android.
/// NUNCA inclui `engine_path`, credenciais, tokens ou caminhos locais do sistema de arquivos.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortablePreferences {
    pub theme: String,
    #[serde(default)]
    pub sync_on_startup: bool,
    #[serde(default = "default_threads")]
    pub analysis_threads: i32,
    #[serde(default = "default_hash")]
    pub analysis_hash_mb: i32,
    #[serde(default = "default_bg_threads")]
    pub background_analysis_threads: i32,
    #[serde(default)]
    pub show_advanced_technical: bool,
    #[serde(default = "default_true_portable")]
    pub enable_gamification: bool,
    #[serde(default)]
    pub reduce_animations: bool,
    #[serde(default = "default_true_portable")]
    pub sound_effects: bool,
    #[serde(default)]
    pub informal_blunder_label: bool,
}

fn default_true_portable() -> bool {
    true
}

fn default_threads() -> i32 {
    2
}
fn default_hash() -> i32 {
    64
}
fn default_bg_threads() -> i32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupWorkspace {
    pub pgn: String,
    pub cursor: i64,
    pub flipped: bool,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupProfile {
    pub id: i64,
    pub display_name: String,
    pub is_primary: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupAccount {
    pub id: i64,
    pub profile_id: i64,
    pub platform: String,
    pub username: String,
    pub display_username: String,
    pub auto_sync: bool,
    pub last_synced_at_ms: Option<i64>,
    pub last_reconciled_at_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupGame {
    pub id: i64,
    pub fingerprint_b64: String,
    pub white: String,
    pub black: String,
    pub event: String,
    pub site: String,
    pub played_on: String,
    pub round: String,
    pub result: String,
    pub search_text: String,
    pub search_folded: String,
    pub initial_fen: String,
    pub ply_count: i64,
    pub pgn: String,
    pub imported_at: String,
    pub eco: String,
    pub white_elo: Option<i64>,
    pub black_elo: Option<i64>,
    pub time_control: String,
    pub ownership: String,
    pub profile_id: Option<i64>,
    pub player_color: Option<String>,
    pub played_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub raw_modality: String,
    pub normalized_modality: String,
    pub modality_method: String,
    pub time_control_raw: String,
    pub time_control_normalized: String,
    pub initial_time_sec: Option<i64>,
    pub increment_sec: Option<i64>,
    pub time_control_origin: String,
    pub termination: String,
    pub opening_name: String,
    pub rated: Option<i64>,
    pub source_url: String,
    pub has_clocks: bool,
    pub clocks_json: String,
    pub analysis_status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupGameSource {
    pub platform: String,
    pub external_id: String,
    pub game_id: i64,
    pub account_id: Option<i64>,
    pub played_at_ms: Option<i64>,
    pub white_rating: Option<i64>,
    pub black_rating: Option<i64>,
    pub modality: Option<String>,
    pub time_control: Option<String>,
    pub rated: Option<i64>,
    pub eco: Option<String>,
    pub source_url: String,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub player_color: Option<String>,
    pub normalized_modality: String,
    pub modality_method: String,
    pub time_control_normalized: String,
    pub initial_time_sec: Option<i64>,
    pub increment_sec: Option<i64>,
    pub termination: String,
    pub opening_name: String,
    pub has_clocks: bool,
    pub clocks_json: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupTombstone {
    pub platform: String,
    pub external_id: String,
    pub deleted_at: String,
    pub white: String,
    pub black: String,
    pub played_on: String,
    pub source_url: String,
    pub pgn: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupGameAnalysis {
    pub id: i64,
    pub game_id: i64,
    pub engine_name: String,
    pub nnue_network: String,
    pub algo_version: String,
    pub profile_name: String,
    pub options_json: String,
    pub budget_json: String,
    pub status: String,
    pub total_plies: i64,
    pub evaluated_plies: i64,
    pub coverage_pct: f64,
    pub low_confidence_plies: i64,
    pub white_accuracy: Option<f64>,
    pub black_accuracy: Option<f64>,
    pub white_acpl: Option<f64>,
    pub black_acpl: Option<f64>,
    pub white_acpl_samples: i64,
    pub black_acpl_samples: i64,
    pub white_counts_json: String,
    pub black_counts_json: String,
    pub critical_plies_json: String,
    pub elapsed_ms: i64,
    pub total_nodes: i64,
    pub cache_hits: i64,
    pub error_message: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMoveAnalysis {
    pub analysis_id: i64,
    pub ply: i64,
    pub side: String,
    pub move_uci: String,
    pub move_san: String,
    pub fen_before: String,
    pub fen_after: String,
    pub eval_before_json: Option<String>,
    pub eval_after_json: Option<String>,
    pub depth_before: Option<i64>,
    pub depth_after: Option<i64>,
    pub win_pct_before: Option<f64>,
    pub win_pct_after: Option<f64>,
    pub win_pct_loss: Option<f64>,
    pub wdl_expected_before: Option<f64>,
    pub wdl_expected_after: Option<f64>,
    pub cpl: Option<f64>,
    pub accuracy: Option<f64>,
    pub classification: String,
    pub best_move_uci: Option<String>,
    pub alternatives_json: String,
    pub reason: String,
    pub is_critical: bool,
    pub low_confidence: bool,
    pub budget_comparable: bool,
    pub clock_sec: Option<f64>,
    pub time_spent_sec: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupIntelligenceIndex {
    pub analysis_id: i64,
    pub game_id: i64,
    pub intel_version: String,
    pub white_reached_winning: bool,
    pub black_reached_winning: bool,
    pub white_reached_inferior: bool,
    pub black_reached_inferior: bool,
    pub opportunities_json: String,
    pub indexed_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDiagnosticTag {
    pub analysis_id: i64,
    pub game_id: i64,
    pub ply: i64,
    pub side: String,
    pub phase: String,
    pub pattern: String,
    pub confidence: f64,
    pub win_pct_loss: f64,
    pub cpl: Option<f64>,
    pub evidence: String,
    pub under_time_pressure: bool,
    pub intel_version: String,
}

fn default_backup_modality_scope() -> String {
    "all".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRepertoire {
    pub id: i64,
    pub name: String,
    pub color: String,
    #[serde(default = "default_backup_modality_scope")]
    pub modality_scope: String,
    pub description: String,
    pub root_fen: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRepertoireNode {
    pub repertoire_id: i64,
    pub pos_key: String,
    pub fen: String,
    pub comment: String,
    pub markings_json: String,
    pub eco: String,
    pub opening_name: String,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRepertoireEdge {
    pub repertoire_id: i64,
    pub parent_pos_key: String,
    pub move_uci: String,
    pub move_san: String,
    pub child_pos_key: String,
    pub is_mainline: bool,
    pub is_preferred: bool,
    pub priority_order: i64,
    pub comment: String,
    pub nag: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRepertoireReference {
    pub repertoire_id: i64,
    pub pos_key: String,
    pub game_id: i64,
    pub note: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSrsCard {
    pub id: i64,
    pub repertoire_id: Option<i64>,
    pub pos_key: String,
    pub fen: String,
    pub color: String,
    pub expected_moves_json: String,
    pub explanation: String,
    pub source_kind: String,
    pub source_game_id: Option<i64>,
    pub source_ply: Option<i64>,
    pub eco: String,
    pub opening_name: String,
    pub algo_version: String,
    pub state: String,
    pub stability: f64,
    pub difficulty: f64,
    pub elapsed_days: f64,
    pub scheduled_days: f64,
    pub reps: i64,
    pub lapses: i64,
    pub last_review_ms: Option<i64>,
    pub due_ms: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSrsReviewLog {
    pub card_id: i64,
    pub rating: i64,
    pub played_move_uci: String,
    pub correct: bool,
    pub response_time_ms: i64,
    pub state_before: String,
    pub stability_before: f64,
    pub difficulty_before: f64,
    pub stability_after: f64,
    pub difficulty_after: f64,
    pub scheduled_days: f64,
    pub algo_version: String,
    pub reviewed_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupAcademyExercise {
    pub id: i64,
    pub external_key: String,
    pub source_kind: String,
    pub source_attribution: String,
    pub source_license: String,
    pub source_url: String,
    pub source_game_id: Option<i64>,
    pub source_ply: Option<i64>,
    pub title: String,
    pub prompt_fen: String,
    pub setup_fen: String,
    pub setup_move_uci: String,
    pub setup_move_san: String,
    pub pos_key: String,
    pub player_color: String,
    pub solution_uci_json: String,
    pub solution_san_json: String,
    pub equivalent_first_moves_json: String,
    pub category: String,
    pub phase: String,
    pub themes_json: String,
    pub error_pattern: String,
    pub endgame_type: String,
    pub opening_eco: String,
    pub opening_tags: String,
    pub difficulty_rating: i64,
    pub popularity: i64,
    pub pedagogical_score: f64,
    pub priority_score: f64,
    pub objective: String,
    pub explanation: String,
    pub hint_text: String,
    pub created_at_ms: i64,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_difficulty: f64,
    pub srs_reps: i64,
    pub srs_lapses: i64,
    pub srs_due_at_ms: i64,
    pub srs_last_review_ms: Option<i64>,
    pub srs_scheduled_days: f64,
    pub srs_algo_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupAcademyAttempt {
    pub exercise_id: i64,
    pub mode: String,
    pub solved: bool,
    pub attempts_count: i64,
    pub hints_used: i64,
    pub elapsed_ms: i64,
    pub played_moves_json: String,
    pub used_equivalent_alt: bool,
    pub fsrs_rating: i64,
    pub stability_before: f64,
    pub stability_after: f64,
    pub difficulty_before: f64,
    pub difficulty_after: f64,
    pub retrievability_before: f64,
    pub scheduled_days: f64,
    pub attempted_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCoachProfile {
    pub daily_minutes: i64,
    pub training_days_json: String,
    pub primary_modality: String,
    pub chess_goal: String,
    pub next_tournament_name: String,
    pub next_tournament_date: String,
    pub study_preferences_json: String,
    pub weekly_exercise_goal: i64,
    pub weekly_review_games_goal: i64,
    pub weekly_srs_goal: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCoachPlan {
    pub id: i64,
    pub plan_version: String,
    pub generated_at_ms: i64,
    pub trigger_reason: String,
    pub daily_minutes: i64,
    pub training_days_count: i64,
    pub primary_modality: String,
    pub days_to_tournament: Option<i64>,
    pub allocation_json: String,
    pub daily_routine_json: String,
    pub weekly_routine_json: String,
    pub monthly_milestones_json: String,
    pub rationale_json: String,
    pub signals_snapshot_json: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCoachSessionLog {
    pub plan_id: Option<i64>,
    pub date_ymd: String,
    pub block_pillar: String,
    pub title: String,
    pub planned_minutes: i64,
    pub completed_minutes: i64,
    pub completed: bool,
    pub notes: String,
    pub logged_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBookProgressItem {
    pub book_id: String,
    pub read_units_json: String,
    pub completed_unit_ids_json: String,
    pub read_pct: f64,
    pub activities_completed_pct: f64,
    pub demonstrated_mastery_pct: f64,
    pub retention_pct: f64,
    pub accuracy_pct: f64,
    pub avg_solve_ms: i64,
    pub total_study_time_sec: i64,
    pub attempts_count: i64,
    pub hints_used_count: i64,
    pub mastered_concepts_json: String,
    pub deficient_concepts_json: String,
    pub mastery_status: String,
    pub last_mode: String,
    pub last_unit_id: String,
    pub last_position_id: String,
    pub last_ply: i64,
    pub last_physical_pdf_page: i64,
    pub last_printed_page: String,
    pub last_activity_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBookAnnotationItem {
    pub id: String,
    pub book_id: String,
    pub unit_id: String,
    pub position_id: String,
    pub ply: i64,
    pub annotation_layer: String,
    pub author_label: String,
    pub body: String,
    pub personal_variation_uci: String,
    pub personal_variation_san: String,
    pub physical_pdf_page: Option<i64>,
    pub printed_page: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBookAttemptItem {
    pub book_id: String,
    pub unit_id: String,
    pub exercise_id: String,
    pub study_mode: String,
    pub activity_type: String,
    pub submitted_move_uci: String,
    pub submitted_line_san: String,
    pub submitted_choice: String,
    pub submitted_reasoning: String,
    pub passed: bool,
    pub score_pct: f64,
    pub hints_used: i64,
    pub elapsed_ms: i64,
    pub is_unseen_transfer: bool,
    pub feedback_verdict: String,
    pub attempted_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBookReviewItem {
    pub id: String,
    pub book_id: String,
    pub unit_id: String,
    pub exercise_id: String,
    pub concept_tag: String,
    pub source_reason: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_difficulty: f64,
    pub srs_reps: i64,
    pub srs_lapses: i64,
    pub srs_due_at_ms: i64,
    pub srs_last_review_ms: Option<i64>,
    pub srs_scheduled_days: f64,
    pub srs_algo_version: String,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPayload {
    #[serde(default)]
    pub portable_preferences: Option<PortablePreferences>,
    #[serde(default)]
    pub workspace: Option<BackupWorkspace>,
    #[serde(default)]
    pub profiles: Vec<BackupProfile>,
    #[serde(default)]
    pub accounts: Vec<BackupAccount>,
    #[serde(default)]
    pub games: Vec<BackupGame>,
    #[serde(default)]
    pub game_sources: Vec<BackupGameSource>,
    #[serde(default)]
    pub tombstones: Vec<BackupTombstone>,
    #[serde(default)]
    pub analyses: Vec<BackupGameAnalysis>,
    #[serde(default)]
    pub move_analyses: Vec<BackupMoveAnalysis>,
    #[serde(default)]
    pub intelligence_index: Vec<BackupIntelligenceIndex>,
    #[serde(default)]
    pub diagnostic_tags: Vec<BackupDiagnosticTag>,
    #[serde(default)]
    pub repertoires: Vec<BackupRepertoire>,
    #[serde(default)]
    pub repertoire_nodes: Vec<BackupRepertoireNode>,
    #[serde(default)]
    pub repertoire_edges: Vec<BackupRepertoireEdge>,
    #[serde(default)]
    pub repertoire_references: Vec<BackupRepertoireReference>,
    #[serde(default)]
    pub srs_cards: Vec<BackupSrsCard>,
    #[serde(default)]
    pub srs_review_logs: Vec<BackupSrsReviewLog>,
    #[serde(default)]
    pub academy_exercises: Vec<BackupAcademyExercise>,
    #[serde(default)]
    pub academy_attempts: Vec<BackupAcademyAttempt>,
    #[serde(default)]
    pub coach_profile: Option<BackupCoachProfile>,
    #[serde(default)]
    pub coach_plans: Vec<BackupCoachPlan>,
    #[serde(default)]
    pub coach_sessions: Vec<BackupCoachSessionLog>,
    #[serde(default)]
    pub book_progress: Vec<BackupBookProgressItem>,
    #[serde(default)]
    pub book_annotations: Vec<BackupBookAnnotationItem>,
    #[serde(default)]
    pub book_attempts: Vec<BackupBookAttemptItem>,
    #[serde(default)]
    pub book_reviews: Vec<BackupBookReviewItem>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupExportReport {
    pub format_version: String,
    pub schema_version: i32,
    pub encrypted: bool,
    pub payload_sha256: String,
    pub file_bytes: usize,
    pub output_path: Option<String>,
    pub record_counts: BackupRecordCounts,
    pub excluded_fields: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreviewReport {
    pub manifest: BackupManifest,
    pub checksum_verified: bool,
    pub schema_compatible: bool,
    pub requires_passphrase: bool,
    pub requires_confirmation: bool,
    pub new_games: usize,
    pub duplicate_games: usize,
    pub new_repertoires: usize,
    pub overlapping_repertoires: usize,
    pub new_exercises: usize,
    pub overlapping_exercises: usize,
    pub existing_local_games: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupApplyReport {
    pub mode: BackupMode,
    pub profiles_added: usize,
    pub accounts_added: usize,
    pub games_added: usize,
    pub games_skipped_duplicate: usize,
    pub games_merged: usize,
    pub analyses_applied: usize,
    pub repertoires_applied: usize,
    pub srs_cards_applied: usize,
    pub srs_logs_added: usize,
    pub exercises_applied: usize,
    pub attempts_added: usize,
    pub coach_items_applied: usize,
    pub conflicts_resolved: usize,
    pub preferences_applied: bool,
    pub engine_path_preserved: bool,
    pub safety_snapshot_created: bool,
}
