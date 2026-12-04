pub mod catalog_40;
pub mod evaluator;
pub mod player_analysis;
pub mod schema;

use std::path::Path;

use cozy_chess::Color;
use rusqlite::{params, OptionalExtension};

use crate::{
    analysis::cache::now_ms,
    engine::{validate_fen, EngineSlot},
    openings::fsrs::{
        schedule_review, FsrsCardState, FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION,
    },
    persistence::{connect, db_error},
    syzygy::{canonical_material_signature, inspect_syzygy_inventory, probe_syzygy_position},
    AppResult,
};

use catalog_40::{
    all_endgame_modules, all_study_modes, build_interactive_checkpoints, build_verified_demo_steps,
    build_verified_exercises, endgame_references, find_endgame_module, goal_label_pt,
    level_label_pt,
};
use evaluator::{evaluate_endgame_move, play_endgame_vs_engine_move};
use player_analysis::list_personal_endgame_exercises;
use schema::{
    EndgameAcademyOverview, EndgameExerciseItem, EndgameModuleDetail, EndgameModuleProgressView,
    EndgameModuleSummary, EndgameMoveEvaluation, EndgameSessionDetail, PlayEndgameVsEngineRequest,
    PlayEndgameVsEngineResponse, StartEndgameSessionRequest, SubmitEndgameMoveRequest,
};

const DAY_MS: f64 = 86_400_000.0;

fn default_progress(slug: &str) -> EndgameModuleProgressView {
    EndgameModuleProgressView {
        module_slug: slug.to_owned(),
        demo_completed: false,
        interactive_completed: false,
        exercises_attempted: 0,
        exercises_passed: 0,
        no_hint_passed: 0,
        defense_passed: 0,
        conversion_passed: 0,
        vs_engine_completed: 0,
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
) -> AppResult<EndgameModuleProgressView> {
    let row = conn
        .query_row(
            "SELECT demo_completed, interactive_completed, exercises_attempted, exercises_passed,
                    no_hint_passed, defense_passed, conversion_passed, vs_engine_completed,
                    mastery_score, mastery_status, srs_state, srs_stability, srs_reps,
                    srs_due_at_ms, srs_scheduled_days, user_notes
             FROM endgame_module_progress
             WHERE module_slug = ?1",
            params![slug],
            |r| {
                let srs_reps: i64 = r.get(12)?;
                let srs_due: i64 = r.get(13)?;
                Ok(EndgameModuleProgressView {
                    module_slug: slug.to_owned(),
                    demo_completed: r.get::<_, i64>(0)? != 0,
                    interactive_completed: r.get::<_, i64>(1)? != 0,
                    exercises_attempted: r.get(2)?,
                    exercises_passed: r.get(3)?,
                    no_hint_passed: r.get(4)?,
                    defense_passed: r.get(5)?,
                    conversion_passed: r.get(6)?,
                    vs_engine_completed: r.get(7)?,
                    mastery_score: r.get(8)?,
                    mastery_status: r.get(9)?,
                    srs_state: r.get(10)?,
                    srs_stability: r.get(11)?,
                    srs_reps,
                    srs_scheduled_days: r.get(14)?,
                    is_due_for_review: srs_reps > 0 && srs_due <= now,
                    user_notes: r.get(15)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or_else(|| default_progress(slug)))
}

#[allow(clippy::too_many_arguments)]
fn recompute_mastery(
    demo_completed: bool,
    interactive_completed: bool,
    exercises_passed: i64,
    no_hint_passed: i64,
    vs_engine_completed: i64,
    srs_reps: i64,
    srs_stability: f64,
) -> (f64, &'static str) {
    // Leitura/demo sozinha tem teto de 20% — domínio real exige prática sem dicas + FSRS-5!
    let study_part = (if demo_completed { 10.0 } else { 0.0 })
        + (if interactive_completed { 10.0 } else { 0.0 });
    let practice_part = ((exercises_passed.min(3) as f64) / 3.0) * 35.0;
    let no_hint_part = if no_hint_passed >= 1 { 20.0 } else { 0.0 };
    let engine_part = if vs_engine_completed >= 1 { 10.0 } else { 0.0 };
    let retention_part = if srs_reps >= 2 && srs_stability >= 2.0 {
        15.0
    } else if srs_reps >= 1 {
        7.5
    } else {
        0.0
    };
    let score = (study_part + practice_part + no_hint_part + engine_part + retention_part)
        .clamp(0.0, 100.0);
    let status = if score <= 0.0 {
        "not_started"
    } else if exercises_passed >= 2 && no_hint_passed >= 1 && srs_reps >= 2 {
        "mastered"
    } else if exercises_passed >= 1 && no_hint_passed >= 1 && srs_reps < 2 {
        "needs_retention"
    } else if exercises_passed >= 1 {
        "practicing"
    } else {
        "studying"
    };
    ((score * 10.0).round() / 10.0, status)
}

fn mode_label_pt(mode: &str) -> &'static str {
    match mode {
        "demo_lesson" => "Lição demonstrativa",
        "interactive_explanation" => "Explicação interativa",
        "move_choice" => "Exercício de escolha de lance",
        "vs_engine" => "Prática completa contra engine",
        "no_hints_exam" => "Avaliação sem dicas",
        "defense_inferior" => "Defesa de posições inferiores",
        "convert_winning" => "Conversão de posições ganhas",
        "timed_training" => "Treinamento cronometrado",
        "spaced_repetition" => "Revisão espaçada (FSRS-5)",
        "own_games_endgames" => "Finais das próprias partidas",
        _ => "Treino de finais",
    }
}

pub fn get_endgame_academy_overview(path: &Path) -> AppResult<EndgameAcademyOverview> {
    let conn = connect(path)?;
    let now = now_ms();
    let specs = all_endgame_modules();

    let mut basic_count = 0usize;
    let mut intermediate_count = 0usize;
    let mut advanced_count = 0usize;
    let mut specialist_count = 0usize;
    let mut modules = Vec::with_capacity(specs.len());

    for spec in specs {
        match spec.level {
            "basic" => basic_count += 1,
            "intermediate" => intermediate_count += 1,
            "advanced" => advanced_count += 1,
            "specialist" => specialist_count += 1,
            _ => {}
        }
        let board = validate_fen(spec.start_fen)?;
        let (material_signature, piece_count) = canonical_material_signature(&board);
        let prog = load_progress(&conn, spec.slug, now)?;
        modules.push(EndgameModuleSummary {
            slug: spec.slug.to_owned(),
            title: spec.title.to_owned(),
            level: spec.level.to_owned(),
            level_label: level_label_pt(spec.level).to_owned(),
            category: spec.category.to_owned(),
            goal: spec.goal.to_owned(),
            start_fen: spec.start_fen.to_owned(),
            material_signature,
            piece_count,
            summary: spec.summary.to_owned(),
            demo_steps_count: spec.demo_moves.len(),
            exercises_count: spec.exercises.len(),
            syzygy_eligible: piece_count <= 7,
            mastery_status: prog.mastery_status,
            mastery_score: prog.mastery_score,
            is_due_for_review: prog.is_due_for_review,
        });
    }

    let due_reviews_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM endgame_exercise_retention WHERE srs_due_at_ms <= ?1",
            params![now],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let personal_exercises_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM endgame_personal_exercises", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);

    let syzygy_inventory = inspect_syzygy_inventory(path)?;

    Ok(EndgameAcademyOverview {
        total_modules: specs.len(),
        basic_count,
        intermediate_count,
        advanced_count,
        specialist_count,
        due_reviews_count: due_reviews_count.max(0) as usize,
        personal_exercises_count: personal_exercises_count.max(0) as usize,
        study_modes: all_study_modes(),
        modules,
        syzygy_inventory,
        references: endgame_references(),
        evaluation_methodology_summary: "Validação multicamada: (1) legalidade cozy-chess + regra dos 50 lances; (2) tablebases locais Syzygy (WDL/DTZ/mate) aceitando todos os lances que preservam o resultado exigido; (3) fallback transparente para Stockfish local informando limites de confiança/horizonte quando Syzygy não está instalado.".into(),
    })
}

pub fn get_endgame_module_detail(path: &Path, slug: &str) -> AppResult<EndgameModuleDetail> {
    let spec = find_endgame_module(slug)
        .ok_or_else(|| format!("Módulo de final não encontrado: '{slug}'."))?;
    let board = validate_fen(spec.start_fen)?;
    let (material_signature, piece_count) = canonical_material_signature(&board);
    let demo_steps = build_verified_demo_steps(spec)?;
    let exercises = build_verified_exercises(spec)?;
    let interactive_checkpoints = build_interactive_checkpoints(spec);
    let syzygy_probe = probe_syzygy_position(path, spec.start_fen, None)?;

    let conn = connect(path)?;
    let now = now_ms();
    let progress = load_progress(&conn, spec.slug, now)?;

    Ok(EndgameModuleDetail {
        slug: spec.slug.to_owned(),
        title: spec.title.to_owned(),
        level: spec.level.to_owned(),
        level_label: level_label_pt(spec.level).to_owned(),
        category: spec.category.to_owned(),
        goal: spec.goal.to_owned(),
        goal_label: goal_label_pt(spec.goal).to_owned(),
        start_fen: spec.start_fen.to_owned(),
        material_signature,
        piece_count,
        syzygy_eligible: piece_count <= 7,
        theory_explanation: spec.theory_explanation.to_owned(),
        key_principles: spec
            .key_principles
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        technique_checklist: spec
            .technique_checklist
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        common_mistakes: spec
            .common_mistakes
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        demo_steps,
        interactive_checkpoints,
        exercises,
        references: endgame_references(),
        syzygy_probe,
        progress,
    })
}

pub fn complete_endgame_study_step(
    path: &Path,
    slug: &str,
    step_kind: &str, // "demo" | "interactive" | "vs_engine"
) -> AppResult<EndgameModuleProgressView> {
    let spec = find_endgame_module(slug)
        .ok_or_else(|| format!("Módulo de final desconhecido: '{slug}'."))?;
    let conn = connect(path)?;
    let now = now_ms();
    let cur = load_progress(&conn, spec.slug, now)?;

    let demo = cur.demo_completed || step_kind == "demo";
    let interactive = cur.interactive_completed || step_kind == "interactive";
    let vs_eng = cur.vs_engine_completed + if step_kind == "vs_engine" { 1 } else { 0 };

    let (score, status) = recompute_mastery(
        demo,
        interactive,
        cur.exercises_passed,
        cur.no_hint_passed,
        vs_eng,
        cur.srs_reps,
        cur.srs_stability,
    );

    conn.execute(
        "INSERT INTO endgame_module_progress (
            module_slug, demo_completed, interactive_completed, vs_engine_completed,
            mastery_score, mastery_status, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(module_slug) DO UPDATE SET
            demo_completed = excluded.demo_completed,
            interactive_completed = excluded.interactive_completed,
            vs_engine_completed = excluded.vs_engine_completed,
            mastery_score = excluded.mastery_score,
            mastery_status = excluded.mastery_status,
            updated_at_ms = excluded.updated_at_ms",
        params![
            spec.slug,
            i64::from(demo),
            i64::from(interactive),
            vs_eng,
            score,
            status,
            now
        ],
    )
    .map_err(db_error)?;
    load_progress(&conn, spec.slug, now)
}

pub fn save_endgame_notes(
    path: &Path,
    slug: &str,
    notes: &str,
) -> AppResult<EndgameModuleProgressView> {
    let spec = find_endgame_module(slug)
        .ok_or_else(|| format!("Módulo de final desconhecido: '{slug}'."))?;
    let trimmed = notes.trim();
    if trimmed.len() > 8000 {
        return Err("As anotações de finais devem ter no máximo 8.000 caracteres.".into());
    }
    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO endgame_module_progress (module_slug, user_notes, updated_at_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(module_slug) DO UPDATE SET
            user_notes = excluded.user_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![spec.slug, trimmed, now],
    )
    .map_err(db_error)?;
    load_progress(&conn, spec.slug, now)
}

fn load_session_detail(path: &Path, session_id: i64) -> AppResult<EndgameSessionDetail> {
    let conn = connect(path)?;
    let row = conn
        .query_row(
            "SELECT id, mode, module_slug, timed_limit_sec, no_hints, status,
                    current_index, total_items, solved_count, wrong_count, elapsed_ms, items_json
             FROM endgame_sessions
             WHERE id = ?1",
            params![session_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)? as u32,
                    r.get::<_, i64>(4)? != 0,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)? as usize,
                    r.get::<_, i64>(7)? as usize,
                    r.get::<_, i64>(8)? as usize,
                    r.get::<_, i64>(9)? as usize,
                    r.get::<_, i64>(10)?,
                    r.get::<_, String>(11)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| format!("Sessão de finais #{session_id} não encontrada."))?;

    let items: Vec<EndgameExerciseItem> = serde_json::from_str(&row.11).unwrap_or_default();
    let current_exercise = items.get(row.6).cloned();
    let current_syzygy_probe = match current_exercise.as_ref() {
        Some(ex) => probe_syzygy_position(path, &ex.fen, None).ok(),
        None => None,
    };

    Ok(EndgameSessionDetail {
        session_id: row.0,
        mode: row.1.clone(),
        mode_label: mode_label_pt(&row.1).to_owned(),
        module_slug: row.2,
        timed_limit_sec: row.3,
        no_hints: row.4,
        status: row.5,
        current_index: row.6,
        total_items: row.7,
        solved_count: row.8,
        wrong_count: row.9,
        elapsed_ms: row.10,
        current_exercise,
        current_syzygy_probe,
    })
}

pub fn get_endgame_session(path: &Path, session_id: i64) -> AppResult<EndgameSessionDetail> {
    load_session_detail(path, session_id)
}

pub fn start_endgame_session(
    path: &Path,
    req: StartEndgameSessionRequest,
) -> AppResult<EndgameSessionDetail> {
    let mode = req.mode.trim().to_owned();
    let valid_mode = matches!(
        mode.as_str(),
        "demo_lesson"
            | "interactive_explanation"
            | "move_choice"
            | "vs_engine"
            | "no_hints_exam"
            | "defense_inferior"
            | "convert_winning"
            | "timed_training"
            | "spaced_repetition"
            | "own_games_endgames"
    );
    if !valid_mode {
        return Err(format!("Modo de estudo de finais inválido: '{mode}'."));
    }

    let conn = connect(path)?;
    let now = now_ms();
    let mut items: Vec<EndgameExerciseItem> = Vec::new();

    if mode == "own_games_endgames" {
        let personal = list_personal_endgame_exercises(path)?;
        for ex in personal.into_iter().take(20) {
            if let Ok(board) = validate_fen(&ex.fen) {
                let (sig, cnt) = canonical_material_signature(&board);
                let side_str = if board.side_to_move() == Color::White {
                    "white"
                } else {
                    "black"
                };
                items.push(EndgameExerciseItem {
                    exercise_key: format!("own-g{}-p{}", ex.game_id, ex.ply),
                    module_slug: ex.recommended_module_slug,
                    title: format!("Partida #{} (lance {}) · {}", ex.game_id, ex.ply, ex.endgame_class),
                    fen: ex.fen,
                    side_to_move: side_str.to_owned(),
                    goal: ex.goal.clone(),
                    goal_label: goal_label_pt(&ex.goal).to_owned(),
                    primary_move_uci: ex.best_move_uci,
                    primary_move_san: ex.best_move_san.clone(),
                    equivalent_moves_uci: Vec::new(),
                    material_signature: sig,
                    piece_count: cnt,
                    hint: format!(
                        "Na partida real foi jogado {}. Busque o recurso técnico que preserva o objetivo.",
                        ex.played_move_san
                    ),
                    explanation: ex.evidence_note,
                    source_kind: "own_game".into(),
                    source_game_id: Some(ex.game_id),
                    source_ply: Some(ex.ply),
                });
            }
        }
    } else if mode == "spaced_repetition" {
        // Prioriza cartões FSRS-5 vencidos em endgame_exercise_retention
        let mut stmt = conn
            .prepare(
                "SELECT exercise_key, module_slug FROM endgame_exercise_retention
                 WHERE srs_due_at_ms <= ?1
                 ORDER BY srs_due_at_ms ASC
                 LIMIT 20",
            )
            .map_err(db_error)?;
        let due_keys: Vec<(String, String)> = stmt
            .query_map(params![now], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        for (ekey, mslug) in due_keys {
            if let Some(spec) = find_endgame_module(&mslug) {
                if let Ok(exs) = build_verified_exercises(spec) {
                    if let Some(found) = exs.into_iter().find(|e| e.exercise_key == ekey) {
                        items.push(found);
                    }
                }
            }
        }
    }

    // Se módulo específico foi passado ou o modo usa exercícios do currículo
    if items.is_empty() {
        if let Some(slug) = req.module_slug.as_deref().filter(|s| !s.trim().is_empty()) {
            let spec = find_endgame_module(slug)
                .ok_or_else(|| format!("Módulo de final não encontrado: '{slug}'."))?;
            items = build_verified_exercises(spec)?;
        } else {
            for spec in all_endgame_modules() {
                let include = match mode.as_str() {
                    "defense_inferior" => spec.goal == "draw",
                    "convert_winning" => matches!(spec.goal, "win" | "mate"),
                    _ => true,
                };
                if include {
                    if let Ok(mut exs) = build_verified_exercises(spec) {
                        items.append(&mut exs);
                    }
                }
                if items.len() >= 12 {
                    break;
                }
            }
        }
    }

    let no_hints = mode == "no_hints_exam";
    let timed_limit_sec = if mode == "timed_training" {
        if req.timed_limit_sec == 0 {
            180
        } else {
            req.timed_limit_sec.clamp(30, 3600)
        }
    } else {
        req.timed_limit_sec
    };
    let total_items = items.len();
    let items_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());

    conn.execute(
        "INSERT INTO endgame_sessions (
            mode, module_slug, timed_limit_sec, no_hints, status,
            current_index, total_items, solved_count, wrong_count, elapsed_ms,
            items_json, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, 'active', 0, ?5, 0, 0, 0, ?6, ?7, ?7)",
        params![
            mode,
            req.module_slug,
            i64::from(timed_limit_sec),
            i64::from(no_hints),
            total_items as i64,
            items_json,
            now
        ],
    )
    .map_err(db_error)?;
    let session_id = conn.last_insert_rowid();
    load_session_detail(path, session_id)
}

pub fn submit_endgame_move(
    path: &Path,
    engine_slot: &EngineSlot,
    req: SubmitEndgameMoveRequest,
) -> AppResult<EndgameMoveEvaluation> {
    let eval = evaluate_endgame_move(
        path,
        engine_slot,
        &req.fen,
        &req.goal,
        &req.primary_move_uci,
        &req.equivalent_moves_uci,
        &req.played_move_uci,
    )?;

    let conn = connect(path)?;
    let now = now_ms();
    let rating = if !eval.passed {
        FsrsRating::Again
    } else if req.used_hint {
        FsrsRating::Hard
    } else {
        FsrsRating::Good
    };

    // 1. Atualiza retenção FSRS-5 por posição em endgame_exercise_retention
    let existing_ex: Option<(String, f64, f64, i64, i64, Option<i64>)> = conn
        .query_row(
            "SELECT srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses, srs_last_review_ms
             FROM endgame_exercise_retention
             WHERE exercise_key = ?1",
            params![req.exercise_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_error)?;

    let (ex_card, ex_elapsed) = match existing_ex {
        Some((st, stab, diff, reps, lapses, last_ms)) => {
            let elapsed = last_ms
                .map(|m| ((now - m).max(0) as f64) / DAY_MS)
                .unwrap_or(0.0);
            (
                FsrsCardState {
                    state: SrsState::from_db(&st),
                    stability: stab,
                    difficulty: diff,
                    reps: reps.max(0) as u32,
                    lapses: lapses.max(0) as u32,
                },
                elapsed,
            )
        }
        None => (
            FsrsCardState {
                state: SrsState::New,
                stability: 0.0,
                difficulty: 5.0,
                reps: 0,
                lapses: 0,
            },
            0.0,
        ),
    };
    let ex_outcome = schedule_review(ex_card, rating, ex_elapsed, DEFAULT_DESIRED_RETENTION);
    let ex_due_ms = now + (ex_outcome.scheduled_days * DAY_MS) as i64;
    let mut expected_list = vec![req.primary_move_uci.clone()];
    expected_list.extend(req.equivalent_moves_uci.clone());
    let expected_json = serde_json::to_string(&expected_list).unwrap_or_else(|_| "[]".into());
    let norm_goal = match req.goal.as_str() {
        "win" | "draw" | "mate" | "find_best" => req.goal.as_str(),
        _ => "find_best",
    };

    conn.execute(
        "INSERT INTO endgame_exercise_retention (
            exercise_key, module_slug, fen, goal, expected_moves_json,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days,
            last_validation_source, last_correct, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?12)
         ON CONFLICT(exercise_key) DO UPDATE SET
            srs_state = excluded.srs_state,
            srs_stability = excluded.srs_stability,
            srs_difficulty = excluded.srs_difficulty,
            srs_reps = excluded.srs_reps,
            srs_lapses = excluded.srs_lapses,
            srs_due_at_ms = excluded.srs_due_at_ms,
            srs_last_review_ms = excluded.srs_last_review_ms,
            srs_scheduled_days = excluded.srs_scheduled_days,
            last_validation_source = excluded.last_validation_source,
            last_correct = excluded.last_correct,
            updated_at_ms = excluded.updated_at_ms",
        params![
            req.exercise_key,
            req.module_slug,
            req.fen,
            norm_goal,
            expected_json,
            ex_outcome.state.as_str(),
            ex_outcome.stability,
            ex_outcome.difficulty,
            i64::from(ex_outcome.reps),
            i64::from(ex_outcome.lapses),
            ex_due_ms,
            now,
            ex_outcome.scheduled_days,
            eval.validation_source,
            i64::from(eval.passed),
        ],
    )
    .map_err(db_error)?;

    // 2. Atualiza progresso e FSRS-5 do módulo
    let cur = load_progress(&conn, &req.module_slug, now)?;
    let existing_mod_srs: Option<(f64, i64, Option<i64>)> = conn
        .query_row(
            "SELECT srs_difficulty, srs_lapses, srs_last_review_ms FROM endgame_module_progress WHERE module_slug = ?1",
            params![req.module_slug],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (m_diff, m_lapses, m_last) = existing_mod_srs.unwrap_or((5.0, 0, None));
    let m_elapsed = m_last
        .map(|m| ((now - m).max(0) as f64) / DAY_MS)
        .unwrap_or(0.0);
    let mod_outcome = schedule_review(
        FsrsCardState {
            state: SrsState::from_db(&cur.srs_state),
            stability: cur.srs_stability,
            difficulty: m_diff,
            reps: cur.srs_reps.max(0) as u32,
            lapses: m_lapses.max(0) as u32,
        },
        rating,
        m_elapsed,
        DEFAULT_DESIRED_RETENTION,
    );
    let mod_due_ms = now + (mod_outcome.scheduled_days * DAY_MS) as i64;

    let attempts = cur.exercises_attempted + 1;
    let passed_cnt = cur.exercises_passed + if eval.passed { 1 } else { 0 };
    let no_hint_cnt = cur.no_hint_passed + if eval.passed && !req.used_hint { 1 } else { 0 };
    let def_cnt = cur.defense_passed
        + if eval.passed && norm_goal == "draw" {
            1
        } else {
            0
        };
    let conv_cnt = cur.conversion_passed
        + if eval.passed && matches!(norm_goal, "win" | "mate") {
            1
        } else {
            0
        };

    let (score, status) = recompute_mastery(
        cur.demo_completed,
        cur.interactive_completed,
        passed_cnt,
        no_hint_cnt,
        cur.vs_engine_completed,
        i64::from(mod_outcome.reps),
        mod_outcome.stability,
    );

    conn.execute(
        "INSERT INTO endgame_module_progress (
            module_slug, demo_completed, interactive_completed,
            exercises_attempted, exercises_passed, no_hint_passed,
            defense_passed, conversion_passed, vs_engine_completed,
            mastery_score, mastery_status,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, user_notes, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?18)
         ON CONFLICT(module_slug) DO UPDATE SET
            exercises_attempted = excluded.exercises_attempted,
            exercises_passed = excluded.exercises_passed,
            no_hint_passed = excluded.no_hint_passed,
            defense_passed = excluded.defense_passed,
            conversion_passed = excluded.conversion_passed,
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
            req.module_slug,
            i64::from(cur.demo_completed),
            i64::from(cur.interactive_completed),
            attempts,
            passed_cnt,
            no_hint_cnt,
            def_cnt,
            conv_cnt,
            cur.vs_engine_completed,
            score,
            status,
            mod_outcome.state.as_str(),
            mod_outcome.stability,
            mod_outcome.difficulty,
            i64::from(mod_outcome.reps),
            i64::from(mod_outcome.lapses),
            mod_due_ms,
            now,
            mod_outcome.scheduled_days,
            cur.user_notes,
        ],
    )
    .map_err(db_error)?;

    // 3. Se veio de uma sessão ativa, avança ponteiro / estatísticas da sessão
    let updated_session = if let Some(sid) = req.session_id {
        if let Ok(sess) = load_session_detail(path, sid) {
            let next_solved = sess.solved_count + if eval.passed { 1 } else { 0 };
            let next_wrong = sess.wrong_count + if eval.passed { 0 } else { 1 };
            let next_idx = if eval.passed {
                (sess.current_index + 1).min(sess.total_items)
            } else {
                sess.current_index
            };
            let next_status = if next_idx >= sess.total_items && sess.total_items > 0 {
                "completed"
            } else {
                "active"
            };
            let next_elapsed = sess.elapsed_ms.saturating_add(req.elapsed_ms.max(0));
            conn.execute(
                "UPDATE endgame_sessions
                 SET current_index = ?1, solved_count = ?2, wrong_count = ?3,
                     elapsed_ms = ?4, status = ?5, updated_at_ms = ?6
                 WHERE id = ?7",
                params![
                    next_idx as i64,
                    next_solved as i64,
                    next_wrong as i64,
                    next_elapsed,
                    next_status,
                    now,
                    sid
                ],
            )
            .map_err(db_error)?;
            load_session_detail(path, sid).ok()
        } else {
            None
        }
    } else {
        None
    };

    let progress = load_progress(&conn, &req.module_slug, now)?;
    Ok(EndgameMoveEvaluation {
        passed: eval.passed,
        accepted_as_alternative: eval.accepted_as_alternative,
        played_move_san: eval.played_move_san,
        played_move_uci: eval.played_move_uci,
        fen_after: eval.fen_after,
        wdl_before: eval.wdl_before,
        wdl_after: eval.wdl_after,
        dtz_after: eval.dtz_after,
        mate_in_moves_after: eval.mate_in_moves_after,
        fifty_move_rule_triggered: eval.fifty_move_rule_triggered,
        validation_source: eval.validation_source,
        confidence_note: eval.confidence_note,
        feedback: eval.feedback,
        srs_state: ex_outcome.state.as_str().to_owned(),
        srs_stability: ex_outcome.stability,
        srs_scheduled_days: ex_outcome.scheduled_days,
        progress,
        session: updated_session,
    })
}

pub fn play_vs_engine(
    path: &Path,
    engine_slot: &EngineSlot,
    req: PlayEndgameVsEngineRequest,
) -> AppResult<PlayEndgameVsEngineResponse> {
    let module_slug = req.module_slug.clone();
    let res = play_endgame_vs_engine_move(path, engine_slot, req)?;
    if res.game_over && res.goal_achieved && find_endgame_module(&module_slug).is_some() {
        let _ = complete_endgame_study_step(path, &module_slug, "vs_engine");
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn all_40_mandatory_endgame_modules_demos_and_exercises_are_legally_valid_via_cozy_chess() {
        let modules = all_endgame_modules();
        assert_eq!(
            modules.len(),
            40,
            "O currículo da Endgame Academy deve conter exatamente os 40 módulos obrigatórios."
        );

        let mut by_level: HashMap<&str, usize> = HashMap::new();
        for spec in modules {
            *by_level.entry(spec.level).or_insert(0) += 1;

            let board = validate_fen(spec.start_fen)
                .unwrap_or_else(|e| panic!("FEN inicial inválida em '{}': {e}", spec.slug));
            assert!(
                board.occupied().len() >= 2,
                "Posição inválida em '{}'",
                spec.slug
            );

            let demo_steps = build_verified_demo_steps(spec)
                .unwrap_or_else(|e| panic!("Falha na lição demo de '{}': {e}", spec.slug));
            assert!(
                !demo_steps.is_empty(),
                "Módulo '{}' deve possuir ao menos 1 lance na lição demonstrativa.",
                spec.slug
            );

            let exercises = build_verified_exercises(spec)
                .unwrap_or_else(|e| panic!("Falha nos exercícios de '{}': {e}", spec.slug));
            assert!(
                !exercises.is_empty(),
                "Módulo '{}' deve possuir ao menos 1 exercício verificado.",
                spec.slug
            );

            assert!(
                spec.checkpoint.correct_index < spec.checkpoint.options.len(),
                "Índice de checkpoint inválido em '{}'",
                spec.slug
            );
        }

        // Confirma contagem exata por nível curricular obrigatório
        assert_eq!(by_level.get("basic").copied(), Some(8));
        assert_eq!(by_level.get("intermediate").copied(), Some(12));
        assert_eq!(by_level.get("advanced").copied(), Some(14));
        assert_eq!(by_level.get("specialist").copied(), Some(6));

        // Confirma presença explícita de Saavedra (c7c8r) e Réti (h8g7)
        let studies = find_endgame_module("classic_studies_saavedra_reti").unwrap();
        let exs = build_verified_exercises(studies).unwrap();
        assert!(exs.iter().any(|e| e.primary_move_uci == "c7c8r"));
        assert!(exs.iter().any(|e| e.primary_move_uci == "h8g7"));

        // Confirma todos os 10 modos de estudo obrigatórios
        assert_eq!(all_study_modes().len(), 10);
    }
}
