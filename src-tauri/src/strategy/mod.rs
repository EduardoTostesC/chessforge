pub mod calculation_lab;
pub mod catalog_28;
pub mod integration;
pub mod schema;

use std::path::Path;

use cozy_chess::util::{parse_san_move, parse_uci_move};
use rusqlite::{params, OptionalExtension};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    endgames::catalog_40::find_endgame_module,
    engine::{EngineSlot, Options, Score, SearchPriority, SearchRequest},
    openings::{
        catalog_37::find_opening_family,
        fsrs::{schedule_review, FsrsCardState, FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION},
    },
    persistence::{connect, db_error, settings as load_settings},
    AppResult,
};

use calculation_lab::assess_calculation_proposal;
use catalog_28::{
    all_strategy_concepts, build_verified_calculation_exercises, build_verified_model_game,
    calculation_categories_summary, find_strategy_concept, group_label_pt,
    replay_pgn_prefix_to_board, STRATEGY_EDITORIAL_VERIFIED_ON, STRATEGY_ENGINE_LIMITATIONS_POLICY,
};
use integration::user_opening_counts;
use schema::{
    CalculationExerciseItem, CalculationProposalResult, GuessMoveResult, StrategyAcademyOverview,
    StrategyConceptDetail, StrategyConceptProgressView, StrategyConceptSummary,
    StrategyLinkedEndgame, StrategyLinkedOpening, StrategyPlayerIntegrationReport,
    SubmitCalculationProposalRequest, SubmitGuessMoveRequest,
};

const DAY_MS: f64 = 86_400_000.0;

fn default_progress(slug: &str) -> StrategyConceptProgressView {
    StrategyConceptProgressView {
        concept_slug: slug.to_owned(),
        lesson_completed: false,
        model_game_completed: false,
        guess_attempts: 0,
        guess_good_decisions: 0,
        calc_attempts: 0,
        calc_defensible: 0,
        mastery_score: 0.0,
        mastery_status: "not_started".to_owned(),
        srs_state: "new".to_owned(),
        srs_stability: 0.0,
        srs_reps: 0,
        srs_scheduled_days: 0.0,
        is_due_for_review: false,
        user_notes: String::new(),
    }
}

fn load_progress(
    conn: &rusqlite::Connection,
    slug: &str,
    now: i64,
) -> AppResult<StrategyConceptProgressView> {
    let row = conn
        .query_row(
            "SELECT lesson_completed, model_game_completed, guess_attempts, guess_good_decisions,
                    calc_attempts, calc_defensible, mastery_score, mastery_status,
                    srs_state, srs_stability, srs_reps, srs_due_at_ms, srs_scheduled_days, user_notes
             FROM strategy_concept_progress
             WHERE concept_slug = ?1",
            params![slug],
            |r| {
                let srs_reps: i64 = r.get(10)?;
                let srs_due: i64 = r.get(11)?;
                Ok(StrategyConceptProgressView {
                    concept_slug: slug.to_owned(),
                    lesson_completed: r.get::<_, i64>(0)? != 0,
                    model_game_completed: r.get::<_, i64>(1)? != 0,
                    guess_attempts: r.get(2)?,
                    guess_good_decisions: r.get(3)?,
                    calc_attempts: r.get(4)?,
                    calc_defensible: r.get(5)?,
                    mastery_score: r.get(6)?,
                    mastery_status: r.get(7)?,
                    srs_state: r.get(8)?,
                    srs_stability: r.get(9)?,
                    srs_reps,
                    srs_scheduled_days: r.get(12)?,
                    is_due_for_review: srs_reps > 0 && srs_due <= now,
                    user_notes: r.get(13)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or_else(|| default_progress(slug)))
}

fn recompute_mastery(
    lesson_completed: bool,
    model_game_completed: bool,
    guess_good: i64,
    calc_defensible: i64,
    srs_reps: i64,
    srs_stability: f64,
) -> (f64, &'static str) {
    // Leitura + partida modelo isoladamente têm teto de 20% — domínio real exige
    // decisões em Adivinhe o Lance, Laboratório de Cálculo e retenção FSRS-5!
    let study_part = (if lesson_completed { 10.0 } else { 0.0 })
        + (if model_game_completed { 10.0 } else { 0.0 });
    let guess_part = ((guess_good.min(2) as f64) / 2.0) * 30.0;
    let calc_part = ((calc_defensible.min(2) as f64) / 2.0) * 35.0;
    let retention_part = if srs_reps >= 2 && srs_stability >= 2.0 {
        15.0
    } else if srs_reps >= 1 {
        7.5
    } else {
        0.0
    };
    let score = (study_part + guess_part + calc_part + retention_part).clamp(0.0, 100.0);
    let active_practice = guess_good + calc_defensible;
    let status = if score <= 0.0 {
        "not_started"
    } else if guess_good >= 1 && calc_defensible >= 1 && srs_reps >= 2 {
        "mastered"
    } else if active_practice >= 2 && srs_reps < 2 {
        "needs_retention"
    } else if active_practice >= 1 {
        "practicing"
    } else {
        "studying"
    };
    ((score * 10.0).round() / 10.0, status)
}

#[allow(clippy::too_many_arguments)]
fn apply_practice_srs(
    conn: &rusqlite::Connection,
    slug: &str,
    now: i64,
    guess_delta: (i64, i64),
    calc_delta: (i64, i64),
    rating: FsrsRating,
) -> AppResult<StrategyConceptProgressView> {
    let cur = load_progress(conn, slug, now)?;
    let existing_srs: Option<(f64, i64, Option<i64>)> = conn
        .query_row(
            "SELECT srs_difficulty, srs_lapses, srs_last_review_ms
             FROM strategy_concept_progress
             WHERE concept_slug = ?1",
            params![slug],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (diff, lapses, last_ms) = existing_srs.unwrap_or((5.0, 0, None));
    let elapsed_days = last_ms
        .map(|m| ((now - m).max(0) as f64) / DAY_MS)
        .unwrap_or(0.0);

    let outcome = schedule_review(
        FsrsCardState {
            state: SrsState::from_db(&cur.srs_state),
            stability: cur.srs_stability,
            difficulty: diff,
            reps: cur.srs_reps.max(0) as u32,
            lapses: lapses.max(0) as u32,
        },
        rating,
        elapsed_days,
        DEFAULT_DESIRED_RETENTION,
    );
    let due_ms = now + (outcome.scheduled_days * DAY_MS) as i64;

    let guess_attempts = cur.guess_attempts + guess_delta.0;
    let guess_good = cur.guess_good_decisions + guess_delta.1;
    let calc_attempts = cur.calc_attempts + calc_delta.0;
    let calc_defensible = cur.calc_defensible + calc_delta.1;

    let (score, status) = recompute_mastery(
        cur.lesson_completed,
        cur.model_game_completed,
        guess_good,
        calc_defensible,
        i64::from(outcome.reps),
        outcome.stability,
    );

    conn.execute(
        "INSERT INTO strategy_concept_progress (
            concept_slug, lesson_completed, model_game_completed,
            guess_attempts, guess_good_decisions, calc_attempts, calc_defensible,
            mastery_score, mastery_status,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, user_notes, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?16)
         ON CONFLICT(concept_slug) DO UPDATE SET
            guess_attempts = excluded.guess_attempts,
            guess_good_decisions = excluded.guess_good_decisions,
            calc_attempts = excluded.calc_attempts,
            calc_defensible = excluded.calc_defensible,
            mastery_score = excluded.mastery_score,
            mastery_status = excluded.mastery_status,
            srs_state = excluded.srs_state,
            srs_stability = excluded.srs_stability,
            srs_difficulty = excluded.srs_difficulty,
            srs_reps = excluded.srs_reps,
            srs_lapses = excluded.srs_lapses,
            srs_due_at_ms = excluded.srs_due_at_ms,
            srs_last_review_ms = excluded.srs_last_review_ms,
            srs_scheduled_days = excluded.srs_scheduled_days,
            updated_at_ms = excluded.updated_at_ms",
        params![
            slug,
            i64::from(cur.lesson_completed),
            i64::from(cur.model_game_completed),
            guess_attempts,
            guess_good,
            calc_attempts,
            calc_defensible,
            score,
            status,
            outcome.state.as_str(),
            outcome.stability,
            outcome.difficulty,
            i64::from(outcome.reps),
            i64::from(outcome.lapses),
            due_ms,
            now,
            outcome.scheduled_days,
            cur.user_notes,
        ],
    )
    .map_err(db_error)?;

    load_progress(conn, slug, now)
}

pub fn get_strategy_academy_overview(path: &Path) -> AppResult<StrategyAcademyOverview> {
    let conn = connect(path)?;
    let now = now_ms();
    let opening_counts = user_opening_counts(path)?;
    let specs = all_strategy_concepts();

    let mut eval_count = 0usize;
    let mut pieces_count = 0usize;
    let mut ops_count = 0usize;
    let mut concepts = Vec::with_capacity(specs.len());

    for spec in specs {
        match spec.group {
            "evaluation_structures" => eval_count += 1,
            "pieces_dynamics" => pieces_count += 1,
            "operations_transitions" => ops_count += 1,
            _ => {}
        }
        let (_, diagram_fen) = replay_pgn_prefix_to_board(spec.model_game.pgn_to_moment)?;
        let prog = load_progress(&conn, spec.slug, now)?;
        let matching_games: usize = spec
            .related_openings
            .iter()
            .map(|o| opening_counts.get(*o).copied().unwrap_or(0))
            .sum();

        concepts.push(StrategyConceptSummary {
            slug: spec.slug.to_owned(),
            title: spec.title.to_owned(),
            group: spec.group.to_owned(),
            group_label: group_label_pt(spec.group).to_owned(),
            diagram_fen,
            summary: spec.summary.to_owned(),
            model_game_label: format!(
                "{} vs. {} ({}, {})",
                spec.model_game.white,
                spec.model_game.black,
                spec.model_game.event,
                spec.model_game.year
            ),
            related_opening_slugs: spec
                .related_openings
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            related_endgame_slugs: spec
                .related_endgames
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            user_matching_opening_games: matching_games,
            editorial_status: "verified".to_owned(),
            mastery_status: prog.mastery_status,
            mastery_score: prog.mastery_score,
        });
    }

    let due_reviews_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM strategy_concept_progress WHERE srs_reps > 0 AND srs_due_at_ms <= ?1",
            params![now],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let calc_categories = calculation_categories_summary();
    let total_calc: usize = calc_categories.iter().map(|c| c.exercises_count).sum();

    Ok(StrategyAcademyOverview {
        total_concepts: specs.len(),
        evaluation_structures_count: eval_count,
        pieces_dynamics_count: pieces_count,
        operations_transitions_count: ops_count,
        total_model_games: specs.len(),
        total_calculation_exercises: total_calc,
        due_reviews_count: due_reviews_count.max(0) as usize,
        calculation_categories: calc_categories,
        concepts,
        editorial_policy_note: format!(
            "Conteúdo 100% original ChessForge com 28 partidas históricas de domínio público verificadas lance a lance via cozy-chess em {STRATEGY_EDITORIAL_VERIFIED_ON}."
        ),
        engine_limitations_policy: STRATEGY_ENGINE_LIMITATIONS_POLICY.to_owned(),
    })
}

pub fn get_strategy_concept_detail(path: &Path, slug: &str) -> AppResult<StrategyConceptDetail> {
    let spec = find_strategy_concept(slug)
        .ok_or_else(|| format!("Conceito de meio-jogo não encontrado: '{slug}'."))?;
    let model_game = build_verified_model_game(spec)?;
    let diagram_fen = model_game.critical_moment.fen.clone();
    let opening_counts = user_opening_counts(path)?;

    let related_openings: Vec<StrategyLinkedOpening> = spec
        .related_openings
        .iter()
        .map(|o_slug| StrategyLinkedOpening {
            opening_slug: (*o_slug).to_owned(),
            opening_name: find_opening_family(o_slug)
                .map(|f| f.name.to_owned())
                .unwrap_or_else(|| (*o_slug).to_owned()),
            user_games_count: opening_counts.get(*o_slug).copied().unwrap_or(0),
        })
        .collect();

    let related_endgames: Vec<StrategyLinkedEndgame> = spec
        .related_endgames
        .iter()
        .map(|e_slug| StrategyLinkedEndgame {
            endgame_slug: (*e_slug).to_owned(),
            endgame_title: find_endgame_module(e_slug)
                .map(|m| m.title.to_owned())
                .unwrap_or_else(|| (*e_slug).to_owned()),
        })
        .collect();

    let conn = connect(path)?;
    let now = now_ms();
    let progress = load_progress(&conn, spec.slug, now)?;

    Ok(StrategyConceptDetail {
        slug: spec.slug.to_owned(),
        title: spec.title.to_owned(),
        group: spec.group.to_owned(),
        group_label: group_label_pt(spec.group).to_owned(),
        diagram_fen,
        deep_explanation: spec.deep_explanation.to_owned(),
        evaluation_criteria: spec
            .evaluation_criteria
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        white_plans: spec.white_plans.iter().map(|s| (*s).to_owned()).collect(),
        black_plans: spec.black_plans.iter().map(|s| (*s).to_owned()).collect(),
        common_mistakes: spec
            .common_mistakes
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        related_openings,
        related_endgames,
        model_game,
        editorial_status: "verified".to_owned(),
        editorial_verified_on: STRATEGY_EDITORIAL_VERIFIED_ON.to_owned(),
        engine_limitations_policy: STRATEGY_ENGINE_LIMITATIONS_POLICY.to_owned(),
        progress,
    })
}

pub fn complete_strategy_step(
    path: &Path,
    slug: &str,
    step_kind: &str, // "lesson" | "model_game"
) -> AppResult<StrategyConceptProgressView> {
    let spec = find_strategy_concept(slug)
        .ok_or_else(|| format!("Conceito de meio-jogo desconhecido: '{slug}'."))?;
    if !matches!(step_kind, "lesson" | "model_game") {
        return Err("Tipo de etapa inválido (use 'lesson' ou 'model_game').".into());
    }
    let conn = connect(path)?;
    let now = now_ms();
    let cur = load_progress(&conn, spec.slug, now)?;
    let lesson = cur.lesson_completed || step_kind == "lesson";
    let model = cur.model_game_completed || step_kind == "model_game";

    let (score, status) = recompute_mastery(
        lesson,
        model,
        cur.guess_good_decisions,
        cur.calc_defensible,
        cur.srs_reps,
        cur.srs_stability,
    );

    conn.execute(
        "INSERT INTO strategy_concept_progress (
            concept_slug, lesson_completed, model_game_completed,
            mastery_score, mastery_status, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(concept_slug) DO UPDATE SET
            lesson_completed = excluded.lesson_completed,
            model_game_completed = excluded.model_game_completed,
            mastery_score = excluded.mastery_score,
            mastery_status = excluded.mastery_status,
            updated_at_ms = excluded.updated_at_ms",
        params![
            spec.slug,
            i64::from(lesson),
            i64::from(model),
            score,
            status,
            now
        ],
    )
    .map_err(db_error)?;
    load_progress(&conn, spec.slug, now)
}

pub fn save_strategy_notes(
    path: &Path,
    slug: &str,
    notes: &str,
) -> AppResult<StrategyConceptProgressView> {
    let spec = find_strategy_concept(slug)
        .ok_or_else(|| format!("Conceito de meio-jogo desconhecido: '{slug}'."))?;
    let trimmed = notes.trim();
    if trimmed.len() > 8000 {
        return Err("As anotações de meio-jogo devem ter no máximo 8.000 caracteres.".into());
    }
    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO strategy_concept_progress (concept_slug, user_notes, updated_at_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(concept_slug) DO UPDATE SET
            user_notes = excluded.user_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![spec.slug, trimmed, now],
    )
    .map_err(db_error)?;
    load_progress(&conn, spec.slug, now)
}

pub fn list_calculation_exercises(
    category: Option<&str>,
) -> AppResult<Vec<CalculationExerciseItem>> {
    let all = build_verified_calculation_exercises()?;
    match category.map(str::trim).filter(|s| !s.is_empty()) {
        Some(cat) => Ok(all.into_iter().filter(|e| e.category == cat).collect()),
        None => Ok(all),
    }
}

pub fn submit_calculation_proposal(
    path: &Path,
    engine_slot: &EngineSlot,
    req: SubmitCalculationProposalRequest,
) -> AppResult<CalculationProposalResult> {
    let outcome = assess_calculation_proposal(
        path,
        engine_slot,
        &req.exercise_id,
        &req.proposed_line,
        &req.user_eval,
        &req.user_reasoning,
    )?;

    let conn = connect(path)?;
    let now = now_ms();
    let uci_joined = outcome.proposed_line_uci.join(" ");
    let san_joined = outcome.proposed_line_san.join(" ");

    conn.execute(
        "INSERT INTO strategy_calculation_logs (
            exercise_id, concept_slug, category, proposed_line_uci, proposed_line_san,
            resulting_fen, user_eval, user_reasoning, verdict, validation_source, created_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            req.exercise_id,
            outcome.concept_slug,
            outcome.category,
            uci_joined,
            san_joined,
            outcome.resulting_fen,
            req.user_eval.trim().to_ascii_lowercase(),
            req.user_reasoning.trim(),
            outcome.verdict,
            outcome.validation_source,
            now
        ],
    )
    .map_err(db_error)?;

    let rating = match (
        outcome.accepted_defensible,
        outcome.user_eval_matches_direction,
    ) {
        (true, true) => FsrsRating::Good,
        (true, false) => FsrsRating::Hard,
        (false, _) => FsrsRating::Again,
    };
    let progress = apply_practice_srs(
        &conn,
        &outcome.concept_slug,
        now,
        (0, 0),
        (1, if outcome.accepted_defensible { 1 } else { 0 }),
        rating,
    )?;

    Ok(CalculationProposalResult {
        legal: true,
        accepted_defensible: outcome.accepted_defensible,
        verdict: outcome.verdict,
        verdict_label: outcome.verdict_label,
        proposed_line_san: outcome.proposed_line_san,
        proposed_line_uci: outcome.proposed_line_uci,
        resulting_fen: outcome.resulting_fen,
        user_eval_matches_direction: outcome.user_eval_matches_direction,
        expected_eval_label: outcome.expected_eval_label,
        validation_source: outcome.validation_source,
        engine_note: outcome.engine_note,
        engine_limitation_note: outcome.engine_limitation_note,
        feedback: outcome.feedback,
        progress,
    })
}

/// Avalia um lance no modo "Adivinhe o Lance" distinguindo estritamente as 5 categorias:
/// 1. `master_played` (Lance jogado pelo mestre)
/// 2. `engine_preferred` (Lance preferido pela engine)
/// 3. `equivalent_alternative` (Alternativa equivalente)
/// 4. `practical_acceptable` (Decisão prática aceitável)
/// 5. `objective_error` (Erro objetivo)
///
/// Reconhece explicitamente limitações da engine e nunca fabrica justificativas fictícias.
pub fn submit_guess_move(
    path: &Path,
    engine_slot: &EngineSlot,
    req: SubmitGuessMoveRequest,
) -> AppResult<GuessMoveResult> {
    let spec = find_strategy_concept(&req.concept_slug).ok_or_else(|| {
        format!(
            "Conceito de meio-jogo não encontrado: '{}'.",
            req.concept_slug
        )
    })?;
    let model_game = build_verified_model_game(spec)?;
    let moment = &model_game.critical_moment;
    let (board, start_fen) = replay_pgn_prefix_to_board(spec.model_game.pgn_to_moment)?;

    let raw_move = req.played_move_uci.trim();
    let mv = parse_uci_move(&board, &raw_move.to_ascii_lowercase())
        .or_else(|_| parse_san_move(&board, raw_move))
        .map_err(|_| format!("Lance '{raw_move}' inválido ou ilegal nesta posição."))?;
    if !board.is_legal(mv) {
        return Err(format!("O lance '{raw_move}' não é legal nesta posição."));
    }
    let played_uci = move_to_standard_uci(&board, mv);
    let played_san = move_to_san(&board, mv);

    let mut validation_source = "curated_model_game".to_owned();
    let (decision_category, decision_label, is_acceptable, feedback) = if played_uci
        .eq_ignore_ascii_case(&moment.master_move_uci)
    {
        let dual_note = if moment
            .master_move_uci
            .eq_ignore_ascii_case(&moment.engine_preferred_uci)
        {
            " (nesta posição, o lance histórico também coincide com a preferência da engine!)"
        } else {
            ""
        };
        (
            "master_played".to_owned(),
            "Lance jogado pelo mestre".to_owned(),
            true,
            format!(
                "Excelente! Você encontrou {played_san}, o lance jogado por {}{dual_note}. {}",
                if moment.side_to_move == "white" {
                    &model_game.white
                } else {
                    &model_game.black
                },
                moment.master_move_note
            ),
        )
    } else if played_uci.eq_ignore_ascii_case(&moment.engine_preferred_uci) {
        (
                "engine_preferred".to_owned(),
                "Lance preferido pela engine".to_owned(),
                true,
                format!(
                    "Ótima decisão objetiva! {played_san} é o lance preferido pela engine moderna (o mestre jogou {}). {}",
                    moment.master_move_san, moment.engine_preferred_note
                ),
            )
    } else if moment
        .equivalent_moves_uci
        .iter()
        .any(|u| u.eq_ignore_ascii_case(&played_uci))
    {
        (
                "equivalent_alternative".to_owned(),
                "Alternativa equivalente".to_owned(),
                true,
                format!(
                    "Alternativa equivalente aceita! {played_san} mantém avaliação estratégica comparável ao lance do mestre ({}) e à preferência da engine ({}).",
                    moment.master_move_san, moment.engine_preferred_san
                ),
            )
    } else if moment
        .practical_acceptable_uci
        .iter()
        .any(|u| u.eq_ignore_ascii_case(&played_uci))
    {
        (
                "practical_acceptable".to_owned(),
                "Decisão prática aceitável".to_owned(),
                true,
                format!(
                    "Decisão prática aceitável! {played_san} é perfeitamente jogável em partidas humanas, embora {} (mestre) ou {} (engine) ofereçam plano mais incisivo.",
                    moment.master_move_san, moment.engine_preferred_san
                ),
            )
    } else if moment
        .objective_error_uci
        .iter()
        .any(|u| u.eq_ignore_ascii_case(&played_uci))
    {
        (
                "objective_error".to_owned(),
                "Erro objetivo".to_owned(),
                false,
                format!(
                    "Erro objetivo detectado com {played_san}. Compare com o lance do mestre ({}) e a preferência da engine ({}): {}",
                    moment.master_move_san, moment.engine_preferred_san, moment.master_move_note
                ),
            )
    } else {
        // Lance livre fora da lista pré-curada: usa Stockfish opcional para classificar sem inventar plano fictício!
        let mut after_board = board.clone();
        after_board.play_unchecked(mv);
        let after_fen = after_board.to_string();

        let mut eng_outcome: Option<(String, String, bool, String)> = None;
        if let Ok(settings) = load_settings(path) {
            if let Some(exec) = settings
                .engine_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let opts = Options {
                    depth: 13,
                    time_ms: 850,
                    nodes: Some(140_000),
                    multi_pv: 1,
                    threads: settings.analysis_threads.clamp(1, 2),
                    hash_mb: settings.analysis_hash_mb.clamp(16, 128),
                };
                if let (Ok(base_res), Ok(after_res)) = (
                    engine_slot.search(SearchRequest {
                        request_id: None,
                        executable: exec.to_owned(),
                        fen: start_fen,
                        history: None,
                        options: opts,
                        priority: SearchPriority::Interactive,
                        new_game: true,
                        external_cancel: None,
                        on_event: None,
                    }),
                    engine_slot.search(SearchRequest {
                        request_id: None,
                        executable: exec.to_owned(),
                        fen: after_fen,
                        history: None,
                        options: opts,
                        priority: SearchPriority::Interactive,
                        new_game: true,
                        external_cancel: None,
                        on_event: None,
                    }),
                ) {
                    if let (Some(bl), Some(al)) = (base_res.lines.first(), after_res.lines.first())
                    {
                        let to_cp = |s: Score| match s {
                            Score::Cp(cp) => cp,
                            Score::Mate(m) => {
                                if m > 0 {
                                    10_000
                                } else {
                                    -10_000
                                }
                            }
                        };
                        let base_cp = to_cp(bl.score);
                        let after_cp = -to_cp(al.score);
                        let drop = base_cp - after_cp;
                        validation_source = "stockfish_fallback".to_owned();
                        if drop <= 30 {
                            eng_outcome = Some((
                                    "equivalent_alternative".into(),
                                    "Alternativa equivalente".into(),
                                    true,
                                    format!(
                                        "{played_san} foi validado pela engine ({} prof. {}) com variação de {:+.2} peões (alternativa equivalente; sem justificativa estratégica fabricada).",
                                        after_res.engine,
                                        al.depth,
                                        f64::from(after_cp - base_cp) / 100.0
                                    ),
                                ));
                        } else if drop <= 95 {
                            eng_outcome = Some((
                                    "practical_acceptable".into(),
                                    "Decisão prática aceitável".into(),
                                    true,
                                    format!(
                                        "{played_san} é decisão prática aceitável segundo {} (prof. {}, perda de {:.2} peões). Compare com {} (mestre).",
                                        after_res.engine,
                                        al.depth,
                                        f64::from(drop) / 100.0,
                                        moment.master_move_san
                                    ),
                                ));
                        } else {
                            eng_outcome = Some((
                                    "objective_error".into(),
                                    "Erro objetivo".into(),
                                    false,
                                    format!(
                                        "{played_san} representa erro objetivo segundo {} (prof. {}, queda de {:.2} peões). Compare com {} (mestre) ou {} (engine).",
                                        after_res.engine,
                                        al.depth,
                                        f64::from(drop) / 100.0,
                                        moment.master_move_san,
                                        moment.engine_preferred_san
                                    ),
                                ));
                        }
                    }
                }
            }
        }

        if let Some(res) = eng_outcome {
            res
        } else {
            validation_source = "offline_curated_only".to_owned();
            (
                    "objective_error".to_owned(),
                    "Erro objetivo".to_owned(),
                    false,
                    format!(
                        "{played_san} não integra as continuações recomendadas curadas (mestre: {}, engine: {}). Configure Stockfish local se quiser auditar outras linhas livres sem justificativas fictícias.",
                        moment.master_move_san, moment.engine_preferred_san
                    ),
                )
        }
    };

    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO strategy_guess_logs (
            concept_slug, moment_id, played_move_uci, played_move_san, decision_category, created_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            spec.slug,
            moment.moment_id,
            played_uci,
            played_san,
            decision_category,
            now
        ],
    )
    .map_err(db_error)?;

    let rating = match decision_category.as_str() {
        "master_played" | "engine_preferred" => FsrsRating::Good,
        "equivalent_alternative" | "practical_acceptable" => FsrsRating::Hard,
        _ => FsrsRating::Again,
    };
    let progress = apply_practice_srs(
        &conn,
        spec.slug,
        now,
        (1, if is_acceptable { 1 } else { 0 }),
        (0, 0),
        rating,
    )?;

    Ok(GuessMoveResult {
        played_move_uci: played_uci,
        played_move_san: played_san,
        decision_category,
        decision_label,
        is_acceptable_decision: is_acceptable,
        master_move_san: moment.master_move_san.clone(),
        master_move_note: moment.master_move_note.clone(),
        engine_preferred_san: moment.engine_preferred_san.clone(),
        engine_preferred_note: moment.engine_preferred_note.clone(),
        illustrative_variation: moment.illustrative_variation.clone(),
        validation_source,
        engine_limitation_note: format!(
            "{} {}",
            moment.engine_limitation_note, STRATEGY_ENGINE_LIMITATIONS_POLICY
        ),
        feedback,
        progress,
    })
}

pub fn analyze_player_strategy_integration(
    path: &Path,
) -> AppResult<StrategyPlayerIntegrationReport> {
    integration::analyze_player_strategy_integration(path)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::{
        endgames::catalog_40::find_endgame_module, openings::catalog_37::find_opening_family,
    };

    use super::{
        calculation_lab::parse_user_proposed_variation,
        catalog_28::{
            all_strategy_concepts, build_verified_calculation_exercises, build_verified_model_game,
            calculation_categories_summary, replay_pgn_prefix_to_board,
        },
    };

    #[test]
    fn all_28_strategy_concepts_model_games_and_9_calc_exercises_are_legal_via_cozy_chess() {
        let concepts = all_strategy_concepts();
        assert_eq!(
            concepts.len(),
            28,
            "Currículo deve ter exatamente 28 conceitos"
        );

        let mut slugs = HashSet::new();
        let mut g_eval = 0usize;
        let mut g_pieces = 0usize;
        let mut g_ops = 0usize;

        let mut errors: Vec<String> = Vec::new();
        for spec in concepts {
            assert!(slugs.insert(spec.slug), "Slug duplicado: {}", spec.slug);
            match spec.group {
                "evaluation_structures" => g_eval += 1,
                "pieces_dynamics" => g_pieces += 1,
                "operations_transitions" => g_ops += 1,
                other => panic!("Grupo inesperado: {other}"),
            }

            match build_verified_model_game(spec) {
                Ok(mg) => {
                    if mg.critical_moment.fen.is_empty() {
                        errors.push(format!("FEN vazio em {}", spec.slug));
                    }
                    if mg.comprehension.correct_index >= mg.comprehension.options.len() {
                        errors.push(format!("correct_index inválido em {}", spec.slug));
                    }
                    if let Ok((b, _)) = replay_pgn_prefix_to_board(spec.model_game.pgn_to_moment) {
                        if let Err(e) = parse_user_proposed_variation(
                            &b,
                            spec.model_game.illustrative_variation,
                        ) {
                            errors.push(format!(
                                "Variação ilustrativa inválida em {}: {e}",
                                spec.slug
                            ));
                        }
                    }
                }
                Err(e) => errors.push(format!("Modelo '{}': {e}", spec.slug)),
            }

            if spec.related_openings.is_empty() {
                errors.push(format!("Conceito {} sem aberturas vinculadas", spec.slug));
            }
            for o in spec.related_openings {
                if find_opening_family(o).is_none() {
                    errors.push(format!(
                        "Abertura '{}' inexistente na Opening Academy (conceito {})",
                        o, spec.slug
                    ));
                }
            }
            if spec.related_endgames.is_empty() {
                errors.push(format!("Conceito {} sem finais vinculados", spec.slug));
            }
            for e in spec.related_endgames {
                if find_endgame_module(e).is_none() {
                    errors.push(format!(
                        "Final '{}' inexistente na Endgame Academy (conceito {})",
                        e, spec.slug
                    ));
                }
            }
        }

        if let Err(e) = build_verified_calculation_exercises() {
            errors.push(format!("Calc exercises: {e}"));
        }

        assert!(
            errors.is_empty(),
            "Erros encontrados no catálogo Strategy Academy ({}):\n{}",
            errors.len(),
            errors.join("\n")
        );

        assert_eq!(g_eval, 12);
        assert_eq!(g_pieces, 10);
        assert_eq!(g_ops, 6);

        let calc_cats = calculation_categories_summary();
        assert_eq!(
            calc_cats.len(),
            9,
            "Deve cobrir todas as 9 categorias de cálculo"
        );
        for cat in &calc_cats {
            assert!(
                cat.exercises_count >= 1,
                "Categoria de cálculo '{}' sem exercício",
                cat.id
            );
        }

        let calc_items = build_verified_calculation_exercises().unwrap();
        assert_eq!(calc_items.len(), 9);
        assert!(
            calc_items
                .iter()
                .any(|c| c.category == "blind_calculation" && c.is_blind_mode),
            "Deve existir exercício de cálculo sem mover peças (blind_calculation)"
        );
    }
}
