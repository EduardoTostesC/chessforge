use rusqlite::{params, OptionalExtension, TransactionBehavior};
use std::path::Path;

use crate::{
    academy::{evaluator::load_exercise_by_id, now_ms},
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    schema::{
        CreateRepetitionSetRequest, RepetitionCycleDetail, RepetitionCycleSummary,
        RepetitionSetSummary, SubmitRepetitionCycleAttemptRequest,
        SubmitRepetitionCycleAttemptResult,
    },
    tracks::ensure_tactical_tracks_and_packs_seeded,
    update_profile_recognition_metrics,
    validator::validate_tactical_move,
};

/// Calcula a meta de dias realista e progressiva para o próximo ciclo de repetição intensiva,
/// evitando metas impraticáveis e adaptando-se ao desempenho real do jogador.
pub fn compute_adaptive_cycle_target(
    cycle_number: i64,
    set_size: usize,
    daily_budget_exercises: usize,
    prev_cycle: Option<&RepetitionCycleSummary>,
) -> (i64, i64, String) {
    let safe_budget = daily_budget_exercises.clamp(5, 250);
    let base_days = ((set_size as f64 / safe_budget as f64).ceil() as i64).clamp(1, 28);

    if cycle_number <= 1 || prev_cycle.is_none() {
        let target_sec = (set_size as i64) * 35;
        return (
            base_days,
            target_sec,
            format!(
                "Ciclo 1 calibrado para {set_size} exercícios em até {base_days} dia(s) (~{safe_budget}/dia), priorizando precisão e compreensão antes da velocidade."
            ),
        );
    }

    let prev = prev_cycle.unwrap();
    let prev_days = prev.target_days.max(1);
    let prev_sec = if prev.total_elapsed_ms > 0 {
        (prev.total_elapsed_ms / 1000).max(set_size as i64 * 4)
    } else {
        prev.target_duration_sec.max(set_size as i64 * 10)
    };

    // Adaptação realista por precisão observada no ciclo anterior:
    // - Precisão >= 85%: acelera de forma sustentável (~60% do tempo/dias anteriores)
    // - Precisão 70..85%: acelera moderadamente (~78%) consolidando reconhecimento
    // - Precisão < 70%: mantém prazo realista (85%..100%) evitando meta impraticável
    let (factor, note) = if prev.accuracy_pct >= 85.0 {
        (
            0.60,
            format!(
                "Ciclo {cycle_number}: alta precisão ({:.1}%) no ciclo anterior — meta acelerada progressivamente em ~40%.",
                prev.accuracy_pct
            ),
        )
    } else if prev.accuracy_pct >= 70.0 {
        (
            0.78,
            format!(
                "Ciclo {cycle_number}: precisão intermediária ({:.1}%) — redução moderada (~22%) para consolidar reconhecimento sem sacrificar acerto.",
                prev.accuracy_pct
            ),
        )
    } else {
        (
            0.90,
            format!(
                "Ciclo {cycle_number}: precisão anterior de {:.1}% (< 70%) — meta mantida acessível (~10% mais rápida) para evitar ritmo impraticável.",
                prev.accuracy_pct
            ),
        )
    };

    let next_days = ((prev_days as f64 * factor).ceil() as i64).clamp(1, prev_days);
    let next_sec = ((prev_sec as f64 * factor).round() as i64).max((set_size as i64) * 4);
    (next_days, next_sec, note)
}

/// Cria um conjunto próprio e original de repetição intensiva (tamanhos 50, 100, 200, 300, 500+
/// ou conforme disponibilidade real local — nunca inventando posições artificiais).
pub fn create_repetition_set(
    db_path: &Path,
    req: CreateRepetitionSetRequest,
) -> AppResult<RepetitionSetSummary> {
    ensure_tactical_tracks_and_packs_seeded(db_path)?;

    let name = req.name.trim();
    if name.is_empty() {
        return Err("Informe um nome para o conjunto de repetição intensiva.".into());
    }
    let requested_size = req.requested_size.clamp(5, 2000);
    let min_rating = req.min_rating.unwrap_or(600).clamp(400, 3200);
    let max_rating = req.max_rating.unwrap_or(2600).clamp(min_rating, 3500);
    let daily_budget = req.daily_budget_exercises.unwrap_or(25).clamp(5, 250);

    let sources: Vec<String> = if req.source_kinds.is_empty() {
        vec![
            "original_curriculum".into(),
            "lichess_cc0".into(),
            "own_game".into(),
        ]
    } else {
        req.source_kinds.clone()
    };

    let mut conn = connect(db_path)?;
    let candidate_ids: Vec<i64> = {
        let mut sql = String::from(
            "SELECT DISTINCT e.id
             FROM academy_exercises e
             LEFT JOIN tactical_theme_index ti ON ti.exercise_id = e.id
             WHERE e.difficulty_rating BETWEEN ?1 AND ?2",
        );
        let mut dyn_params: Vec<rusqlite::types::Value> = vec![
            rusqlite::types::Value::Integer(i64::from(min_rating)),
            rusqlite::types::Value::Integer(i64::from(max_rating)),
        ];

        if !sources.is_empty() {
            let placeholders = (0..sources.len())
                .map(|_| "?")
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" AND e.source_kind IN ({placeholders})"));
            for s in &sources {
                dyn_params.push(rusqlite::types::Value::Text(s.clone()));
            }
        }

        let themes_clean: Vec<String> = req
            .themes
            .iter()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        if !themes_clean.is_empty() {
            let placeholders = (0..themes_clean.len())
                .map(|_| "?")
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" AND ti.theme_slug IN ({placeholders})"));
            for t in &themes_clean {
                dyn_params.push(rusqlite::types::Value::Text(t.clone()));
            }
        }

        sql.push_str(" ORDER BY e.difficulty_rating ASC, e.popularity DESC, e.id ASC LIMIT ?");
        dyn_params.push(rusqlite::types::Value::Integer(requested_size as i64));

        let mut st = conn.prepare(&sql).map_err(db_error)?;
        let rows = st
            .query_map(rusqlite::params_from_iter(dyn_params), |r| {
                r.get::<_, i64>(0)
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    if candidate_ids.is_empty() {
        return Err(
            "Nenhum exercício elegível encontrado com esses filtros. Importe um subconjunto Lichess CC0 ou amplie a faixa de dificuldade."
                .into(),
        );
    }

    let actual_size = candidate_ids.len();
    let availability_note = if actual_size < requested_size {
        format!(
            "Solicitados {requested_size} exercícios; a base local atual possui {actual_size} posições elegíveis. Importe um subconjunto Lichess CC0 ou instale pacotes offline para conjuntos maiores (100/200/300/500+)."
        )
    } else {
        format!(
            "Conjunto completo com {actual_size} posições verificadas (originais/abertas/partidas próprias — sem cópia de seleções comerciais)."
        )
    };

    let ts = now_ms();
    let (target_days, target_sec, adaptation_note) =
        compute_adaptive_cycle_target(1, actual_size, daily_budget, None);

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    tx.execute(
        "INSERT INTO tactical_repetition_sets (
            name, description, source_kinds_json, themes_json, min_rating, max_rating,
            requested_size, actual_size, exercise_ids_json, daily_budget_exercises,
            availability_note, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
        params![
            name,
            req.description.trim(),
            serde_json::to_string(&sources).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&req.themes).unwrap_or_else(|_| "[]".into()),
            min_rating,
            max_rating,
            requested_size as i64,
            actual_size as i64,
            serde_json::to_string(&candidate_ids).unwrap_or_else(|_| "[]".into()),
            daily_budget as i64,
            availability_note,
            ts,
        ],
    )
    .map_err(db_error)?;
    let set_id = tx.last_insert_rowid();

    tx.execute(
        "INSERT INTO tactical_repetition_cycles (
            set_id, cycle_number, target_days, target_duration_sec, status,
            current_index, adaptation_note, started_at_ms
         ) VALUES (?1, 1, ?2, ?3, 'active', 0, ?4, ?5)",
        params![set_id, target_days, target_sec, adaptation_note, ts],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    get_repetition_set_summary(db_path, set_id)
}

pub fn list_repetition_sets(db_path: &Path) -> AppResult<Vec<RepetitionSetSummary>> {
    let conn = connect(db_path)?;
    let ids: Vec<i64> = {
        let mut st = conn
            .prepare("SELECT id FROM tactical_repetition_sets ORDER BY updated_at_ms DESC, id DESC")
            .map_err(db_error)?;
        let rows = st.query_map([], |r| r.get(0)).map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(get_repetition_set_summary(db_path, id)?);
    }
    Ok(out)
}

pub fn get_repetition_set_summary(db_path: &Path, set_id: i64) -> AppResult<RepetitionSetSummary> {
    let conn = connect(db_path)?;
    let (
        name,
        description,
        src_json,
        th_json,
        min_rating,
        max_rating,
        requested_size,
        actual_size,
        daily_budget,
        availability_note,
        created_at_ms,
    ): (
        String,
        String,
        String,
        String,
        i32,
        i32,
        i64,
        i64,
        i64,
        String,
        i64,
    ) = conn
        .query_row(
            "SELECT name, description, source_kinds_json, themes_json, min_rating, max_rating,
                    requested_size, actual_size, daily_budget_exercises, availability_note, created_at_ms
             FROM tactical_repetition_sets WHERE id = ?1",
            [set_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            },
        )
        .map_err(db_error)?;

    let mut st = conn
        .prepare(
            "SELECT id, set_id, cycle_number, target_days, target_duration_sec, status,
                    current_index, solved_count, wrong_count, attempts_total, hints_used,
                    total_elapsed_ms, accuracy_pct, avg_sec_per_puzzle, retention_delta_pct,
                    adaptation_note, started_at_ms, finished_at_ms
             FROM tactical_repetition_cycles
             WHERE set_id = ?1
             ORDER BY cycle_number ASC",
        )
        .map_err(db_error)?;
    let total_ex = actual_size.max(0) as usize;
    let cycles = st
        .query_map([set_id], |r| {
            Ok(RepetitionCycleSummary {
                id: r.get(0)?,
                set_id: r.get(1)?,
                cycle_number: r.get(2)?,
                target_days: r.get(3)?,
                target_duration_sec: r.get(4)?,
                status: r.get(5)?,
                current_index: r.get::<_, i64>(6)?.max(0) as usize,
                total_exercises: total_ex,
                solved_count: r.get::<_, i64>(7)?.max(0) as usize,
                wrong_count: r.get::<_, i64>(8)?.max(0) as usize,
                attempts_total: r.get::<_, i64>(9)?.max(0) as usize,
                hints_used: r.get::<_, i64>(10)?.max(0) as usize,
                total_elapsed_ms: r.get(11)?,
                accuracy_pct: r.get(12)?,
                avg_sec_per_puzzle: r.get(13)?,
                retention_delta_pct: r.get(14)?,
                adaptation_note: r.get(15)?,
                started_at_ms: r.get(16)?,
                finished_at_ms: r.get(17)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    Ok(RepetitionSetSummary {
        id: set_id,
        name,
        description,
        source_kinds: serde_json::from_str(&src_json).unwrap_or_default(),
        themes: serde_json::from_str(&th_json).unwrap_or_default(),
        min_rating,
        max_rating,
        requested_size: requested_size.max(0) as usize,
        actual_size: total_ex,
        daily_budget_exercises: daily_budget.max(1) as usize,
        availability_note,
        cycles,
        created_at_ms,
    })
}

/// Inicia o próximo ciclo (`cycle_number + 1`) com meta adaptativamente mais rápida.
pub fn start_next_repetition_cycle(
    db_path: &Path,
    set_id: i64,
) -> AppResult<RepetitionCycleDetail> {
    let summary = get_repetition_set_summary(db_path, set_id)?;
    let last_cycle = summary.cycles.last();
    if let Some(last) = last_cycle {
        if last.status == "active" {
            return get_repetition_cycle_detail(db_path, last.id);
        }
    }
    let next_num = last_cycle.map(|c| c.cycle_number + 1).unwrap_or(1);
    let (target_days, target_sec, note) = compute_adaptive_cycle_target(
        next_num,
        summary.actual_size,
        summary.daily_budget_exercises,
        last_cycle,
    );

    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO tactical_repetition_cycles (
            set_id, cycle_number, target_days, target_duration_sec, status,
            current_index, adaptation_note, started_at_ms
         ) VALUES (?1, ?2, ?3, ?4, 'active', 0, ?5, ?6)",
        params![set_id, next_num, target_days, target_sec, note, ts],
    )
    .map_err(db_error)?;
    let cycle_id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE tactical_repetition_sets SET updated_at_ms = ?1 WHERE id = ?2",
        params![ts, set_id],
    )
    .map_err(db_error)?;
    drop(conn);

    get_repetition_cycle_detail(db_path, cycle_id)
}

pub fn get_repetition_cycle_detail(
    db_path: &Path,
    cycle_id: i64,
) -> AppResult<RepetitionCycleDetail> {
    let conn = connect(db_path)?;
    let (set_id, cycle_number, current_index, ex_ids_json): (i64, i64, i64, String) = conn
        .query_row(
            "SELECT c.set_id, c.cycle_number, c.current_index, s.exercise_ids_json
             FROM tactical_repetition_cycles c
             INNER JOIN tactical_repetition_sets s ON s.id = c.set_id
             WHERE c.id = ?1",
            [cycle_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(db_error)?;

    let ex_ids: Vec<i64> = serde_json::from_str(&ex_ids_json).unwrap_or_default();
    let idx = current_index.max(0) as usize;
    let current_ex = if let Some(&ex_id) = ex_ids.get(idx) {
        load_exercise_by_id(&conn, ex_id, now_ms())?
    } else {
        None
    };

    // Separa estritamente posição conhecida (ciclo >= 2 ou já tentada antes) vs. inédita!
    let is_known_position = if cycle_number > 1 {
        true
    } else if let Some(ref ex) = current_ex {
        let prior_attempts: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM academy_attempts WHERE exercise_id = ?1",
                [ex.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        prior_attempts > 0
    } else {
        false
    };
    drop(conn);

    let set = get_repetition_set_summary(db_path, set_id)?;
    let cycle = set
        .cycles
        .iter()
        .find(|c| c.id == cycle_id)
        .cloned()
        .ok_or_else(|| "Ciclo de repetição não encontrado.".to_owned())?;

    Ok(RepetitionCycleDetail {
        set,
        cycle,
        current_exercise: current_ex,
        is_known_position,
    })
}

pub fn submit_repetition_cycle_attempt(
    db_path: &Path,
    req: SubmitRepetitionCycleAttemptRequest,
) -> AppResult<SubmitRepetitionCycleAttemptResult> {
    let detail_before = get_repetition_cycle_detail(db_path, req.cycle_id)?;
    if detail_before.cycle.status != "active" {
        return Err("Este ciclo de repetição já foi concluído ou pausado.".into());
    }
    let Some(exercise) = detail_before.current_exercise.clone() else {
        return Err("Nenhum exercício pendente neste ciclo.".into());
    };
    if exercise.id != req.exercise_id {
        return Err("Exercício não corresponde à posição atual do ciclo.".into());
    }

    let val = validate_tactical_move(db_path, &exercise, &req.played_moves_uci, false, true)?;
    let ts = now_ms();
    let elapsed_i64 = req.elapsed_ms.min(600_000) as i64;
    let is_known = detail_before.is_known_position;

    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let pos_idx = detail_before.cycle.current_index as i64;
    tx.execute(
        "INSERT OR REPLACE INTO tactical_repetition_cycle_items (
            cycle_id, position_index, exercise_id, solved, attempts_count,
            hints_used, elapsed_ms, is_known_position, completed_at_ms
         ) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8)",
        params![
            req.cycle_id,
            pos_idx,
            exercise.id,
            if val.solved { 1 } else { 0 },
            req.hints_used as i64,
            elapsed_i64,
            if is_known { 1 } else { 0 },
            ts,
        ],
    )
    .map_err(db_error)?;

    // Registra também em academy_attempts para manter histórico unificado
    tx.execute(
        "INSERT INTO academy_attempts (
            exercise_id, mode, solved, attempts_count, hints_used, elapsed_ms,
            played_moves_json, used_equivalent_alt, fsrs_rating, attempted_at_ms
         ) VALUES (?1, 'repetition_cycles', ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            exercise.id,
            if val.solved { 1 } else { 0 },
            req.hints_used as i64,
            elapsed_i64,
            serde_json::to_string(&req.played_moves_uci).unwrap_or_else(|_| "[]".into()),
            if val.used_equivalent_alt { 1 } else { 0 },
            if !val.solved {
                1
            } else if req.hints_used > 0 {
                2
            } else {
                3
            },
            ts,
        ],
    )
    .map_err(db_error)?;

    let next_index = detail_before.cycle.current_index + 1;
    let new_solved = detail_before.cycle.solved_count + usize::from(val.solved);
    let new_wrong = detail_before.cycle.wrong_count + usize::from(!val.solved);
    let new_attempts = detail_before.cycle.attempts_total + 1;
    let new_hints = detail_before.cycle.hints_used + req.hints_used as usize;
    let new_elapsed = detail_before.cycle.total_elapsed_ms + elapsed_i64;
    let acc_pct = ((new_solved as f64 / new_attempts as f64) * 1000.0).round() / 10.0;
    let avg_sec = ((new_elapsed as f64 / 1000.0 / new_attempts as f64) * 100.0).round() / 100.0;

    let completed = next_index >= detail_before.cycle.total_exercises;
    let new_status = if completed { "completed" } else { "active" };
    let finished_at = if completed { Some(ts) } else { None };

    // Calcula delta de retenção frente ao ciclo anterior (quando ciclo >= 2)
    let prev_acc: Option<f64> = tx
        .query_row(
            "SELECT accuracy_pct FROM tactical_repetition_cycles
             WHERE set_id = ?1 AND cycle_number = ?2",
            params![detail_before.set.id, detail_before.cycle.cycle_number - 1],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let retention_delta = prev_acc.map(|p| ((acc_pct - p) * 10.0).round() / 10.0);

    tx.execute(
        "UPDATE tactical_repetition_cycles
         SET current_index = ?1, solved_count = ?2, wrong_count = ?3,
             attempts_total = ?4, hints_used = ?5, total_elapsed_ms = ?6,
             accuracy_pct = ?7, avg_sec_per_puzzle = ?8, retention_delta_pct = ?9,
             status = ?10, finished_at_ms = ?11
         WHERE id = ?12",
        params![
            next_index as i64,
            new_solved as i64,
            new_wrong as i64,
            new_attempts as i64,
            new_hints as i64,
            new_elapsed,
            acc_pct,
            avg_sec,
            retention_delta,
            new_status,
            finished_at,
            req.cycle_id,
        ],
    )
    .map_err(db_error)?;

    tx.execute(
        "UPDATE tactical_repetition_sets SET updated_at_ms = ?1 WHERE id = ?2",
        params![ts, detail_before.set.id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    // Atualiza métricas separadas de Reconhecimento (conhecidas) vs. Inéditas
    update_profile_recognition_metrics(
        db_path,
        is_known,
        val.solved,
        elapsed_i64,
        None,
        req.hints_used,
    )?;

    let detail_after = get_repetition_cycle_detail(db_path, req.cycle_id)?;
    Ok(SubmitRepetitionCycleAttemptResult {
        solved: val.solved,
        used_equivalent_alt: val.used_equivalent_alt,
        validation_source: val.validation_source,
        feedback: val.feedback,
        expected_line_san: exercise.solution_san,
        is_known_position: is_known,
        detail: detail_after,
    })
}

pub fn delete_repetition_set(db_path: &Path, set_id: i64) -> AppResult<()> {
    let conn = connect(db_path)?;
    conn.execute(
        "DELETE FROM tactical_repetition_sets WHERE id = ?1",
        [set_id],
    )
    .map_err(db_error)?;
    Ok(())
}
