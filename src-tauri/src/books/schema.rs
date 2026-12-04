use serde::{Deserialize, Serialize};

pub const BOOK_PACK_FORMAT_VERSION: &str = "cf-book-pack-v1";

pub const ALL_BOOK_CATEGORIES: [&str; 11] = [
    "Fundamentos",
    "Aberturas",
    "Táticas",
    "Combinações",
    "Meio-jogo",
    "Estratégia",
    "Ataque",
    "Defesa",
    "Finais",
    "Partidas de mestres",
    "Preparação competitiva",
];

pub const ALL_BOOK_UNIT_TYPES: [&str; 20] = [
    "conceptual_intro",
    "theoretical_explanation",
    "position_showcase",
    "step_by_step_demo",
    "full_game_analysis",
    "variation_exploration",
    "pattern_recognition",
    "move_choice",
    "plan_choice",
    "threat_identification",
    "blind_calculation",
    "positional_evaluation",
    "engine_practice",
    "winning_endgame_conversion",
    "drawn_endgame_defense",
    "unsound_sacrifice_detection",
    "guess_master_move",
    "content_review",
    "mastery_assessment",
    "unseen_transfer_exercise",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BooksShelfFilter {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub only_installed: bool,
    #[serde(default)]
    pub only_favorites: bool,
    #[serde(default)]
    pub sort_by: String, // "recent" | "title" | "mastery" | "due_reviews" | "category"
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookArrowSpec {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookPieceCallout {
    pub square: String,
    pub piece_label: String,
    pub role_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookMoveComment {
    pub ply: i64,
    #[serde(default)]
    pub author_authorized: String,
    #[serde(default)]
    pub page_reference: String,
    #[serde(default)]
    pub chessforge_editorial: String,
    #[serde(default)]
    pub engine_analysis: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookVariationLine {
    pub id: String,
    pub label: String,
    pub anchor_ply: i64,
    pub moves_uci: Vec<String>,
    pub moves_san: Vec<String>,
    pub explanation_original: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookCrossLink {
    pub target_module: String, // "tactics" | "openings" | "middlegame" | "endgames" | "library" | "coach" | "tournaments" | "catalog"
    pub target_slug: String,
    pub relation_label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookEditionView {
    pub id: String,
    pub book_id: String,
    pub edition_label: String,
    pub publication_year: String,
    pub publisher_or_repo: String,
    pub translator_or_editor: String,
    pub notation_system: String,
    pub total_printed_pages: i64,
    pub is_primary_edition: bool,
    pub edition_notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookSourceView {
    pub id: String,
    pub book_id: String,
    pub source_kind: String,
    pub origin_label: String,
    pub source_url_or_ref: String,
    pub private_pdf_id: Option<String>,
    pub imported_at_ms: i64,
    pub jurisdiction_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPermissionView {
    pub scope_kind: String,
    pub scope_id: String,
    pub permission_level: String,
    pub license_label: String,
    pub allow_public_export: bool,
    pub allow_author_quote: bool,
    pub copyright_holder: String,
    pub verification_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentValidationView {
    pub target_kind: String,
    pub target_id: String,
    pub validator_layer: String,
    pub validation_status: String,
    pub confidence_level: String,
    pub missing_fen_fields: Vec<String>,
    pub checksum_sha256: String,
    pub validation_notes: String,
    pub validated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookProgressView {
    pub book_id: String,
    pub read_units: Vec<String>,
    pub completed_unit_ids: Vec<String>,
    pub read_pct: f64,
    pub activities_completed_pct: f64,
    pub demonstrated_mastery_pct: f64,
    pub retention_pct: f64,
    pub accuracy_pct: f64,
    pub avg_solve_ms: i64,
    pub total_study_time_sec: i64,
    pub exercises_completed: usize,
    pub exercises_total: usize,
    pub due_reviews_count: usize,
    pub attempts_count: i64,
    pub hints_used_count: i64,
    pub mastered_concepts: Vec<String>,
    pub deficient_concepts: Vec<String>,
    pub mastery_status: String,
    pub blocking_mastery_reasons: Vec<String>,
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
pub struct BookSummaryView {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub subtitle: String,
    pub author_name: String,
    pub edition_label: String,
    pub language: String,
    pub description: String,
    pub category: String,
    pub recommended_level: String,
    pub bibliographic_id: String,
    pub origin_label: String,
    pub permission: ContentPermissionView,
    pub validation: ContentValidationView,
    pub package_id: String,
    pub package_version: String,
    pub is_builtin: bool,
    pub is_installed: bool,
    pub is_favorite: bool,
    pub linked_private_pdf_id: Option<String>,
    pub sections_count: usize,
    pub units_count: usize,
    pub positions_count: usize,
    pub progress: BookProgressView,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookSectionView {
    pub id: String,
    pub book_id: String,
    pub parent_section_id: Option<String>,
    pub section_number: String,
    pub title: String,
    pub summary: String,
    pub printed_page_start: String,
    pub printed_page_end: String,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookPositionView {
    pub id: String,
    pub book_id: String,
    pub unit_id: String,
    pub position_code: String,
    pub title: String,
    pub original_fen: String,
    pub fen_has_explicit_castling: bool,
    pub fen_has_explicit_ep: bool,
    pub fen_has_explicit_clocks: bool,
    pub known_move_history_uci: String,
    pub missing_fen_fields: Vec<String>,
    pub side_to_move: String,
    pub board_orientation: String,
    pub mainline_uci: Vec<String>,
    pub mainline_san: Vec<String>,
    pub variations: Vec<BookVariationLine>,
    pub arrows: Vec<BookArrowSpec>,
    pub highlights: Vec<String>,
    pub piece_callouts: Vec<BookPieceCallout>,
    pub move_comments: Vec<BookMoveComment>,
    pub origin_label: String,
    pub physical_pdf_page: Option<i64>,
    pub printed_page: String,
    pub diagram_identifier: String,
    pub solution_uci: Vec<String>,
    pub alternatives_uci: Vec<String>,
    pub confidence_level: String,
    pub validation_status: String,
    pub permission_level: String,
    pub reuse_library_game_id: Option<String>,
    pub reuse_catalog_game_id: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookPageReferenceView {
    pub id: String,
    pub book_id: String,
    pub edition_id: Option<String>,
    pub private_pdf_id: Option<String>,
    pub physical_pdf_page: Option<i64>,
    pub printed_page_label: String,
    pub section_id: Option<String>,
    pub diagram_identifier: String,
    pub excerpt_reference_note: String,
    pub linked_position_id: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookGameReferenceView {
    pub id: String,
    pub book_id: String,
    pub unit_id: String,
    pub library_game_id: Option<String>,
    pub catalog_game_id: Option<i64>,
    pub reference_role: String,
    pub critical_ply: i64,
    pub note_original: String,
    pub resolved_title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookAnnotationView {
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseEvaluationCriteria {
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub target_square: String,
    #[serde(default)]
    pub expected_choice: String,
    #[serde(default)]
    pub expected_verdict: String, // ex.: "unsound" | "sound" | "white_better" | "equal" | "black_better"
    #[serde(default)]
    pub min_line_plies: usize,
    #[serde(default)]
    pub disallow_hints: bool,
    #[serde(default)]
    pub hide_eval_during_attempt: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookExerciseView {
    pub id: String,
    pub book_id: String,
    pub unit_id: String,
    pub position_id: String,
    pub exercise_code: String,
    pub activity_type: String,
    pub prompt_text: String,
    pub evaluation_criteria: ExerciseEvaluationCriteria,
    pub options: Vec<String>,
    pub expected_moves_uci: Vec<String>,
    pub accepted_alternatives_uci: Vec<String>,
    pub refutation_line_san: String,
    pub progressive_hints: Vec<String>,
    pub solution_explanation_original: String,
    pub is_unseen_transfer: bool,
    pub difficulty: i64,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookStudyUnitView {
    pub id: String,
    pub book_id: String,
    pub section_id: String,
    pub unit_code: String,
    pub title: String,
    pub unit_type: String,
    pub conceptual_explanation_original: String,
    pub author_commentary_authorized: String,
    pub author_quote_source_page: String,
    pub engine_analysis_summary: String,
    pub concepts: Vec<String>,
    pub cross_links: Vec<BookCrossLink>,
    pub sort_order: i64,
    pub estimated_minutes: i64,
    pub is_read: bool,
    pub is_completed: bool,
    pub positions: Vec<BookPositionView>,
    pub exercises: Vec<BookExerciseView>,
    pub game_references: Vec<BookGameReferenceView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookTrainingMethodView {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description_pt: String,
    pub recommended_modes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookReviewItemView {
    pub schedule_id: String,
    pub book_id: String,
    pub book_title: String,
    pub unit_id: String,
    pub unit_title: String,
    pub exercise: BookExerciseView,
    pub position: BookPositionView,
    pub concept_tag: String,
    pub source_reason: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_difficulty: f64,
    pub srs_reps: i64,
    pub srs_lapses: i64,
    pub srs_due_at_ms: i64,
    pub is_due_now: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookImportJobView {
    pub id: String,
    pub job_code: String,
    pub source_kind: String,
    pub source_label: String,
    pub target_book_id: String,
    pub status: String,
    pub items_processed: i64,
    pub items_validated: i64,
    pub items_rejected: i64,
    pub warnings: Vec<String>,
    pub blocker_reason: String,
    pub manifest_sha256: String,
    pub created_at_ms: i64,
    pub finished_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerBookRecommendationView {
    pub book_id: String,
    pub book_title: String,
    pub category: String,
    pub unit_id: String,
    pub unit_title: String,
    pub trigger_source: String, // "endgame_rook_errors" | "pawn_structure_losses" | "tactical_blunders" | "opening_deviations" | "curriculum_synergy"
    pub diagnostic_summary: String,
    pub target_academy: String,
    pub priority_score: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BooksShelfOverview {
    pub categories: Vec<String>,
    pub books: Vec<BookSummaryView>,
    pub training_methods: Vec<BookTrainingMethodView>,
    pub player_recommendations: Vec<PlayerBookRecommendationView>,
    pub due_reviews_total: usize,
    pub import_jobs: Vec<BookImportJobView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookDetailView {
    pub summary: BookSummaryView,
    pub editions: Vec<BookEditionView>,
    pub sources: Vec<BookSourceView>,
    pub sections: Vec<BookSectionView>,
    pub units: Vec<BookStudyUnitView>,
    pub page_references: Vec<BookPageReferenceView>,
    pub annotations: Vec<BookAnnotationView>,
    pub review_queue: Vec<BookReviewItemView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBookCheckpointRequest {
    pub book_id: String,
    pub study_mode: String,
    pub unit_id: String,
    pub position_id: String,
    pub ply: i64,
    pub physical_pdf_page: i64,
    pub printed_page: String,
    #[serde(default)]
    pub mark_unit_read: bool,
    #[serde(default)]
    pub added_study_seconds: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddBookAnnotationRequest {
    pub book_id: String,
    #[serde(default)]
    pub unit_id: String,
    #[serde(default)]
    pub position_id: String,
    #[serde(default)]
    pub ply: i64,
    pub annotation_layer: String, // "personal_note" | "personal_variation" | "page_reference"
    pub body: String,
    #[serde(default)]
    pub base_fen: String,
    #[serde(default)]
    pub personal_variation_input: String,
    pub physical_pdf_page: Option<i64>,
    #[serde(default)]
    pub printed_page: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkBookPdfAndPageRequest {
    pub book_id: String,
    pub private_pdf_id: Option<String>,
    pub physical_pdf_page: Option<i64>,
    #[serde(default)]
    pub printed_page_label: String,
    #[serde(default)]
    pub section_id: Option<String>,
    #[serde(default)]
    pub diagram_identifier: String,
    #[serde(default)]
    pub excerpt_reference_note: String,
    /// Se informado, cria ou vincula uma posição de diagrama validando sem inventar metadados ausentes.
    #[serde(default)]
    pub diagram_fen: String,
    #[serde(default)]
    pub diagram_unit_id: String,
    #[serde(default)]
    pub diagram_title: String,
    #[serde(default)]
    pub known_move_history_uci: String,
    #[serde(default)]
    pub castling_explicit_in_source: bool,
    #[serde(default)]
    pub en_passant_explicit_in_source: bool,
    #[serde(default)]
    pub move_counters_explicit_in_source: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitBookAttemptRequest {
    pub book_id: String,
    pub unit_id: String,
    pub exercise_id: String,
    pub study_mode: String,
    #[serde(default)]
    pub submitted_move: String,
    #[serde(default)]
    pub submitted_line: String,
    #[serde(default)]
    pub submitted_choice: String,
    #[serde(default)]
    pub submitted_verdict: String,
    #[serde(default)]
    pub submitted_target_square: String,
    #[serde(default)]
    pub submitted_reasoning: String,
    #[serde(default)]
    pub hints_used: i64,
    #[serde(default)]
    pub elapsed_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitBookAttemptResult {
    pub passed: bool,
    pub score_pct: f64,
    pub verdict_code: String,
    pub verdict_label: String,
    pub explanation_original: String,
    pub refutation_or_mainline_san: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_scheduled_days: f64,
    pub updated_progress: BookProgressView,
}

/// Pacote portável `cf-book-pack-v1` (processável no Windows/dev e instalável offline no Android sem reextração).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableBookPack {
    pub format_version: String,
    pub package_id: String,
    pub package_version: String,
    pub book_id: String,
    pub slug: String,
    pub title: String,
    pub subtitle: String,
    pub author_name: String,
    pub edition_label: String,
    pub publication_year: String,
    pub language: String,
    pub description: String,
    pub category: String,
    pub recommended_level: String,
    pub bibliographic_id: String,
    pub origin_label: String,
    pub permission_level: String,
    pub license_label: String,
    pub allow_public_export: bool,
    pub allow_author_quote: bool,
    pub copyright_holder: String,
    pub jurisdiction_note: String,
    #[serde(default)]
    pub contains_private_pdf: bool,
    #[serde(default)]
    pub contains_unauthorized_protected_text: bool,
    pub sections: Vec<PackSectionInput>,
    pub units: Vec<PackUnitInput>,
    #[serde(default)]
    pub content_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSectionInput {
    pub id: String,
    pub section_number: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub printed_page_start: String,
    #[serde(default)]
    pub printed_page_end: String,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPositionInput {
    pub id: String,
    pub position_code: String,
    pub title: String,
    pub original_fen: String,
    #[serde(default = "default_true")]
    pub fen_has_explicit_castling: bool,
    #[serde(default = "default_true")]
    pub fen_has_explicit_ep: bool,
    #[serde(default = "default_true")]
    pub fen_has_explicit_clocks: bool,
    #[serde(default)]
    pub known_move_history_uci: String,
    #[serde(default = "default_white")]
    pub board_orientation: String,
    #[serde(default)]
    pub mainline_san: Vec<String>,
    #[serde(default)]
    pub variations: Vec<BookVariationLine>,
    #[serde(default)]
    pub arrows: Vec<BookArrowSpec>,
    #[serde(default)]
    pub highlights: Vec<String>,
    #[serde(default)]
    pub piece_callouts: Vec<BookPieceCallout>,
    #[serde(default)]
    pub move_comments: Vec<BookMoveComment>,
    #[serde(default)]
    pub printed_page: String,
    #[serde(default)]
    pub diagram_identifier: String,
    #[serde(default)]
    pub solution_uci: Vec<String>,
    #[serde(default)]
    pub alternatives_uci: Vec<String>,
    #[serde(default)]
    pub reuse_library_game_id: Option<String>,
}

fn default_true() -> bool {
    true
}
fn default_white() -> String {
    "white".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackExerciseInput {
    pub id: String,
    pub position_id: String,
    pub exercise_code: String,
    pub activity_type: String,
    pub prompt_text: String,
    #[serde(default)]
    pub evaluation_criteria: ExerciseEvaluationCriteria,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub expected_moves_uci: Vec<String>,
    #[serde(default)]
    pub accepted_alternatives_uci: Vec<String>,
    #[serde(default)]
    pub refutation_line_san: String,
    #[serde(default)]
    pub progressive_hints: Vec<String>,
    pub solution_explanation_original: String,
    #[serde(default)]
    pub is_unseen_transfer: bool,
    #[serde(default = "default_diff")]
    pub difficulty: i64,
    pub sort_order: i64,
}

fn default_diff() -> i64 {
    1450
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackUnitInput {
    pub id: String,
    pub section_id: String,
    pub unit_code: String,
    pub title: String,
    pub unit_type: String,
    pub conceptual_explanation_original: String,
    #[serde(default)]
    pub author_commentary_authorized: String,
    #[serde(default)]
    pub author_quote_source_page: String,
    #[serde(default)]
    pub engine_analysis_summary: String,
    #[serde(default)]
    pub concepts: Vec<String>,
    #[serde(default)]
    pub cross_links: Vec<BookCrossLink>,
    pub sort_order: i64,
    #[serde(default = "default_est_min")]
    pub estimated_minutes: i64,
    pub positions: Vec<PackPositionInput>,
    #[serde(default)]
    pub exercises: Vec<PackExerciseInput>,
}

fn default_est_min() -> i64 {
    8
}
