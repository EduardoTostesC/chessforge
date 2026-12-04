use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningSubvariant {
    pub slug: String,
    pub name: String,
    pub eco: String,
    pub pgn: String,
    pub fen: String,
    pub is_mainline: bool,
    pub level: String, // "basic" | "intermediate" | "advanced" | "competitive"
    pub summary: String,
    pub evaluation_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningTranspositionNote {
    pub from_opening: String,
    pub pgn_order_a: String,
    pub pgn_order_b: String,
    pub shared_pos_key: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningTrapRefutation {
    pub title: String,
    pub trap_pgn: String,
    pub refutation_uci: String,
    pub refutation_san: String,
    pub explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningModelGame {
    pub title: String,
    pub players: String,
    pub year: String,
    pub eco: String,
    pub pgn: String,
    pub commentary: String,
    pub provenance: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningInteractiveExercise {
    pub exercise_id: String,
    pub title: String,
    pub level: String,
    pub prompt: String,
    pub fen: String,
    pub expected_move_uci: String,
    pub expected_move_san: String,
    pub equivalent_moves_uci: Vec<String>,
    pub is_mastery_exam: bool,
    pub hint: String,
    pub explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningLevelGuide {
    pub level: String,
    pub label: String,
    pub focus: String,
    pub key_goals: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningReferenceNote {
    pub title: String,
    pub author: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningCourseSummary {
    pub slug: String,
    pub name: String,
    pub group: String, // "open" | "semi_open" | "closed" | "indian" | "flank"
    pub group_label: String,
    pub eco_range: String,
    pub initial_pgn: String,
    pub resulting_fen: String,
    pub summary: String,
    pub subvariants_count: usize,
    pub subvariant_names: Vec<String>,
    pub exercises_count: usize,
    pub theory_reviewed_on: String,
    pub mastery_status: String,
    pub mastery_score: f64,
    pub user_real_games_count: usize,
    pub lichess_book_entries_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningCourseDetail {
    pub slug: String,
    pub name: String,
    pub group: String,
    pub group_label: String,
    pub eco_range: String,
    pub initial_pgn: String,
    pub resulting_fen: String,
    pub intro_and_purpose: String,
    pub strategic_objectives: Vec<String>,
    pub center_control: String,
    pub development: String,
    pub king_safety: String,
    pub pawn_structures: Vec<String>,
    pub piece_placement: String,
    pub white_plans: Vec<String>,
    pub black_plans: Vec<String>,
    pub main_variants: Vec<OpeningSubvariant>,
    pub secondary_variants: Vec<OpeningSubvariant>,
    pub transpositions: Vec<OpeningTranspositionNote>,
    pub tactical_motifs: Vec<String>,
    pub traps_and_refutations: Vec<OpeningTrapRefutation>,
    pub common_mistakes: Vec<String>,
    pub model_games: Vec<OpeningModelGame>,
    pub typical_endgames: Vec<String>,
    pub exercises: Vec<OpeningInteractiveExercise>,
    pub level_guides: Vec<OpeningLevelGuide>,
    pub theory_reviewed_on: String,
    pub theory_methodology: String,
    pub evaluation_uncertainty_note: String,
    pub references: Vec<OpeningReferenceNote>,
    pub progress: OpeningCourseProgressView,
    pub editorial_goals: OpeningEditorialGoalStatus,
    pub lichess_book_entries_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningCourseProgressView {
    pub opening_slug: String,
    pub studied_levels: Vec<String>,
    pub completed_lessons: i64,
    pub exercises_attempted: i64,
    pub exercises_passed: i64,
    pub exercises_no_hint_passed: i64,
    pub mastery_exam_passed: bool,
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
pub struct OpeningEditorialGoalStatus {
    pub opening_slug: String,
    pub target_lessons: usize,
    pub current_lessons: usize,
    pub target_model_games: usize,
    pub current_model_games: usize,
    pub target_exercises: usize,
    pub current_exercises: usize,
    pub published_editorial_items: usize,
    pub draft_editorial_items: usize,
    pub quality_notice: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireGapItem {
    pub pos_key: String,
    pub fen: String,
    pub opening_name: String,
    pub eco: String,
    pub opponent_move_uci: String,
    pub opponent_move_san: String,
    pub times_faced: usize,
    pub user_real_replies: Vec<String>,
    pub gap_kind: String, // "unstudied_opponent_move" | "deviation_from_repertoire" | "recurrent_opening_error"
    pub planned_move_san: Option<String>,
    pub severity_note: String,
    pub sample_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealPlayedOpeningSummary {
    pub eco: String,
    pub opening_name: String,
    pub color: String,
    pub modality: String,
    pub games: usize,
    pub score_pct: f64,
    pub covered_by_repertoire: bool,
    pub academy_slug: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireComparisonReport {
    pub repertoire_id: i64,
    pub repertoire_name: String,
    pub repertoire_color: String,
    pub modality_scope: String,
    pub total_real_games_in_scope: usize,
    pub covered_positions_count: usize,
    pub gaps_count: usize,
    pub deviations_count: usize,
    pub recurrent_errors_count: usize,
    pub real_openings_played: Vec<RealPlayedOpeningSummary>,
    pub gaps_and_alerts: Vec<RepertoireGapItem>,
    pub generated_srs_cards: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningPracticeRequest {
    pub opening_slug: Option<String>,
    pub repertoire_id: Option<i64>,
    /// "observed_frequency" | "repertoire_coverage" | "pedagogical_objective"
    pub policy: String,
    pub player_color: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningPracticePrompt {
    pub opening_slug: String,
    pub opening_name: String,
    pub policy: String,
    pub policy_reason: String,
    pub pos_key: String,
    pub fen: String,
    pub player_color: String,
    pub opponent_last_move_san: Option<String>,
    pub expected_move_uci: String,
    pub expected_move_san: String,
    pub equivalent_moves_uci: Vec<String>,
    pub line_label: String,
    pub hint: String,
    pub explanation: String,
    pub srs_state: String,
    pub srs_reps: i64,
    pub srs_stability: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitOpeningPracticeMoveRequest {
    pub opening_slug: String,
    pub repertoire_id: Option<i64>,
    pub pos_key: String,
    pub fen: String,
    pub expected_move_uci: String,
    pub expected_move_san: String,
    #[serde(default)]
    pub equivalent_moves_uci: Vec<String>,
    pub played_move_uci: String,
    pub line_label: String,
    pub policy: String,
    #[serde(default)]
    pub used_hint: bool,
    #[serde(default)]
    pub is_mastery_exam: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitOpeningPracticeMoveResult {
    pub passed: bool,
    pub used_equivalent_alt: bool,
    pub played_move_san: String,
    pub feedback: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_scheduled_days: f64,
    pub progress: OpeningCourseProgressView,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEditorialItemRequest {
    pub opening_slug: String,
    pub item_kind: String, // "lesson" | "model_game" | "exercise" | "variant_note"
    pub title: String,
    pub level: String,
    #[serde(default)]
    pub pgn: String,
    #[serde(default)]
    pub fen: String,
    #[serde(default)]
    pub content_md: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningEditorialItem {
    pub id: i64,
    pub opening_slug: String,
    pub item_kind: String,
    pub title: String,
    pub level: String,
    pub pgn: String,
    pub fen: String,
    pub content_md: String,
    pub status: String, // "draft" | "auto_validated" | "under_review" | "published" | "rejected"
    pub validation_notes: String,
    pub stockfish_checked: bool,
    pub stockfish_eval_note: String,
    pub reviewer_note: String,
    pub theory_reviewed_on: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningAcademyOverview {
    pub total_families: usize,
    pub total_subvariants: usize,
    pub lichess_book_entries: usize,
    pub lichess_book_license: String,
    pub lichess_book_commit: String,
    pub courses: Vec<OpeningCourseSummary>,
    pub due_line_reviews_count: usize,
    pub editorial_published_count: usize,
    pub editorial_draft_count: usize,
    pub curriculum_expansion_note: String,
}
