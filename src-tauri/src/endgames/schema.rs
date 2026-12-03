use serde::{Deserialize, Serialize};

use crate::syzygy::{SyzygyInventory, SyzygyProbeResult, SyzygyWdl};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameDemoStep {
    pub ply: usize,
    pub move_uci: String,
    pub move_san: String,
    pub fen_after: String,
    pub comment: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameInteractiveCheckpoint {
    pub id: String,
    pub title: String,
    pub fen: String,
    pub question: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameExerciseItem {
    pub exercise_key: String,
    pub module_slug: String,
    pub title: String,
    pub fen: String,
    pub side_to_move: String, // "white" | "black"
    /// "win" | "draw" | "mate" | "find_best"
    pub goal: String,
    pub goal_label: String,
    pub primary_move_uci: String,
    pub primary_move_san: String,
    pub equivalent_moves_uci: Vec<String>,
    pub material_signature: String,
    pub piece_count: u8,
    pub hint: String,
    pub explanation: String,
    pub source_kind: String, // "curated_academy" | "own_game"
    pub source_game_id: Option<i64>,
    pub source_ply: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameReferenceNote {
    pub title: String,
    pub author: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameModuleProgressView {
    pub module_slug: String,
    pub demo_completed: bool,
    pub interactive_completed: bool,
    pub exercises_attempted: i64,
    pub exercises_passed: i64,
    pub no_hint_passed: i64,
    pub defense_passed: i64,
    pub conversion_passed: i64,
    pub vs_engine_completed: i64,
    pub mastery_score: f64,
    pub mastery_status: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_reps: i64,
    pub srs_scheduled_days: f64,
    pub is_due_for_review: bool,
    pub user_notes: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameModuleSummary {
    pub slug: String,
    pub title: String,
    pub level: String, // "basic" | "intermediate" | "advanced" | "specialist"
    pub level_label: String,
    pub category: String,
    pub goal: String,
    pub start_fen: String,
    pub material_signature: String,
    pub piece_count: u8,
    pub summary: String,
    pub demo_steps_count: usize,
    pub exercises_count: usize,
    pub syzygy_eligible: bool,
    pub mastery_status: String,
    pub mastery_score: f64,
    pub is_due_for_review: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameModuleDetail {
    pub slug: String,
    pub title: String,
    pub level: String,
    pub level_label: String,
    pub category: String,
    pub goal: String,
    pub goal_label: String,
    pub start_fen: String,
    pub material_signature: String,
    pub piece_count: u8,
    pub syzygy_eligible: bool,
    pub theory_explanation: String,
    pub key_principles: Vec<String>,
    pub technique_checklist: Vec<String>,
    pub common_mistakes: Vec<String>,
    pub demo_steps: Vec<EndgameDemoStep>,
    pub interactive_checkpoints: Vec<EndgameInteractiveCheckpoint>,
    pub exercises: Vec<EndgameExerciseItem>,
    pub references: Vec<EndgameReferenceNote>,
    pub syzygy_probe: SyzygyProbeResult,
    pub progress: EndgameModuleProgressView,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameStudyModeDescriptor {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartEndgameSessionRequest {
    pub mode: String,
    pub module_slug: Option<String>,
    #[serde(default)]
    pub timed_limit_sec: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameSessionDetail {
    pub session_id: i64,
    pub mode: String,
    pub mode_label: String,
    pub module_slug: Option<String>,
    pub timed_limit_sec: u32,
    pub no_hints: bool,
    pub status: String,
    pub current_index: usize,
    pub total_items: usize,
    pub solved_count: usize,
    pub wrong_count: usize,
    pub elapsed_ms: i64,
    pub current_exercise: Option<EndgameExerciseItem>,
    pub current_syzygy_probe: Option<SyzygyProbeResult>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitEndgameMoveRequest {
    pub session_id: Option<i64>,
    pub module_slug: String,
    pub exercise_key: String,
    pub fen: String,
    pub goal: String, // "win" | "draw" | "mate" | "find_best"
    pub primary_move_uci: String,
    #[serde(default)]
    pub equivalent_moves_uci: Vec<String>,
    pub played_move_uci: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub used_hint: bool,
    #[serde(default)]
    pub elapsed_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameMoveEvaluation {
    pub passed: bool,
    pub accepted_as_alternative: bool,
    pub played_move_san: String,
    pub played_move_uci: String,
    pub fen_after: String,
    pub wdl_before: SyzygyWdl,
    pub wdl_after: SyzygyWdl,
    pub dtz_after: Option<i32>,
    pub mate_in_moves_after: Option<i32>,
    pub fifty_move_rule_triggered: bool,
    /// "exact_syzygy" | "exact_elementary_oracle" | "curated_verified" | "stockfish_heuristic" | "offline_curated_only"
    pub validation_source: String,
    pub confidence_note: String,
    pub feedback: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_scheduled_days: f64,
    pub progress: EndgameModuleProgressView,
    pub session: Option<EndgameSessionDetail>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayEndgameVsEngineRequest {
    pub module_slug: String,
    pub fen: String,
    pub player_move_uci: String,
    pub goal: String, // "win" | "draw" | "mate" | "find_best"
    #[serde(default)]
    pub fifty_move_clock: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayEndgameVsEngineResponse {
    pub player_move_san: String,
    pub fen_after_player: String,
    pub engine_reply_uci: Option<String>,
    pub engine_reply_san: Option<String>,
    pub fen_after_engine: String,
    pub game_over: bool,
    pub outcome: String, // "ongoing" | "player_won" | "draw" | "player_lost"
    pub goal_achieved: bool,
    pub engine_source: String, // "stockfish_syzygy" | "stockfish_local" | "builtin_endgame_opponent"
    pub confidence_note: String,
    pub syzygy_wdl: SyzygyWdl,
    pub syzygy_dtz: Option<i32>,
    pub feedback: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEndgameClassStat {
    pub endgame_class: String,
    pub label: String,
    pub games_count: usize,
    pub avg_win_pct_loss: f64,
    pub wasted_wins: usize,
    pub unpreserved_draws: usize,
    pub recommended_modules: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalEndgameExerciseView {
    pub id: i64,
    pub game_id: i64,
    pub ply: i64,
    pub fen: String,
    pub side: String,
    pub endgame_class: String,
    pub recommended_module_slug: String,
    pub recommended_module_title: String,
    pub goal: String,
    pub best_move_uci: String,
    pub best_move_san: String,
    pub played_move_san: String,
    pub loss_kind: String, // "wasted_win" | "unpreserved_draw" | "endgame_error"
    pub win_pct_before: f64,
    pub win_pct_after: f64,
    pub evidence_note: String,
    pub attempts: i64,
    pub solved: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameModuleRecommendation {
    pub module_slug: String,
    pub module_title: String,
    pub level_label: String,
    pub reason: String,
    pub evidence_count: usize,
    pub sample_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEndgameDiagnosticReport {
    pub total_analyzed_personal_games: usize,
    pub games_reaching_endgame: usize,
    pub wasted_theoretical_wins: usize,
    pub unpreserved_draws: usize,
    pub recurring_endgame_errors: usize,
    pub class_stats: Vec<PlayerEndgameClassStat>,
    pub recommendations: Vec<EndgameModuleRecommendation>,
    pub personal_exercises: Vec<PersonalEndgameExerciseView>,
    pub generated_new_exercises: usize,
    pub methodology_note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndgameAcademyOverview {
    pub total_modules: usize,
    pub basic_count: usize,
    pub intermediate_count: usize,
    pub advanced_count: usize,
    pub specialist_count: usize,
    pub due_reviews_count: usize,
    pub personal_exercises_count: usize,
    pub study_modes: Vec<EndgameStudyModeDescriptor>,
    pub modules: Vec<EndgameModuleSummary>,
    pub syzygy_inventory: SyzygyInventory,
    pub references: Vec<EndgameReferenceNote>,
    pub evaluation_methodology_summary: String,
}
