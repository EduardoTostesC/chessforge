use serde::{Deserialize, Serialize};

use crate::academy::{AcademyExercise, EquivalentMove};

/// Os 12 modos oficiais de treinamento da ChessForge Tactical Academy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TacticalTrainingMode {
    ByTheme,
    AdaptiveRandom,
    TimedSession,
    SpeedChallenge,
    BlindCalculation,
    NoHintsStreak,
    MissedReview,
    OwnGames,
    DefenseTraining,
    RetentionEval,
    MasteryExam,
    RepetitionCycles,
}

impl TacticalTrainingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ByTheme => "by_theme",
            Self::AdaptiveRandom => "adaptive_random",
            Self::TimedSession => "timed_session",
            Self::SpeedChallenge => "speed_challenge",
            Self::BlindCalculation => "blind_calculation",
            Self::NoHintsStreak => "no_hints_streak",
            Self::MissedReview => "missed_review",
            Self::OwnGames => "own_games",
            Self::DefenseTraining => "defense_training",
            Self::RetentionEval => "retention_eval",
            Self::MasteryExam => "mastery_exam",
            Self::RepetitionCycles => "repetition_cycles",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "by_theme" => Self::ByTheme,
            "adaptive_random" => Self::AdaptiveRandom,
            "timed_session" => Self::TimedSession,
            "speed_challenge" => Self::SpeedChallenge,
            "blind_calculation" => Self::BlindCalculation,
            "no_hints_streak" => Self::NoHintsStreak,
            "missed_review" => Self::MissedReview,
            "own_games" => Self::OwnGames,
            "defense_training" => Self::DefenseTraining,
            "retention_eval" => Self::RetentionEval,
            "mastery_exam" => Self::MasteryExam,
            "repetition_cycles" => Self::RepetitionCycles,
            _ => Self::AdaptiveRandom,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::ByTheme => "Aprendizado por tema",
            Self::AdaptiveRandom => "Exercícios aleatórios adaptativos",
            Self::TimedSession => "Sessão cronometrada",
            Self::SpeedChallenge => "Desafio de velocidade",
            Self::BlindCalculation => "Cálculo profundo sem mover peças",
            Self::NoHintsStreak => "Sequência sem dicas",
            Self::MissedReview => "Revisão de exercícios errados",
            Self::OwnGames => "Erros das próprias partidas",
            Self::DefenseTraining => "Treinamento de defesa",
            Self::RetentionEval => "Avaliação de retenção (FSRS-5)",
            Self::MasteryExam => "Prova de domínio (posições inéditas)",
            Self::RepetitionCycles => "Ciclos de repetição intensiva",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalThemeTrack {
    pub slug: String,
    pub name: String,
    pub group: String,
    pub difficulty_tier: String,
    pub lichess_tags: Vec<String>,
    pub intro_summary: String,
    pub intro_lesson_md: String,
    pub checklist: Vec<String>,
    pub demo_fen: String,
    pub demo_move_uci: String,
    pub demo_move_san: String,
    pub demo_caption: String,
    pub total_exercises: usize,
    pub basic_count: usize,
    pub intermediate_count: usize,
    pub advanced_count: usize,
    pub competitive_count: usize,
    pub due_reviews: usize,
    pub solved_rate_pct: Option<f64>,
    pub unseen_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalOfflinePackSummary {
    pub pack_id: String,
    pub version: String,
    pub title: String,
    pub description: String,
    pub license: String,
    pub origin: String,
    pub target_level: String,
    pub themes: Vec<String>,
    pub exercise_count: usize,
    pub approx_bytes: i64,
    pub is_installed: bool,
    pub installed_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalProfileMetrics {
    pub tactical_rating: f64,
    pub rating_rd: f64,
    pub current_no_hint_streak: i64,
    pub best_no_hint_streak: i64,
    pub best_speed_score: i64,
    /// Reconhecimento de posições já conhecidas (ciclos de repetição / revisões)
    pub known_attempts: i64,
    pub known_solved: i64,
    pub known_accuracy_pct: Option<f64>,
    pub known_avg_sec: Option<f64>,
    /// Resolução real de posições inéditas (1ª tentativa absoluta)
    pub novel_attempts: i64,
    pub novel_solved: i64,
    pub novel_accuracy_pct: Option<f64>,
    pub novel_avg_sec: Option<f64>,
    pub separation_note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalPriorityTheme {
    pub theme_slug: String,
    pub theme_name: String,
    pub modality: String,
    pub error_count: usize,
    pub avg_win_pct_loss: f64,
    pub avg_cpl: f64,
    pub local_solve_rate_pct: Option<f64>,
    pub available_exercises: usize,
    pub priority_score: f64,
    pub sample_warning: Option<String>,
    pub rationale: String,
    pub sample_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalAcademyOverview {
    pub profile: TacticalProfileMetrics,
    pub total_exercises: usize,
    pub lichess_exercises: usize,
    pub own_game_exercises: usize,
    pub original_exercises: usize,
    pub indexed_theme_links: usize,
    pub due_reviews_count: usize,
    pub missed_exercises_count: usize,
    pub unseen_exercises_count: usize,
    pub tracks: Vec<TacticalThemeTrack>,
    pub offline_packs: Vec<TacticalOfflinePackSummary>,
    pub priority_themes: Vec<TacticalPriorityTheme>,
    pub active_sessions: Vec<TacticalSessionSummary>,
    pub repetition_sets: Vec<RepetitionSetSummary>,
    pub storage_note: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartTacticalSessionRequest {
    pub mode: TacticalTrainingMode,
    pub theme_slug: Option<String>,
    pub min_rating: Option<i32>,
    pub max_rating: Option<i32>,
    pub target_count: Option<usize>,
    pub time_limit_sec: Option<i64>,
    pub lives_limit: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalSessionSummary {
    pub id: i64,
    pub mode: String,
    pub mode_label: String,
    pub title: String,
    pub theme_slug: String,
    pub target_count: usize,
    pub time_limit_sec: i64,
    pub allow_hints: bool,
    pub only_unseen: bool,
    pub lives_limit: i64,
    pub lives_remaining: i64,
    pub current_index: usize,
    pub completed_count: usize,
    pub solved_count: usize,
    pub wrong_count: usize,
    pub hints_used: usize,
    pub elapsed_ms: i64,
    pub accuracy_pct: f64,
    pub status: String,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalSessionDetail {
    pub session: TacticalSessionSummary,
    pub current_exercise: Option<AcademyExercise>,
    pub remaining_count: usize,
    pub passed_mastery_exam: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitTacticalSessionMoveRequest {
    pub session_id: i64,
    pub exercise_id: i64,
    pub played_moves_uci: Vec<String>,
    #[serde(default)]
    pub hints_used: u32,
    #[serde(default)]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub verify_with_syzygy: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalValidationOutcome {
    pub solved: bool,
    pub used_equivalent_alt: bool,
    pub validation_source: String, // "primary_solution" | "equivalent_multipv" | "legal_mate_in_1" | "syzygy_tablebase" | "engine_multipv" | "rejected"
    pub matched_move_san: String,
    pub feedback: String,
    pub expected_line_san: Vec<String>,
    pub equivalent_alternatives: Vec<EquivalentMove>,
    pub was_known_position: bool,
    pub new_tactical_rating: f64,
    pub rating_delta: f64,
    pub fsrs_scheduled_days: f64,
    pub session_detail: TacticalSessionDetail,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRepetitionSetRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source_kinds: Vec<String>, // e.g. ["original_curriculum", "lichess_cc0", "own_game"]
    #[serde(default)]
    pub themes: Vec<String>,
    pub min_rating: Option<i32>,
    pub max_rating: Option<i32>,
    /// Tamanhos sugeridos: 50, 100, 200, 300, 500 ou personalizado
    pub requested_size: usize,
    pub daily_budget_exercises: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepetitionCycleSummary {
    pub id: i64,
    pub set_id: i64,
    pub cycle_number: i64,
    pub target_days: i64,
    pub target_duration_sec: i64,
    pub status: String,
    pub current_index: usize,
    pub total_exercises: usize,
    pub solved_count: usize,
    pub wrong_count: usize,
    pub attempts_total: usize,
    pub hints_used: usize,
    pub total_elapsed_ms: i64,
    pub accuracy_pct: f64,
    pub avg_sec_per_puzzle: f64,
    pub retention_delta_pct: Option<f64>,
    pub adaptation_note: String,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepetitionSetSummary {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub source_kinds: Vec<String>,
    pub themes: Vec<String>,
    pub min_rating: i32,
    pub max_rating: i32,
    pub requested_size: usize,
    pub actual_size: usize,
    pub daily_budget_exercises: usize,
    pub availability_note: String,
    pub cycles: Vec<RepetitionCycleSummary>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepetitionCycleDetail {
    pub set: RepetitionSetSummary,
    pub cycle: RepetitionCycleSummary,
    pub current_exercise: Option<AcademyExercise>,
    pub is_known_position: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitRepetitionCycleAttemptRequest {
    pub cycle_id: i64,
    pub exercise_id: i64,
    pub played_moves_uci: Vec<String>,
    #[serde(default)]
    pub hints_used: u32,
    #[serde(default)]
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitRepetitionCycleAttemptResult {
    pub solved: bool,
    pub used_equivalent_alt: bool,
    pub validation_source: String,
    pub feedback: String,
    pub expected_line_san: Vec<String>,
    pub is_known_position: bool,
    pub detail: RepetitionCycleDetail,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyAlternativeWithEngineResult {
    pub exercise_id: i64,
    pub candidate_move_uci: String,
    pub candidate_move_san: String,
    pub is_equivalent: bool,
    pub verification_source: String,
    pub win_pct_gap: Option<f64>,
    pub explanation: String,
}
