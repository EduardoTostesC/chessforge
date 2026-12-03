use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyLinkedOpening {
    pub opening_slug: String,
    pub opening_name: String,
    pub user_games_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyLinkedEndgame {
    pub endgame_slug: String,
    pub endgame_title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyComprehensionQuestion {
    pub question: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyModelGameMoment {
    pub moment_id: String,
    pub title: String,
    pub fen: String,
    pub side_to_move: String,
    pub context_explanation: String,
    /// Lance efetivamente jogado pelo mestre histórico
    pub master_move_uci: String,
    pub master_move_san: String,
    pub master_move_note: String,
    /// Lance preferido pela engine moderna (pode coincidir ou diferir do lance do mestre!)
    pub engine_preferred_uci: String,
    pub engine_preferred_san: String,
    pub engine_preferred_note: String,
    /// Alternativas equivalentes sólidas
    pub equivalent_moves_uci: Vec<String>,
    /// Decisões práticas aceitáveis para humanos
    pub practical_acceptable_uci: Vec<String>,
    /// Erros objetivos exemplares (para feedback direcionado)
    pub objective_error_uci: Vec<String>,
    /// Variações ilustrativas verificadas (SAN)
    pub illustrative_variation: String,
    /// Nota explícita sobre limites da engine na avaliação deste plano estratégico
    pub engine_limitation_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyModelGame {
    pub title: String,
    pub white: String,
    pub black: String,
    pub event: String,
    pub year: String,
    pub eco: String,
    pub result: String,
    pub provenance: String,
    pub critical_moment: StrategyModelGameMoment,
    pub comprehension: StrategyComprehensionQuestion,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyConceptProgressView {
    pub concept_slug: String,
    pub lesson_completed: bool,
    pub model_game_completed: bool,
    pub guess_attempts: i64,
    pub guess_good_decisions: i64,
    pub calc_attempts: i64,
    pub calc_defensible: i64,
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
pub struct StrategyConceptSummary {
    pub slug: String,
    pub title: String,
    pub group: String, // "evaluation_structures" | "pieces_dynamics" | "operations_transitions"
    pub group_label: String,
    pub diagram_fen: String,
    pub summary: String,
    pub model_game_label: String,
    pub related_opening_slugs: Vec<String>,
    pub related_endgame_slugs: Vec<String>,
    pub user_matching_opening_games: usize,
    pub editorial_status: String,
    pub mastery_status: String,
    pub mastery_score: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyConceptDetail {
    pub slug: String,
    pub title: String,
    pub group: String,
    pub group_label: String,
    pub diagram_fen: String,
    pub deep_explanation: String,
    pub evaluation_criteria: Vec<String>,
    pub white_plans: Vec<String>,
    pub black_plans: Vec<String>,
    pub common_mistakes: Vec<String>,
    pub related_openings: Vec<StrategyLinkedOpening>,
    pub related_endgames: Vec<StrategyLinkedEndgame>,
    pub model_game: StrategyModelGame,
    pub editorial_status: String,
    pub editorial_verified_on: String,
    pub engine_limitations_policy: String,
    pub progress: StrategyConceptProgressView,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculationExerciseItem {
    pub exercise_id: String,
    pub concept_slug: String,
    /// "candidate_moves" | "variation_visualization" | "blind_calculation" |
    /// "resulting_evaluation" | "alternative_comparison" | "opponent_threats" |
    /// "forcing_moves" | "intermediate_moves" | "unexpected_defenses"
    pub category: String,
    pub category_label: String,
    pub title: String,
    pub fen: String,
    pub side_to_move: String,
    pub is_blind_mode: bool,
    pub prompt: String,
    pub candidate_moves_hint: Vec<String>,
    pub primary_line_uci: Vec<String>,
    pub primary_line_san: Vec<String>,
    pub defensible_first_moves_uci: Vec<String>,
    pub practical_first_moves_uci: Vec<String>,
    pub expected_eval: String, // "white_winning" | "white_better" | "equal_dynamic" | "black_better" | "black_winning"
    pub strategic_explanation: String,
    pub engine_limitation_note: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitCalculationProposalRequest {
    pub exercise_id: String,
    /// Variante livre proposta pelo usuário (SAN ou UCI separados por espaço/números de lance)
    pub proposed_line: String,
    /// Avaliação posicional registrada pelo usuário
    pub user_eval: String,
    #[serde(default)]
    pub user_reasoning: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculationProposalResult {
    pub legal: bool,
    pub accepted_defensible: bool,
    /// "primary_plan" | "defensible_alternative" | "practical_acceptable" | "objective_error"
    pub verdict: String,
    pub verdict_label: String,
    pub proposed_line_san: Vec<String>,
    pub proposed_line_uci: Vec<String>,
    pub resulting_fen: String,
    pub user_eval_matches_direction: bool,
    pub expected_eval_label: String,
    pub validation_source: String,
    pub engine_note: String,
    pub engine_limitation_note: String,
    pub feedback: String,
    pub progress: StrategyConceptProgressView,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitGuessMoveRequest {
    pub concept_slug: String,
    pub played_move_uci: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuessMoveResult {
    pub played_move_uci: String,
    pub played_move_san: String,
    /// "master_played" | "engine_preferred" | "equivalent_alternative" | "practical_acceptable" | "objective_error"
    pub decision_category: String,
    pub decision_label: String,
    pub is_acceptable_decision: bool,
    pub master_move_san: String,
    pub master_move_note: String,
    pub engine_preferred_san: String,
    pub engine_preferred_note: String,
    pub illustrative_variation: String,
    pub validation_source: String,
    pub engine_limitation_note: String,
    pub feedback: String,
    pub progress: StrategyConceptProgressView,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculationCategorySummary {
    pub id: String,
    pub label: String,
    pub description: String,
    pub exercises_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyPlayerRecommendation {
    pub concept_slug: String,
    pub concept_title: String,
    pub group_label: String,
    pub reason: String,
    pub recurring_pattern: String,
    pub evidence_count: usize,
    pub sample_game_ids: Vec<i64>,
    pub related_openings: Vec<String>,
    pub related_endgames: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyPlayerIntegrationReport {
    pub total_personal_games_analyzed: usize,
    pub middlegame_errors_detected: usize,
    pub top_user_openings_linked: Vec<StrategyLinkedOpening>,
    pub recommendations: Vec<StrategyPlayerRecommendation>,
    pub recent_calculation_logs_count: usize,
    pub methodology_note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyAcademyOverview {
    pub total_concepts: usize,
    pub evaluation_structures_count: usize,
    pub pieces_dynamics_count: usize,
    pub operations_transitions_count: usize,
    pub total_model_games: usize,
    pub total_calculation_exercises: usize,
    pub due_reviews_count: usize,
    pub calculation_categories: Vec<CalculationCategorySummary>,
    pub concepts: Vec<StrategyConceptSummary>,
    pub editorial_policy_note: String,
    pub engine_limitations_policy: String,
}
