use serde::{Deserialize, Serialize};

pub const EDU_PACKAGE_SCHEMA_VERSION: &str = "cf-edu-pack-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EduLevel {
    Basic,
    Intermediate,
    Advanced,
    Competitive,
    Specialist,
}

impl EduLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Intermediate => "intermediate",
            Self::Advanced => "advanced",
            Self::Competitive => "competitive",
            Self::Specialist => "specialist",
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Basic => "Básico",
            Self::Intermediate => "Intermediário",
            Self::Advanced => "Avançado",
            Self::Competitive => "Competitivo",
            Self::Specialist => "Especialista",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EduDomain {
    Tactics,
    Openings,
    Middlegame,
    Endgames,
    Tournaments,
}

impl EduDomain {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tactics => "tactics",
            Self::Openings => "openings",
            Self::Middlegame => "middlegame",
            Self::Endgames => "endgames",
            Self::Tournaments => "tournaments",
        }
    }
}

/// Todos os 12 tipos pedagógicos de atividade suportados pela Academia ChessForge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EduActivityKind {
    TheoryLesson,
    InteractiveDemo,
    MoveChoice,
    ThreatIdentification,
    VariantCalculation,
    PositionEvaluation,
    StrategicPlan,
    RepertoireDrill,
    AnnotatedGame,
    EnginePractice,
    MasteryExam,
    ErrorReview,
}

impl EduActivityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TheoryLesson => "theory_lesson",
            Self::InteractiveDemo => "interactive_demo",
            Self::MoveChoice => "move_choice",
            Self::ThreatIdentification => "threat_identification",
            Self::VariantCalculation => "variant_calculation",
            Self::PositionEvaluation => "position_evaluation",
            Self::StrategicPlan => "strategic_plan",
            Self::RepertoireDrill => "repertoire_drill",
            Self::AnnotatedGame => "annotated_game",
            Self::EnginePractice => "engine_practice",
            Self::MasteryExam => "mastery_exam",
            Self::ErrorReview => "error_review",
        }
    }

    pub fn is_move_based(self) -> bool {
        matches!(
            self,
            Self::MoveChoice
                | Self::VariantCalculation
                | Self::RepertoireDrill
                | Self::ErrorReview
                | Self::MasteryExam
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduReference {
    pub title: String,
    pub author: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduDiagram {
    pub title: String,
    pub fen: String,
    pub caption: String,
    #[serde(default)]
    pub arrows: Vec<String>,
    #[serde(default)]
    pub highlights: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduExampleGame {
    pub title: String,
    pub pgn: String,
    pub commentary: String,
    #[serde(default)]
    pub source_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduVariantNode {
    pub label: String,
    pub fen: String,
    pub move_uci: String,
    pub move_san: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduChoiceOption {
    pub id: String,
    pub label: String,
    pub rationale: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduActivity {
    pub activity_id: String,
    pub kind: EduActivityKind,
    pub title: String,
    pub prompt: String,
    #[serde(default)]
    pub fen: Option<String>,
    /// Sequência UCI esperada (para atividades baseadas em lances / cálculo / repertório / revisão de erros / prova)
    #[serde(default)]
    pub expected_moves_uci: Vec<String>,
    /// Lances iniciais alternativos igualmente aceitos (ex.: múltiplos mates-em-1 ou alternativas equivalentes)
    #[serde(default)]
    pub equivalent_first_moves_uci: Vec<String>,
    /// Opções de múltipla escolha (para avaliação posicional, plano estratégico, ameaças, prova conceitual)
    #[serde(default)]
    pub options: Vec<EduChoiceOption>,
    #[serde(default)]
    pub correct_option_id: Option<String>,
    /// Marca posição inédita usada para validar transferência de conhecimento / prova de domínio
    #[serde(default)]
    pub is_unseen: bool,
    /// Permite dica? Em `mastery_exam`, o avaliador bloqueia dicas para medir independência real.
    #[serde(default = "default_true")]
    pub allow_hint: bool,
    #[serde(default)]
    pub hint: String,
    pub explanation: String,
    #[serde(default)]
    pub engine_elo_target: Option<u32>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduLesson {
    pub lesson_id: String,
    pub title: String,
    pub objectives: Vec<String>,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    pub explanation_md: String,
    #[serde(default)]
    pub diagrams: Vec<EduDiagram>,
    #[serde(default)]
    pub examples: Vec<EduExampleGame>,
    #[serde(default)]
    pub variant_tree: Vec<EduVariantNode>,
    pub activities: Vec<EduActivity>,
    pub references: Vec<EduReference>,
    #[serde(default = "default_est_min")]
    pub estimated_minutes: i64,
    #[serde(default = "default_verified")]
    pub review_status: String,
}

fn default_est_min() -> i64 {
    15
}
fn default_verified() -> String {
    "verified".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduChapter {
    pub chapter_id: String,
    pub title: String,
    #[serde(default)]
    pub summary: String,
    pub lessons: Vec<EduLesson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduModule {
    pub module_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub chapters: Vec<EduChapter>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduCourse {
    pub course_id: String,
    pub domain: EduDomain,
    pub level: EduLevel,
    pub title: String,
    pub summary: String,
    pub objectives: Vec<String>,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    #[serde(default)]
    pub references: Vec<EduReference>,
    pub modules: Vec<EduModule>,
}

/// Manifesto versionado `cf-edu-pack-v1` com procedência, integridade e revisão editorial.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduPackageManifest {
    pub schema_version: String,
    pub package_id: String,
    pub version: String,
    pub title: String,
    pub description: String,
    pub domain: EduDomain,
    pub author: String,
    pub license: String,
    pub origin: String,
    pub language: String,
    pub level: String,
    pub objectives: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub review_status: String,
    #[serde(default)]
    pub is_optional: bool,
    #[serde(default)]
    pub content_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduPackage {
    pub manifest: EduPackageManifest,
    pub courses: Vec<EduCourse>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduValidationReport {
    pub valid: bool,
    pub package_id: String,
    pub version: String,
    pub courses_count: usize,
    pub lessons_count: usize,
    pub activities_count: usize,
    pub verified_positions: usize,
    pub content_sha256: String,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduPackageSummary {
    pub package_id: String,
    pub schema_version: String,
    pub version: String,
    pub title: String,
    pub description: String,
    pub domain: String,
    pub author: String,
    pub license: String,
    pub origin: String,
    pub language: String,
    pub level: String,
    pub objectives: Vec<String>,
    pub dependencies: Vec<String>,
    pub review_status: String,
    pub content_sha256: String,
    pub size_bytes: i64,
    pub is_optional: bool,
    pub is_installed: bool,
    pub courses_count: usize,
    pub lessons_count: usize,
    pub mastered_lessons_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduMasteryBreakdown {
    pub lesson_id: String,
    pub read_completed: bool,
    pub exercises_attempted: i64,
    pub exercises_passed: i64,
    pub exercises_no_hint_passed: i64,
    pub unseen_attempted: i64,
    pub unseen_passed: i64,
    pub exercise_accuracy_pct: f64,
    pub hint_independence_pct: f64,
    pub unseen_accuracy_pct: f64,
    pub retention_score_pct: f64,
    pub mastery_score: f64,
    pub mastery_status: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_reps: i64,
    pub srs_due_at_ms: i64,
    pub srs_scheduled_days: f64,
    pub is_due_for_review: bool,
    pub blocking_criteria: Vec<String>,
    pub user_notes: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduLessonOverview {
    pub lesson_id: String,
    pub chapter_id: String,
    pub chapter_title: String,
    pub module_id: String,
    pub module_title: String,
    pub course_id: String,
    pub domain: String,
    pub level: String,
    pub title: String,
    pub estimated_minutes: i64,
    pub activities_count: usize,
    pub unseen_activities_count: usize,
    pub mastery_score: f64,
    pub mastery_status: String,
    pub is_due_for_review: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduCourseOverview {
    pub course_id: String,
    pub package_id: String,
    pub domain: String,
    pub level: String,
    pub level_label: String,
    pub title: String,
    pub summary: String,
    pub objectives: Vec<String>,
    pub prerequisites: Vec<String>,
    pub prerequisites_met: bool,
    pub references: Vec<EduReference>,
    pub lessons: Vec<EduLessonOverview>,
    pub total_lessons: usize,
    pub mastered_lessons: usize,
    pub avg_mastery_score: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduAttemptRecord {
    pub id: i64,
    pub lesson_id: String,
    pub activity_id: String,
    pub activity_kind: String,
    pub is_unseen: bool,
    pub passed: bool,
    pub used_hint: bool,
    pub submitted_answer: String,
    pub elapsed_ms: i64,
    pub score_pct: f64,
    pub attempted_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduLessonDetail {
    pub lesson: EduLesson,
    pub course_id: String,
    pub domain: String,
    pub level: String,
    pub progress: EduMasteryBreakdown,
    pub recent_attempts: Vec<EduAttemptRecord>,
    pub prerequisite_notes: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitActivityAttemptRequest {
    pub lesson_id: String,
    pub activity_id: String,
    /// Para atividades baseadas em lance: lances UCI (ex.: `["e2e4"]` ou `["d7e8","c8e8","e1e8"]`)
    #[serde(default)]
    pub played_moves_uci: Vec<String>,
    /// Para atividades de múltipla escolha / plano / ameaça / avaliação
    #[serde(default)]
    pub selected_option_id: Option<String>,
    #[serde(default)]
    pub used_hint: bool,
    #[serde(default)]
    pub elapsed_ms: i64,
    /// Marca uma tentativa de revisão espaçada (FSRS-5) sobre a lição
    #[serde(default)]
    pub is_spaced_review: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitActivityAttemptResult {
    pub passed: bool,
    pub score_pct: f64,
    pub feedback: String,
    pub explanation: String,
    pub progress: EduMasteryBreakdown,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduDiagnosticQuestion {
    pub question_id: String,
    pub domain: String,
    pub target_level: String,
    pub title: String,
    pub prompt: String,
    pub fen: String,
    pub options: Vec<EduChoiceOption>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduDiagnosticAnswer {
    pub question_id: String,
    pub selected_option_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EduDiagnosticDomainScore {
    pub domain: String,
    pub correct: usize,
    pub total: usize,
    pub recommended_level: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EduDiagnosticResult {
    pub id: i64,
    pub overall_recommended_level: String,
    pub overall_recommended_label: String,
    pub total_score_pct: f64,
    pub domain_scores: Vec<EduDiagnosticDomainScore>,
    pub summary: String,
    pub voluntary_access_note: String,
    pub taken_at_ms: i64,
}
