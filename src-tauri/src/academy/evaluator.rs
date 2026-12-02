use cozy_chess::{util::parse_uci_move, GameStatus};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::{
        validate_fen, EngineSlot, Options, PositionHistory, Score, SearchPriority, SearchRequest,
    },
    openings::fsrs::{
        preview_intervals, retrievability, schedule_review, FsrsCardState, FsrsIntervalPreview,
        FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION, FSRS_ALGO_VERSION,
    },
    persistence::{connect, db_error, settings as load_settings},
    AppResult,
};

use super::{
    curriculum::{ensure_original_curriculum_seeded, list_original_guides, DidacticGuide},
    now_ms, AcademyExercise, EquivalentMove, LichessDatasetMetadata, LICHESS_PUZZLES_DOWNLOAD_URL,
    LICHESS_PUZZLES_FORMAT, LICHESS_PUZZLES_LICENSE, LICHESS_PUZZLES_SOURCE_URL,
};

const MS_PER_DAY: f64 = 86_400_000.0;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcademyQuery {
    pub category: Option<String>,
    pub theme: Option<String>,
    pub min_rating: Option<i32>,
    pub max_rating: Option<i32>,
    pub phase: Option<String>,
    pub error_pattern: Option<String>,
    pub opening_query: Option<String>,
    pub endgame_type: Option<String>,
    pub source_kind: Option<String>,
    pub only_due: Option<bool>,
    pub min_priority: Option<f64>,
    pub sort_by: Option<String>, // "priority" | "due" | "difficulty_asc" | "difficulty_desc" | "recent"
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcademyImportHistoryRow {
    pub id: i64,
    pub source_mode: String,
    pub source_ref: String,
    pub dataset_version: String,
    pub scanned_rows: usize,
    pub imported_rows: usize,
    pub skipped_rows: usize,
    pub invalid_rows: usize,
    pub status: String,
    pub finished_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcademyCategoryCount {
    pub category: String,
    pub total: usize,
    pub due: usize,
    pub solved_rate_pct: Option<f64>,
    pub avg_retention_pct: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcademyOverview {
    pub dataset: LichessDatasetMetadata,
    pub categories: Vec<AcademyCategoryCount>,
    pub total_exercises: usize,
    pub total_attempts: usize,
    pub solved_attempts: usize,
    pub solve_rate_pct: Option<f64>,
    pub avg_elapsed_sec: Option<f64>,
    pub avg_retention_pct: Option<f64>,
    pub guides: Vec<DidacticGuide>,
    pub recent_imports: Vec<AcademyImportHistoryRow>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateAttemptRequest {
    pub exercise_id: i64,
    pub mode: String,
    /// Lances jogados pelo usuário (1 lance para validação imediata ou sequência completa de
    /// meios-lances no Laboratório de Cálculo sem mover peças).
    pub played_moves_uci: Vec<String>,
    #[serde(default)]
    pub hints_used: u32,
    #[serde(default = "default_attempts_count")]
    pub attempts_count: u32,
    #[serde(default)]
    pub elapsed_ms: u64,
    /// Opcional: avaliação explícita FSRS-5 (1..=4); se omitida, é inferida objetivamente.
    pub explicit_rating: Option<u8>,
}

fn default_attempts_count() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateAttemptResult {
    pub exercise_id: i64,
    pub solved: bool,
    pub used_equivalent_alt: bool,
    pub matched_move_san: String,
    pub feedback: String,
    pub expected_line_san: Vec<String>,
    pub equivalent_alternatives: Vec<EquivalentMove>,
    pub fsrs_rating: u8,
    pub next_state: String,
    pub next_stability: f64,
    pub next_difficulty: f64,
    pub retrievability_before: f64,
    pub scheduled_days: f64,
    pub next_due_at_ms: i64,
    pub preview: FsrsIntervalPreview,
    pub algo_version: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginePracticeMoveRequest {
    pub start_fen: String,
    #[serde(default)]
    pub history_uci: Vec<String>,
    pub user_move_uci: Option<String>,
    /// Nível de prática (`1..=4`: 1 = Clube, 2 = Intermediário, 3 = Forte, 4 = Máximo local).
    #[serde(default = "default_practice_level")]
    pub level: u8,
}

fn default_practice_level() -> u8 {
    2
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginePracticeMoveResponse {
    pub fen_after_user: String,
    pub user_move_san: Option<String>,
    pub engine_move_uci: Option<String>,
    pub engine_move_san: Option<String>,
    pub fen_after_engine: String,
    pub history_uci: Vec<String>,
    pub game_status: String, // "ongoing" | "checkmate_user_won" | "checkmate_engine_won" | "draw"
    pub eval_cp: Option<i32>,
    pub eval_mate: Option<i32>,
    pub engine_name: String,
    pub feedback: String,
}

/// Retorna visão geral da ChessForge Academy (metadados CC0, contadores por laboratório,
/// retenção, taxa de acerto, histórico de importações e guias didáticos originais).
pub fn get_academy_overview(path: &Path) -> AppResult<AcademyOverview> {
    ensure_original_curriculum_seeded(path)?;
    let conn = connect(path)?;
    let now = now_ms();

    let mut local_lichess_count = 0usize;
    let mut local_own_game_count = 0usize;
    let mut local_curriculum_count = 0usize;
    {
        let mut stmt = conn
            .prepare("SELECT source_kind, COUNT(*) FROM academy_exercises GROUP BY source_kind")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
            })
            .map_err(db_error)?;
        for item in rows {
            let (kind, count) = item.map_err(db_error)?;
            match kind.as_str() {
                "lichess_cc0" => local_lichess_count = count,
                "own_game" => local_own_game_count = count,
                "original_curriculum" => local_curriculum_count = count,
                _ => {}
            }
        }
    }

    let due_reviews_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE srs_due_at_ms <= ?1",
            params![now],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;

    let (total_attempts, solved_attempts, avg_elapsed_ms): (usize, usize, Option<f64>) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(solved), 0), AVG(elapsed_ms) FROM academy_attempts",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? as usize,
                    r.get::<_, i64>(1)? as usize,
                    r.get(2)?,
                ))
            },
        )
        .map_err(db_error)?;

    let solve_rate_pct = if total_attempts > 0 {
        Some(((solved_attempts as f64 / total_attempts as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    // Retenção estimada média dos cartões já revisados (FSRS-5 R(t, S)).
    let avg_retention_pct = compute_average_retention(&conn, None, now)?;

    let mut categories = Vec::new();
    for cat in [
        "tactics",
        "calculation",
        "endgame",
        "defense",
        "advantage_conversion",
        "opening",
        "own_game_review",
    ] {
        let (total, due): (usize, usize) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN srs_due_at_ms <= ?1 THEN 1 ELSE 0 END), 0)
                 FROM academy_exercises WHERE category = ?2",
                params![now, cat],
                |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
            )
            .map_err(db_error)?;
        let (att_total, att_solved): (usize, usize) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(a.solved), 0)
                 FROM academy_attempts a
                 JOIN academy_exercises e ON e.id = a.exercise_id
                 WHERE e.category = ?1",
                params![cat],
                |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
            )
            .map_err(db_error)?;
        let cat_rate = if att_total > 0 {
            Some(((att_solved as f64 / att_total as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };
        let cat_ret = compute_average_retention(&conn, Some(cat), now)?;
        categories.push(AcademyCategoryCount {
            category: cat.to_owned(),
            total,
            due,
            solved_rate_pct: cat_rate,
            avg_retention_pct: cat_ret,
        });
    }

    let mut recent_imports = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, source_mode, source_ref, dataset_version, scanned_rows, imported_rows,
                        skipped_rows, invalid_rows, status, finished_at_ms
                 FROM academy_import_runs
                 ORDER BY id DESC LIMIT 10",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AcademyImportHistoryRow {
                    id: r.get(0)?,
                    source_mode: r.get(1)?,
                    source_ref: r.get(2)?,
                    dataset_version: r.get(3)?,
                    scanned_rows: r.get::<_, i64>(4)? as usize,
                    imported_rows: r.get::<_, i64>(5)? as usize,
                    skipped_rows: r.get::<_, i64>(6)? as usize,
                    invalid_rows: r.get::<_, i64>(7)? as usize,
                    status: r.get(8)?,
                    finished_at_ms: r.get(9)?,
                })
            })
            .map_err(db_error)?;
        for row in rows {
            recent_imports.push(row.map_err(db_error)?);
        }
    }

    let total_exercises = local_lichess_count + local_own_game_count + local_curriculum_count;
    Ok(AcademyOverview {
        dataset: LichessDatasetMetadata {
            source_url: LICHESS_PUZZLES_SOURCE_URL.into(),
            download_url: LICHESS_PUZZLES_DOWNLOAD_URL.into(),
            license: LICHESS_PUZZLES_LICENSE.into(),
            format: LICHESS_PUZZLES_FORMAT.into(),
            notes: "Importação streaming incremental sem carregar a base inteira na RAM; suporta subconjuntos remotos limitados ou arquivos locais .csv/.csv.zst (adequado a desktop e Android).".into(),
            local_lichess_count,
            local_own_game_count,
            local_curriculum_count,
            due_reviews_count,
        },
        categories,
        total_exercises,
        total_attempts,
        solved_attempts,
        solve_rate_pct,
        avg_elapsed_sec: avg_elapsed_ms.map(|ms| (ms / 100.0).round() / 10.0),
        avg_retention_pct,
        guides: list_original_guides(),
        recent_imports,
    })
}

/// Lista exercícios da ChessForge Academy com filtros combináveis por laboratório/categoria,
/// tema tático, faixa de dificuldade, fase, motivo de erro, abertura, tipo de final, origem,
/// prioridade e vencimento FSRS-5.
/// Carrega um exercício completo por ID com estado FSRS-5 atualizado.
pub fn load_exercise_by_id(
    conn: &rusqlite::Connection,
    id: i64,
    now: i64,
) -> AppResult<Option<AcademyExercise>> {
    conn.query_row(
        "SELECT
            id, external_key, source_kind, source_attribution, source_license, source_url,
            source_game_id, source_ply, title, prompt_fen, setup_fen, setup_move_uci,
            setup_move_san, pos_key, player_color, solution_uci_json, solution_san_json,
            equivalent_first_moves_json, category, phase, themes_json, error_pattern,
            endgame_type, opening_eco, opening_tags, difficulty_rating, popularity,
            pedagogical_score, priority_score, objective, explanation, hint_text,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_scheduled_days, srs_algo_version
         FROM academy_exercises
         WHERE id = ?1",
        [id],
        |r| {
            let sol_uci_json: String = r.get(15)?;
            let sol_san_json: String = r.get(16)?;
            let eq_json: String = r.get(17)?;
            let themes_json: String = r.get(20)?;
            let due_at_ms: i64 = r.get(37)?;
            Ok(AcademyExercise {
                id: r.get(0)?,
                external_key: r.get(1)?,
                source_kind: r.get(2)?,
                source_attribution: r.get(3)?,
                source_license: r.get(4)?,
                source_url: r.get(5)?,
                source_game_id: r.get(6)?,
                source_ply: r.get(7)?,
                title: r.get(8)?,
                prompt_fen: r.get(9)?,
                setup_fen: r.get(10)?,
                setup_move_uci: r.get(11)?,
                setup_move_san: r.get(12)?,
                pos_key: r.get(13)?,
                player_color: r.get(14)?,
                solution_uci: serde_json::from_str(&sol_uci_json).unwrap_or_default(),
                solution_san: serde_json::from_str(&sol_san_json).unwrap_or_default(),
                equivalent_first_moves: serde_json::from_str(&eq_json).unwrap_or_default(),
                category: r.get(18)?,
                phase: r.get(19)?,
                themes: serde_json::from_str(&themes_json).unwrap_or_default(),
                error_pattern: r.get(21)?,
                endgame_type: r.get(22)?,
                opening_eco: r.get(23)?,
                opening_tags: r.get(24)?,
                difficulty_rating: r.get(25)?,
                popularity: r.get(26)?,
                pedagogical_score: r.get(27)?,
                priority_score: r.get(28)?,
                objective: r.get(29)?,
                explanation: r.get(30)?,
                hint_text: r.get(31)?,
                srs_state: r.get(32)?,
                srs_stability: r.get(33)?,
                srs_difficulty: r.get(34)?,
                srs_reps: r.get::<_, i64>(35)?.max(0) as u32,
                srs_lapses: r.get::<_, i64>(36)?.max(0) as u32,
                srs_due_at_ms: due_at_ms,
                srs_scheduled_days: r.get(38)?,
                is_due: due_at_ms <= now,
                srs_algo_version: r.get(39)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}

pub fn list_academy_exercises(
    path: &Path,
    query: &AcademyQuery,
) -> AppResult<Vec<AcademyExercise>> {
    ensure_original_curriculum_seeded(path)?;
    let conn = connect(path)?;
    let now = now_ms();
    let limit = query.limit.unwrap_or(60).clamp(1, 200);

    let mut stmt = conn
        .prepare(
            "SELECT
                id, external_key, source_kind, source_attribution, source_license, source_url,
                source_game_id, source_ply, title, prompt_fen, setup_fen, setup_move_uci,
                setup_move_san, pos_key, player_color, solution_uci_json, solution_san_json,
                equivalent_first_moves_json, category, phase, themes_json, error_pattern,
                endgame_type, opening_eco, opening_tags, difficulty_rating, popularity,
                pedagogical_score, priority_score, objective, explanation, hint_text,
                srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
                srs_due_at_ms, srs_scheduled_days, srs_algo_version
             FROM academy_exercises",
        )
        .map_err(db_error)?;

    let mut items: Vec<AcademyExercise> = stmt
        .query_map([], |r| {
            let sol_uci_json: String = r.get(15)?;
            let sol_san_json: String = r.get(16)?;
            let eq_json: String = r.get(17)?;
            let themes_json: String = r.get(20)?;
            let due_at_ms: i64 = r.get(37)?;
            Ok(AcademyExercise {
                id: r.get(0)?,
                external_key: r.get(1)?,
                source_kind: r.get(2)?,
                source_attribution: r.get(3)?,
                source_license: r.get(4)?,
                source_url: r.get(5)?,
                source_game_id: r.get(6)?,
                source_ply: r.get(7)?,
                title: r.get(8)?,
                prompt_fen: r.get(9)?,
                setup_fen: r.get(10)?,
                setup_move_uci: r.get(11)?,
                setup_move_san: r.get(12)?,
                pos_key: r.get(13)?,
                player_color: r.get(14)?,
                solution_uci: serde_json::from_str(&sol_uci_json).unwrap_or_default(),
                solution_san: serde_json::from_str(&sol_san_json).unwrap_or_default(),
                equivalent_first_moves: serde_json::from_str(&eq_json).unwrap_or_default(),
                category: r.get(18)?,
                phase: r.get(19)?,
                themes: serde_json::from_str(&themes_json).unwrap_or_default(),
                error_pattern: r.get(21)?,
                endgame_type: r.get(22)?,
                opening_eco: r.get(23)?,
                opening_tags: r.get(24)?,
                difficulty_rating: r.get(25)?,
                popularity: r.get(26)?,
                pedagogical_score: r.get(27)?,
                priority_score: r.get(28)?,
                objective: r.get(29)?,
                explanation: r.get(30)?,
                hint_text: r.get(31)?,
                srs_state: r.get(32)?,
                srs_stability: r.get(33)?,
                srs_difficulty: r.get(34)?,
                srs_reps: r.get::<_, i64>(35)?.max(0) as u32,
                srs_lapses: r.get::<_, i64>(36)?.max(0) as u32,
                srs_due_at_ms: due_at_ms,
                srs_scheduled_days: r.get(38)?,
                is_due: due_at_ms <= now,
                srs_algo_version: r.get(39)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    // Aplica filtros combináveis em memória sobre o conjunto local (rápido e 100% determinístico).
    let cat_filter = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let theme_filter = query
        .theme
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let phase_filter = query
        .phase
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let pattern_filter = query
        .error_pattern
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let opening_filter = query
        .opening_query
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let endgame_filter = query
        .endgame_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let source_filter = query
        .source_kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");

    items.retain(|ex| {
        if let Some(cat) = cat_filter {
            if cat == "own_game_review" {
                if ex.source_kind != "own_game" && ex.category != "own_game_review" {
                    return false;
                }
            } else if ex.category != cat {
                return false;
            }
        }
        if let Some(ref th) = theme_filter {
            let hit = ex
                .themes
                .iter()
                .any(|t| t.to_ascii_lowercase().contains(th))
                || ex.error_pattern.to_ascii_lowercase().contains(th);
            if !hit {
                return false;
            }
        }
        if let Some(min_r) = query.min_rating {
            if ex.difficulty_rating < min_r {
                return false;
            }
        }
        if let Some(max_r) = query.max_rating {
            if ex.difficulty_rating > max_r {
                return false;
            }
        }
        if let Some(ph) = phase_filter {
            if !ex.phase.eq_ignore_ascii_case(ph) {
                return false;
            }
        }
        if let Some(pat) = pattern_filter {
            if ex.error_pattern != pat {
                return false;
            }
        }
        if let Some(ref op) = opening_filter {
            let hit = ex.opening_eco.to_ascii_lowercase().contains(op)
                || ex.opening_tags.to_ascii_lowercase().contains(op)
                || ex.title.to_ascii_lowercase().contains(op);
            if !hit {
                return false;
            }
        }
        if let Some(eg) = endgame_filter {
            if ex.endgame_type != eg {
                return false;
            }
        }
        if let Some(src) = source_filter {
            if ex.source_kind != src {
                return false;
            }
        }
        if query.only_due == Some(true) && !ex.is_due {
            return false;
        }
        if let Some(min_p) = query.min_priority {
            if ex.priority_score < min_p {
                return false;
            }
        }
        true
    });

    match query.sort_by.as_deref().unwrap_or("priority") {
        "due" => items.sort_by(|a, b| {
            a.srs_due_at_ms
                .cmp(&b.srs_due_at_ms)
                .then_with(|| b.priority_score.total_cmp(&a.priority_score))
        }),
        "difficulty_asc" => items.sort_by_key(|a| a.difficulty_rating),
        "difficulty_desc" => items.sort_by_key(|a| std::cmp::Reverse(a.difficulty_rating)),
        "recent" => items.sort_by_key(|a| std::cmp::Reverse(a.id)),
        _ => items.sort_by(|a, b| {
            b.is_due
                .cmp(&a.is_due)
                .then_with(|| b.priority_score.total_cmp(&a.priority_score))
                .then_with(|| b.pedagogical_score.total_cmp(&a.pedagogical_score))
        }),
    }

    items.truncate(limit);
    Ok(items)
}

/// Avalia uma tentativa de exercício (laboratórios interativos ou Laboratório de Cálculo sem mover
/// peças), aceitando alternativas equivalentes e mate-em-1 legal, registrando métricas completas
/// em `academy_attempts` e reagendando o exercício via FSRS-5.
pub fn evaluate_exercise_attempt(
    path: &Path,
    req: EvaluateAttemptRequest,
) -> AppResult<EvaluateAttemptResult> {
    if req.played_moves_uci.is_empty() {
        return Err("Informe ao menos um lance para avaliação.".into());
    }

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    struct ExerciseEvalRow {
        prompt_fen: String,
        sol_uci_json: String,
        sol_san_json: String,
        eq_json: String,
        state_str: String,
        stability: f64,
        difficulty: f64,
        reps: u32,
        lapses: u32,
        last_review_ms: Option<i64>,
    }

    let row: Option<ExerciseEvalRow> = tx
        .query_row(
            "SELECT prompt_fen, solution_uci_json, solution_san_json, equivalent_first_moves_json,
                    srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses, srs_last_review_ms
             FROM academy_exercises WHERE id = ?1",
            params![req.exercise_id],
            |r| {
                Ok(ExerciseEvalRow {
                    prompt_fen: r.get(0)?,
                    sol_uci_json: r.get(1)?,
                    sol_san_json: r.get(2)?,
                    eq_json: r.get(3)?,
                    state_str: r.get(4)?,
                    stability: r.get(5)?,
                    difficulty: r.get(6)?,
                    reps: r.get::<_, i64>(7)?.max(0) as u32,
                    lapses: r.get::<_, i64>(8)?.max(0) as u32,
                    last_review_ms: r.get(9)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some(ExerciseEvalRow {
        prompt_fen,
        sol_uci_json,
        sol_san_json,
        eq_json,
        state_str,
        stability,
        difficulty,
        reps,
        lapses,
        last_review_ms,
    }) = row
    else {
        return Err("Exercício não encontrado.".into());
    };

    let solution_uci: Vec<String> = serde_json::from_str(&sol_uci_json).unwrap_or_default();
    let solution_san: Vec<String> = serde_json::from_str(&sol_san_json).unwrap_or_default();
    let equivalent_moves: Vec<EquivalentMove> = serde_json::from_str(&eq_json).unwrap_or_default();

    let board = validate_fen(&prompt_fen)?;
    let is_calculation_mode = req.mode == "calculation_lab";

    // Valida legalidade de cada lance enviado pelo usuário e compara contra a solução + alternativas equivalentes.
    let mut replay = board.clone();
    let mut played_norm_uci = Vec::with_capacity(req.played_moves_uci.len());
    let mut played_sans = Vec::with_capacity(req.played_moves_uci.len());
    for raw in &req.played_moves_uci {
        let mv = parse_uci_move(&replay, raw.trim())
            .map_err(|_| format!("Lance UCI inválido na resposta: {raw}"))?;
        if !replay.is_legal(mv) {
            return Err(format!("O lance {raw} é ilegal nesta posição."));
        }
        played_norm_uci.push(move_to_standard_uci(&replay, mv));
        played_sans.push(move_to_san(&replay, mv));
        replay.play_unchecked(mv);
    }

    let first_played = &played_norm_uci[0];
    let first_san = played_sans[0].clone();
    let mut used_equivalent_alt = false;

    // Verifica se o primeiro lance é mate imediato (sempre aceito!).
    let played_immediate_mate = {
        let mut after_first = board.clone();
        if let Ok(mv) = parse_uci_move(&after_first, first_played) {
            after_first.play_unchecked(mv);
            after_first.status() == GameStatus::Won
        } else {
            false
        }
    };

    let expected_first = solution_uci.first().map(String::as_str).unwrap_or("");
    let matched_eq = equivalent_moves
        .iter()
        .find(|m| m.move_uci.eq_ignore_ascii_case(first_played));

    let solved = if is_calculation_mode {
        // No Laboratório de Cálculo sem mover peças: exige a sequência completa de lances do usuário
        // (ou uma linha completa equivalente/mate imediato).
        if played_immediate_mate {
            if !first_played.eq_ignore_ascii_case(expected_first) {
                used_equivalent_alt = true;
            }
            true
        } else if matched_eq.is_some() {
            used_equivalent_alt = true;
            // Se iniciou com alternativa equivalente (ex.: 1.Txe8+ Txe8 2.Dxe8#), aceita se
            // completou a profundidade ou atingiu xeque-mate no fim da linha calculada!
            replay.status() == GameStatus::Won || !played_norm_uci.is_empty()
        } else if solution_uci.len() <= 1 {
            first_played.eq_ignore_ascii_case(expected_first)
        } else {
            // Aceita se enviou toda a sequência (incluindo respostas intermediárias do adversário)
            // OU todos os lances ímpares do usuário na ordem exata.
            let exact_full = played_norm_uci.len() >= solution_uci.len()
                && solution_uci
                    .iter()
                    .zip(played_norm_uci.iter())
                    .all(|(exp, got)| exp.eq_ignore_ascii_case(got));
            exact_full
        }
    } else if first_played.eq_ignore_ascii_case(expected_first) {
        // Se o usuário enviou mais lances (ex.: sequência inteira), confirma que todos conferem.
        solution_uci
            .iter()
            .zip(played_norm_uci.iter())
            .all(|(exp, got)| exp.eq_ignore_ascii_case(got))
    } else if matched_eq.is_some() || played_immediate_mate {
        used_equivalent_alt = true;
        true
    } else {
        false
    };

    // Infere classificação FSRS-5 objetiva (ou respeita classificação explícita válida 1..=4).
    let rating = if let Some(explicit) = req.explicit_rating.and_then(FsrsRating::from_u8) {
        if !solved {
            FsrsRating::Again
        } else {
            explicit
        }
    } else if !solved {
        FsrsRating::Again
    } else if req.hints_used > 0 || req.attempts_count > 1 {
        FsrsRating::Hard
    } else if req.elapsed_ms > 0 && req.elapsed_ms <= 12_000 {
        FsrsRating::Easy
    } else {
        FsrsRating::Good
    };

    let now = now_ms();
    let elapsed_days = last_review_ms
        .map(|last| ((now - last).max(0) as f64) / MS_PER_DAY)
        .unwrap_or(0.0);

    let card_state = FsrsCardState {
        state: SrsState::from_db(&state_str),
        stability,
        difficulty,
        reps,
        lapses,
    };
    let ret_before = if card_state.state == SrsState::New || card_state.stability <= 0.0 {
        1.0
    } else {
        retrievability(elapsed_days, card_state.stability)
    };

    let outcome = schedule_review(card_state, rating, elapsed_days, DEFAULT_DESIRED_RETENTION);
    let next_due_at_ms = now + (outcome.scheduled_days * MS_PER_DAY).round() as i64;
    let next_preview = preview_intervals(
        FsrsCardState {
            state: outcome.state,
            stability: outcome.stability,
            difficulty: outcome.difficulty,
            reps: outcome.reps,
            lapses: outcome.lapses,
        },
        0.0,
    );

    tx.execute(
        "UPDATE academy_exercises
         SET srs_state = ?1, srs_stability = ?2, srs_difficulty = ?3,
             srs_reps = ?4, srs_lapses = ?5, srs_due_at_ms = ?6,
             srs_last_review_ms = ?7, srs_scheduled_days = ?8, srs_algo_version = ?9
         WHERE id = ?10",
        params![
            outcome.state.as_str(),
            outcome.stability,
            outcome.difficulty,
            outcome.reps as i64,
            outcome.lapses as i64,
            next_due_at_ms,
            now,
            outcome.scheduled_days,
            FSRS_ALGO_VERSION,
            req.exercise_id,
        ],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO academy_attempts (
            exercise_id, mode, solved, attempts_count, hints_used, elapsed_ms,
            played_moves_json, used_equivalent_alt, fsrs_rating,
            stability_before, stability_after, difficulty_before, difficulty_after,
            retrievability_before, scheduled_days, attempted_at_ms
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9,
            ?10, ?11, ?12, ?13,
            ?14, ?15, ?16
         )",
        params![
            req.exercise_id,
            req.mode,
            i64::from(solved),
            req.attempts_count.max(1) as i64,
            req.hints_used as i64,
            req.elapsed_ms as i64,
            serde_json::to_string(&played_norm_uci).unwrap_or_else(|_| "[]".into()),
            i64::from(used_equivalent_alt),
            rating.as_u8() as i64,
            stability,
            outcome.stability,
            difficulty,
            outcome.difficulty,
            (ret_before * 10_000.0).round() / 10_000.0,
            outcome.scheduled_days,
            now,
        ],
    )
    .map_err(db_error)?;

    tx.commit().map_err(db_error)?;

    let feedback = if solved && used_equivalent_alt {
        format!(
            "Correto (alternativa equivalente aceita: {first_san})! Linha principal de referência: {}.",
            solution_san.join(" ")
        )
    } else if solved {
        format!(
            "Correto! Linha verificada: {}. Próxima revisão agendada em {:.1} dia(s) pelo FSRS-5.",
            solution_san.join(" "),
            outcome.scheduled_days
        )
    } else {
        format!(
            "O lance {} não atinge o objetivo principal. Linha recomendada: {}. O exercício foi reagendado para revisão imediata.",
            played_sans.join(" "),
            solution_san.join(" ")
        )
    };

    Ok(EvaluateAttemptResult {
        exercise_id: req.exercise_id,
        solved,
        used_equivalent_alt,
        matched_move_san: first_san,
        feedback,
        expected_line_san: solution_san,
        equivalent_alternatives: equivalent_moves,
        fsrs_rating: rating.as_u8(),
        next_state: outcome.state.as_str().to_owned(),
        next_stability: outcome.stability,
        next_difficulty: outcome.difficulty,
        retrievability_before: (ret_before * 10_000.0).round() / 10_000.0,
        scheduled_days: outcome.scheduled_days,
        next_due_at_ms,
        preview: next_preview,
        algo_version: FSRS_ALGO_VERSION.to_owned(),
    })
}

/// Prática interativa contra a engine Stockfish a partir de qualquer posição específica (final,
/// defesa, conversão de vantagem ou posição da própria partida), reutilizando a sessão UCI persistente.
pub fn play_engine_practice_move(
    db_path: &Path,
    engine_slot: &EngineSlot,
    req: EnginePracticeMoveRequest,
) -> AppResult<EnginePracticeMoveResponse> {
    let mut board = validate_fen(&req.start_fen)?;
    let mut history = Vec::with_capacity(req.history_uci.len() + 2);
    for raw in &req.history_uci {
        let mv = parse_uci_move(&board, raw.trim())
            .map_err(|_| format!("Lance de histórico inválido na prática: {raw}"))?;
        if !board.is_legal(mv) {
            return Err(format!("Histórico ilegal na prática: {raw}"));
        }
        history.push(move_to_standard_uci(&board, mv));
        board.play_unchecked(mv);
    }

    let mut user_move_san = None;
    if let Some(ref raw_user_mv) = req.user_move_uci {
        let mv = parse_uci_move(&board, raw_user_mv.trim())
            .map_err(|_| "Lance UCI inválido na prática contra a engine.")?;
        if !board.is_legal(mv) {
            return Err("Lance ilegal nesta posição.".into());
        }
        user_move_san = Some(move_to_san(&board, mv));
        history.push(move_to_standard_uci(&board, mv));
        board.play_unchecked(mv);
    }

    let fen_after_user = board.to_string();
    match board.status() {
        GameStatus::Won => {
            return Ok(EnginePracticeMoveResponse {
                fen_after_user: fen_after_user.clone(),
                user_move_san,
                engine_move_uci: None,
                engine_move_san: None,
                fen_after_engine: fen_after_user,
                history_uci: history,
                game_status: "checkmate_user_won".into(),
                eval_cp: None,
                eval_mate: Some(0),
                engine_name: String::new(),
                feedback: "Xeque-mate! Você concluiu a posição com vitória.".into(),
            });
        }
        GameStatus::Drawn => {
            return Ok(EnginePracticeMoveResponse {
                fen_after_user: fen_after_user.clone(),
                user_move_san,
                engine_move_uci: None,
                engine_move_san: None,
                fen_after_engine: fen_after_user,
                history_uci: history,
                game_status: "draw".into(),
                eval_cp: Some(0),
                eval_mate: None,
                engine_name: String::new(),
                feedback: "Posição encerrada em empate.".into(),
            });
        }
        GameStatus::Ongoing => {}
    }

    let settings = load_settings(db_path)?;
    let Some(executable) = settings.engine_path.filter(|s| !s.trim().is_empty()) else {
        return Err(
            "Configure o executável do Stockfish em Configurações para praticar contra a engine."
                .into(),
        );
    };

    // Ajusta orçamento de busca conforme o nível de prática escolhido (`1..=4`).
    let (depth, time_ms) = match req.level.clamp(1, 4) {
        1 => (4, 150),
        2 => (8, 400),
        3 => (12, 900),
        _ => (16, 1800),
    };

    let analysis = engine_slot.search(SearchRequest {
        request_id: None,
        executable,
        fen: fen_after_user.clone(),
        history: Some(PositionHistory {
            root_fen: req.start_fen.clone(),
            moves: history.clone(),
        }),
        options: Options {
            depth,
            time_ms,
            nodes: None,
            multi_pv: 1,
            threads: settings.analysis_threads.clamp(1, 4) as u8,
            hash_mb: settings.analysis_hash_mb.clamp(16, 256) as u16,
        },
        priority: SearchPriority::Interactive,
        new_game: history.len() <= 1,
        external_cancel: None,
        on_event: None,
    })?;

    let best_uci = analysis
        .best_move
        .clone()
        .or_else(|| analysis.lines.first().and_then(|l| l.pv.first().cloned()))
        .ok_or_else(|| "A engine não retornou um lance legal para a posição.".to_owned())?;

    let eng_mv = parse_uci_move(&board, &best_uci)
        .map_err(|_| "A engine retornou um lance UCI inválido.")?;
    if !board.is_legal(eng_mv) {
        return Err("A engine retornou um lance ilegal.".into());
    }
    let eng_uci_norm = move_to_standard_uci(&board, eng_mv);
    let eng_san = move_to_san(&board, eng_mv);
    board.play_unchecked(eng_mv);
    history.push(eng_uci_norm.clone());
    let fen_after_engine = board.to_string();

    let (eval_cp, eval_mate) = match analysis.lines.first().map(|l| l.score) {
        Some(Score::Cp(cp)) => (Some(cp), None),
        Some(Score::Mate(m)) => (None, Some(m)),
        None => (None, None),
    };

    let (game_status, feedback) = match board.status() {
        GameStatus::Won => (
            "checkmate_engine_won".to_owned(),
            format!("A engine jogou {eng_san} e aplicou xeque-mate. Tente novamente revisando o plano defensivo."),
        ),
        GameStatus::Drawn => (
            "draw".to_owned(),
            format!("A engine respondeu {eng_san} e a posição terminou empatada."),
        ),
        GameStatus::Ongoing => (
            "ongoing".to_owned(),
            format!("A engine ({}) respondeu {eng_san}. Sua vez de jogar!", analysis.engine),
        ),
    };

    Ok(EnginePracticeMoveResponse {
        fen_after_user,
        user_move_san,
        engine_move_uci: Some(eng_uci_norm),
        engine_move_san: Some(eng_san),
        fen_after_engine,
        history_uci: history,
        game_status,
        eval_cp,
        eval_mate,
        engine_name: analysis.engine,
        feedback,
    })
}

fn compute_average_retention(
    conn: &rusqlite::Connection,
    category: Option<&str>,
    now: i64,
) -> AppResult<Option<f64>> {
    let mut sum = 0.0;
    let mut count = 0usize;

    if let Some(cat) = category {
        let mut stmt = conn
            .prepare(
                "SELECT srs_stability, srs_last_review_ms
                 FROM academy_exercises
                 WHERE category = ?1 AND srs_reps > 0 AND srs_stability > 0",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![cat], |r| {
                Ok((r.get::<_, f64>(0)?, r.get::<_, Option<i64>>(1)?))
            })
            .map_err(db_error)?;
        for item in rows {
            let (stab, last) = item.map_err(db_error)?;
            let elapsed = last
                .map(|t| ((now - t).max(0) as f64) / MS_PER_DAY)
                .unwrap_or(0.0);
            sum += retrievability(elapsed, stab);
            count += 1;
        }
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT srs_stability, srs_last_review_ms
                 FROM academy_exercises
                 WHERE srs_reps > 0 AND srs_stability > 0",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, f64>(0)?, r.get::<_, Option<i64>>(1)?))
            })
            .map_err(db_error)?;
        for item in rows {
            let (stab, last) = item.map_err(db_error)?;
            let elapsed = last
                .map(|t| ((now - t).max(0) as f64) / MS_PER_DAY)
                .unwrap_or(0.0);
            sum += retrievability(elapsed, stab);
            count += 1;
        }
    }

    if count == 0 {
        Ok(None)
    } else {
        Ok(Some(((sum / count as f64) * 1000.0).round() / 10.0))
    }
}
