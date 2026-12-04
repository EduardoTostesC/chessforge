use std::collections::{HashMap, HashSet};

use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    openings::fsrs::{
        retrievability, schedule_review, FsrsCardState, FsrsRating, SrsState,
        DEFAULT_DESIRED_RETENTION, FSRS_ALGO_VERSION,
    },
    persistence::db_error,
    AppResult,
};

use super::schema::{
    BookProgressView, ExerciseEvaluationCriteria, SubmitBookAttemptRequest, SubmitBookAttemptResult,
};

/// Resolve um token de lance (UCI como `e2e4` ou SAN como `Nf7#` / `Cf7#`) sobre um `Board` legal.
pub fn parse_flexible_move_to_uci(board: &Board, raw: &str) -> Result<(String, String), String> {
    let clean = raw
        .trim()
        .trim_end_matches('!')
        .trim_end_matches('?')
        .trim();
    if clean.is_empty() {
        return Err("Informe um lance válido no tabuleiro ou no campo de resposta.".into());
    }
    if let Ok(mv) = parse_uci_move(board, clean) {
        if board.is_legal(mv) {
            return Ok((move_to_standard_uci(board, mv), move_to_san(board, mv)));
        }
    }
    // Normaliza inicial de peça em português para inglês caso digitado manualmente (C, B, T, D, R)
    let normalized_san = {
        let mut chars = clean.chars();
        match chars.next() {
            Some('C') => format!("N{}", chars.as_str()),
            Some('T') => format!("R{}", chars.as_str()),
            Some('D') => format!("Q{}", chars.as_str()),
            Some('R')
                if !clean.starts_with("Rx")
                    && !clean
                        .chars()
                        .nth(1)
                        .is_some_and(|c| c.is_ascii_digit() || ('a'..='h').contains(&c)) =>
            {
                clean.to_owned()
            }
            _ => clean.to_owned(),
        }
    };
    for candidate in [clean, normalized_san.as_str()] {
        if let Ok(mv) = parse_san_move(board, candidate) {
            if board.is_legal(mv) {
                return Ok((move_to_standard_uci(board, mv), move_to_san(board, mv)));
            }
        }
    }
    Err(format!(
        "Lance ilegal ou inválido na posição atual: '{raw}'."
    ))
}

/// Converte e valida uma sequência livre de lances (SAN ou UCI) a partir de `base_fen`,
/// devolvendo `(uci_tokens, san_tokens)`. Usado tanto no Cálculo sem Mover Peças quanto
/// ao salvar variantes pessoais separadas no Leitor Enxadrístico Interativo.
pub fn parse_free_variation_line(
    base_fen: &str,
    raw_line: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    let mut board: Board = base_fen
        .trim()
        .parse()
        .map_err(|e| format!("FEN base inválida: {e}"))?;
    let mut uci_out = Vec::new();
    let mut san_out = Vec::new();

    for raw_tok in raw_line.split_whitespace() {
        let tok = raw_tok.trim();
        // Ignora numeração de lances como "1." ou "12..."
        if tok.ends_with('.') || tok.chars().all(|c| c.is_ascii_digit() || c == '.') {
            continue;
        }
        let (u, s) = parse_flexible_move_to_uci(&board, tok)?;
        let mv =
            parse_uci_move(&board, &u).map_err(|_| format!("Falha interna ao aplicar '{u}'"))?;
        board
            .try_play(mv)
            .map_err(|_| format!("Lance ilegal na sequência: '{tok}'"))?;
        uci_out.push(u);
        san_out.push(s);
    }

    if uci_out.is_empty() {
        return Err("A variante informada não contém nenhum lance válido.".into());
    }
    Ok((uci_out, san_out))
}

/// Recalcula de forma estritamente separada o progresso do livro:
/// - Percentual de leitura (`read_pct`)
/// - Percentual de atividades concluídas (`activities_completed_pct`)
/// - Domínio demonstrado (`demonstrated_mastery_pct`) — **NUNCA concedido apenas por leitura (teto 15%)!**
/// - Retenção FSRS-5 (`retention_pct`)
/// - Precisão (`accuracy_pct`), tempo médio, tentativas, dicas, conceitos dominados e deficientes.
pub fn recompute_and_persist_book_progress(
    conn: &Connection,
    book_id: &str,
) -> AppResult<BookProgressView> {
    let now = now_ms();

    let total_units: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM book_study_units WHERE book_id = ?1",
            params![book_id],
            |r| Ok(r.get::<_, i64>(0)?.max(0) as usize),
        )
        .map_err(db_error)?;

    let total_exercises: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM book_exercises WHERE book_id = ?1",
            params![book_id],
            |r| Ok(r.get::<_, i64>(0)?.max(0) as usize),
        )
        .map_err(db_error)?;

    let (
        read_units_json,
        total_study_time_sec,
        last_mode,
        last_unit_id,
        last_position_id,
        last_ply,
        last_physical_pdf_page,
        last_printed_page,
        last_activity_at_ms,
    ): (String, i64, String, String, String, i64, i64, String, i64) = conn
        .query_row(
            "SELECT read_units_json, total_study_time_sec, last_mode, last_unit_id,
                    last_position_id, last_ply, last_physical_pdf_page, last_printed_page, last_activity_at_ms
             FROM book_progress WHERE book_id = ?1",
            params![book_id],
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
                ))
            },
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or_else(|| {
            (
                "[]".into(),
                0,
                "interactive_course".into(),
                String::new(),
                String::new(),
                0,
                1,
                String::new(),
                0,
            )
        });

    let read_units: Vec<String> = serde_json::from_str(&read_units_json).unwrap_or_default();
    let read_pct = if total_units > 0 {
        ((read_units.len() as f64 / total_units as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    // Analisa todas as tentativas registradas para este livro
    let mut attempts_count = 0i64;
    let mut passed_attempts = 0i64;
    let mut no_hint_passed = 0i64;
    let mut hints_used_count = 0i64;
    let mut total_elapsed_ms = 0i64;
    let mut unseen_passed = 0i64;
    let mut passed_exercises: HashSet<String> = HashSet::new();
    let mut passed_units: HashSet<String> = HashSet::new();

    {
        let mut st = conn
            .prepare(
                "SELECT exercise_id, unit_id, passed, hints_used, elapsed_ms, is_unseen_transfer
                 FROM book_attempts WHERE book_id = ?1 ORDER BY id ASC",
            )
            .map_err(db_error)?;
        for row in st
            .query_map(params![book_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)? != 0,
                ))
            })
            .map_err(db_error)?
        {
            let (ex_id, u_id, passed, hints, elapsed, unseen) = row.map_err(db_error)?;
            attempts_count += 1;
            hints_used_count += hints.max(0);
            total_elapsed_ms += elapsed.max(0);
            if passed {
                passed_attempts += 1;
                passed_exercises.insert(ex_id);
                passed_units.insert(u_id);
                if hints <= 0 {
                    no_hint_passed += 1;
                    if unseen {
                        unseen_passed += 1;
                    }
                }
            }
        }
    }

    let exercises_completed = passed_exercises.len();
    let activities_completed_pct = if total_exercises > 0 {
        ((exercises_completed as f64 / total_exercises as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let accuracy_pct = if attempts_count > 0 {
        ((passed_attempts as f64 / attempts_count as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let avg_solve_ms = if attempts_count > 0 {
        total_elapsed_ms / attempts_count
    } else {
        0
    };
    let hint_independence_pct = if passed_attempts > 0 {
        ((no_hint_passed as f64 / passed_attempts as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    // Calcula conceitos dominados vs. deficientes cruzando unidades e tentativas
    let mut concept_stats: HashMap<String, (i64, i64, i64)> = HashMap::new(); // (attempts, no_hint_passes, fails)
    {
        let mut st = conn
            .prepare(
                "SELECT u.concepts_json, a.passed, a.hints_used
                 FROM book_attempts a
                 JOIN book_study_units u ON u.id = a.unit_id
                 WHERE a.book_id = ?1",
            )
            .map_err(db_error)?;
        for row in st
            .query_map(params![book_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)? != 0,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_error)?
        {
            let (c_json, passed, hints) = row.map_err(db_error)?;
            let concepts: Vec<String> = serde_json::from_str(&c_json).unwrap_or_default();
            for c in concepts {
                let entry = concept_stats.entry(c).or_insert((0, 0, 0));
                entry.0 += 1;
                if passed && hints <= 0 {
                    entry.1 += 1;
                } else if !passed {
                    entry.2 += 1;
                }
            }
        }
    }
    let mut mastered_concepts = Vec::new();
    let mut deficient_concepts = Vec::new();
    for (concept, (att, clean_pass, fails)) in &concept_stats {
        let rate = (*clean_pass as f64) / (*att as f64).max(1.0);
        if *clean_pass >= 1 && rate >= 0.75 && *fails == 0 {
            mastered_concepts.push(concept.clone());
        } else if *fails >= 1 || rate < 0.60 {
            deficient_concepts.push(concept.clone());
        }
    }
    mastered_concepts.sort();
    deficient_concepts.sort();

    // Retenção FSRS-5 e revisões vencidas
    let mut due_reviews_count = 0usize;
    let mut r_sum = 0.0f64;
    let mut r_cnt = 0usize;
    let mut stable_cards = 0usize;
    {
        let mut st = conn
            .prepare(
                "SELECT srs_stability, srs_reps, srs_due_at_ms, srs_last_review_ms
                 FROM book_review_schedule WHERE book_id = ?1",
            )
            .map_err(db_error)?;
        for row in st
            .query_map(params![book_id], |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            })
            .map_err(db_error)?
        {
            let (stab, reps, due_ms, last_rev) = row.map_err(db_error)?;
            if due_ms <= now {
                due_reviews_count += 1;
            }
            if reps > 0 && stab > 0.0 {
                let elapsed_days = last_rev
                    .map(|lr| ((now - lr).max(0) as f64) / 86_400_000.0)
                    .unwrap_or(0.0);
                r_sum += retrievability(elapsed_days, stab) * 100.0;
                r_cnt += 1;
                if reps >= 2 && stab >= 1.5 {
                    stable_cards += 1;
                }
            }
        }
    }
    let retention_pct = if r_cnt > 0 {
        (r_sum / r_cnt as f64).clamp(0.0, 100.0)
    } else {
        0.0
    };

    // Política rigorosa da Seção 8: LER TODAS AS PÁGINAS NUNCA CONCEDE DOMÍNIO!
    let mut blocking_reasons = Vec::new();
    let activities_ok =
        total_exercises > 0 && activities_completed_pct >= 80.0 && accuracy_pct >= 75.0;
    if !activities_ok {
        blocking_reasons.push(
            "Concluir ao menos 80% das atividades práticas do livro com precisão >= 75%.".into(),
        );
    }
    let hints_ok = passed_attempts >= 1 && hint_independence_pct >= 75.0;
    if !hints_ok {
        blocking_reasons
            .push("Resolver ao menos 75% das atividades aprovadas sem depender de dicas.".into());
    }
    let transfer_ok = unseen_passed >= 1;
    if !transfer_ok {
        blocking_reasons.push(
            "Aprovar ao menos 1 exercício inédito de transferência de conhecimento sem dicas."
                .into(),
        );
    }
    let retention_ok = stable_cards >= 1 && retention_pct >= 70.0;
    if !retention_ok {
        blocking_reasons.push(
            "Confirmar retenção espaçada FSRS-5 ativa (>= 2 recordações estáveis com retenção >= 70%)."
                .into(),
        );
    }

    let composite = 0.35 * activities_completed_pct
        + 0.20 * accuracy_pct
        + 0.20 * hint_independence_pct
        + 0.25 * (if transfer_ok { 50.0 } else { 0.0 } + 0.5 * retention_pct);

    let (mastery_status, demonstrated_mastery_pct) =
        if activities_ok && hints_ok && transfer_ok && retention_ok {
            ("mastered".to_owned(), round1(composite.max(85.0)))
        } else if activities_ok && hints_ok && (transfer_ok || retention_ok) {
            (
                "needs_transfer_or_retention".to_owned(),
                round1(composite.min(84.9)),
            )
        } else if attempts_count > 0 {
            ("practicing".to_owned(), round1(composite.min(74.9)))
        } else if !read_units.is_empty() {
            // Teto pedagógico intransponível de 15% quando há apenas leitura sem prática!
            ("reading".to_owned(), round1((read_pct * 0.15).min(15.0)))
        } else {
            ("not_started".to_owned(), 0.0)
        };

    let mut completed_unit_ids: Vec<String> = passed_units.into_iter().collect();
    completed_unit_ids.sort();

    conn.execute(
        "INSERT INTO book_progress (
            book_id, read_units_json, completed_unit_ids_json, read_pct,
            activities_completed_pct, demonstrated_mastery_pct, retention_pct,
            accuracy_pct, avg_solve_ms, total_study_time_sec, attempts_count,
            hints_used_count, mastered_concepts_json, deficient_concepts_json,
            mastery_status, last_mode, last_unit_id, last_position_id, last_ply,
            last_physical_pdf_page, last_printed_page, last_activity_at_ms
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
            ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22
         )
         ON CONFLICT(book_id) DO UPDATE SET
            completed_unit_ids_json = excluded.completed_unit_ids_json,
            read_pct = excluded.read_pct,
            activities_completed_pct = excluded.activities_completed_pct,
            demonstrated_mastery_pct = excluded.demonstrated_mastery_pct,
            retention_pct = excluded.retention_pct,
            accuracy_pct = excluded.accuracy_pct,
            avg_solve_ms = excluded.avg_solve_ms,
            attempts_count = excluded.attempts_count,
            hints_used_count = excluded.hints_used_count,
            mastered_concepts_json = excluded.mastered_concepts_json,
            deficient_concepts_json = excluded.deficient_concepts_json,
            mastery_status = excluded.mastery_status",
        params![
            book_id,
            serde_json::to_string(&read_units).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&completed_unit_ids).unwrap_or_else(|_| "[]".into()),
            round1(read_pct),
            round1(activities_completed_pct),
            demonstrated_mastery_pct,
            round1(retention_pct),
            round1(accuracy_pct),
            avg_solve_ms,
            total_study_time_sec,
            attempts_count,
            hints_used_count,
            serde_json::to_string(&mastered_concepts).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&deficient_concepts).unwrap_or_else(|_| "[]".into()),
            mastery_status,
            last_mode,
            last_unit_id,
            last_position_id,
            last_ply,
            last_physical_pdf_page,
            last_printed_page,
            last_activity_at_ms
        ],
    )
    .map_err(db_error)?;

    Ok(BookProgressView {
        book_id: book_id.to_owned(),
        read_units,
        completed_unit_ids,
        read_pct: round1(read_pct),
        activities_completed_pct: round1(activities_completed_pct),
        demonstrated_mastery_pct,
        retention_pct: round1(retention_pct),
        accuracy_pct: round1(accuracy_pct),
        avg_solve_ms,
        total_study_time_sec,
        exercises_completed,
        exercises_total: total_exercises,
        due_reviews_count,
        attempts_count,
        hints_used_count,
        mastered_concepts,
        deficient_concepts,
        mastery_status,
        blocking_mastery_reasons: blocking_reasons,
        last_mode,
        last_unit_id,
        last_position_id,
        last_ply,
        last_physical_pdf_page,
        last_printed_page,
        last_activity_at_ms,
    })
}

/// Avalia uma tentativa de atividade/exercício do livro aplicando critérios específicos
/// por tipo pedagógico e reagendando automaticamente via FSRS-5.
pub fn evaluate_and_record_book_attempt(
    conn: &Connection,
    req: SubmitBookAttemptRequest,
) -> AppResult<SubmitBookAttemptResult> {
    let now = now_ms();

    let (
        activity_type,
        criteria_json,
        expected_uci_json,
        alt_uci_json,
        refutation_san,
        sol_expl,
        is_unseen,
        pos_fen,
        concepts_json,
    ): (
        String,
        String,
        String,
        String,
        String,
        String,
        bool,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT e.activity_type, e.evaluation_criteria_json, e.expected_moves_uci_json,
                    e.accepted_alternatives_uci_json, e.refutation_line_san,
                    e.solution_explanation_original, e.is_unseen_transfer, p.original_fen,
                    u.concepts_json
             FROM book_exercises e
             JOIN book_positions p ON p.id = e.position_id
             JOIN book_study_units u ON u.id = e.unit_id
             WHERE e.id = ?1 AND e.book_id = ?2",
            params![req.exercise_id, req.book_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get::<_, i64>(6)? != 0,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .map_err(|_| {
            format!(
                "Exercício '{}' não encontrado no livro '{}'.",
                req.exercise_id, req.book_id
            )
        })?;

    let criteria: ExerciseEvaluationCriteria =
        serde_json::from_str(&criteria_json).unwrap_or_default();
    let expected_uci: Vec<String> = serde_json::from_str(&expected_uci_json).unwrap_or_default();
    let accepted_alt_uci: Vec<String> = serde_json::from_str(&alt_uci_json).unwrap_or_default();
    let concepts: Vec<String> = serde_json::from_str(&concepts_json).unwrap_or_default();
    let primary_concept = concepts.first().cloned().unwrap_or_default();

    if (criteria.disallow_hints || is_unseen) && req.hints_used > 0 {
        return Err(
            "Esta avaliação de domínio / exercício inédito de transferência não permite uso de dicas."
                .into(),
        );
    }

    let board: Board = pos_fen
        .trim()
        .parse()
        .map_err(|e| format!("FEN da posição inválida: {e}"))?;

    let mut normalized_move_uci = String::new();
    let mut normalized_line_san = String::new();

    let (passed, score_pct, verdict_code, verdict_label) = match criteria.mode.as_str() {
        "choice" => {
            let ok = req.submitted_choice.trim() == criteria.expected_choice.trim();
            if ok {
                (
                    true,
                    100.0,
                    "correct_comprehension".to_owned(),
                    "Compreensão conceitual verificada".to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "incorrect_comprehension".to_owned(),
                    "Conceito incorreto — revise a explicação da unidade".to_owned(),
                )
            }
        }
        "blind_line" => {
            let (uci_seq, san_seq) = parse_free_variation_line(&pos_fen, &req.submitted_line)?;
            normalized_line_san = san_seq.join(" ");
            normalized_move_uci = uci_seq.first().cloned().unwrap_or_default();
            let req_len = criteria.min_line_plies.max(1);
            let matches_expected = uci_seq.len() >= req_len
                && expected_uci
                    .iter()
                    .take(req_len)
                    .zip(uci_seq.iter().take(req_len))
                    .all(|(a, b)| a == b);
            if matches_expected {
                (
                    true,
                    100.0,
                    "blind_calculation_exact".to_owned(),
                    "Cálculo sem mover peças exato!".to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "blind_calculation_incomplete".to_owned(),
                    "Variante calculada diverge da sequência forçada".to_owned(),
                )
            }
        }
        "pattern_square_and_move" => {
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            let sq_ok = criteria.target_square.is_empty()
                || req
                    .submitted_target_square
                    .trim()
                    .eq_ignore_ascii_case(&criteria.target_square)
                || u.ends_with(&criteria.target_square.to_ascii_lowercase());
            let mv_ok =
                expected_uci.first().is_some_and(|exp| exp == &u) || accepted_alt_uci.contains(&u);
            if sq_ok && mv_ok {
                (
                    true,
                    100.0,
                    "pattern_recognized".to_owned(),
                    "Padrão e lance crítico reconhecidos!".to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "pattern_missed".to_owned(),
                    "Padrão tático não identificado corretamente".to_owned(),
                )
            }
        }
        "plan_and_move" => {
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            let plan_ok = req.submitted_choice.trim() == criteria.expected_choice.trim();
            let mv_ok =
                expected_uci.first().is_some_and(|exp| exp == &u) || accepted_alt_uci.contains(&u);
            if plan_ok && mv_ok {
                (
                    true,
                    100.0,
                    "strategic_plan_coherent".to_owned(),
                    "Plano estratégico e lance inicial coerentes!".to_owned(),
                )
            } else if plan_ok || mv_ok {
                (
                    false,
                    50.0,
                    "partial_plan_alignment".to_owned(),
                    "Parcial: alinhe simultaneamente o plano estratégico e o lance no tabuleiro"
                        .to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "plan_mismatch".to_owned(),
                    "Plano incompatível com as exigências da estrutura".to_owned(),
                )
            }
        }
        "threat_and_defense" => {
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            let choice_low = req.submitted_choice.to_ascii_lowercase();
            let exp_low = criteria.expected_choice.to_ascii_lowercase();
            let threat_ok = choice_low.contains(&exp_low) || choice_low.contains("qe1");
            let def_ok =
                expected_uci.first().is_some_and(|exp| exp == &u) || accepted_alt_uci.contains(&u);
            if threat_ok && def_ok {
                (
                    true,
                    100.0,
                    "threat_neutralized".to_owned(),
                    "Ameaça adversária identificada e neutralizada!".to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "threat_unaddressed".to_owned(),
                    "Ameaça concreta ou defesa profilática incorreta".to_owned(),
                )
            }
        }
        "verdict_and_move" | "unsound_verdict_and_refutation" => {
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            let verdict_src = if !req.submitted_verdict.trim().is_empty() {
                req.submitted_verdict.trim()
            } else {
                req.submitted_choice.trim()
            };
            let v_ok = verdict_src
                .to_ascii_lowercase()
                .starts_with(&criteria.expected_verdict.to_ascii_lowercase());
            let mv_ok =
                expected_uci.first().is_some_and(|exp| exp == &u) || accepted_alt_uci.contains(&u);
            if v_ok && mv_ok {
                (
                    true,
                    100.0,
                    if criteria.mode == "unsound_verdict_and_refutation" {
                        "unsound_sacrifice_refuted".to_owned()
                    } else {
                        "evaluation_verified".to_owned()
                    },
                    if criteria.mode == "unsound_verdict_and_refutation" {
                        "Sacrifício incorreto identificado e refutado no tabuleiro!".to_owned()
                    } else {
                        "Avaliação posicional e continuação corretas!".to_owned()
                    },
                )
            } else {
                (
                    false,
                    0.0,
                    "verdict_or_move_incorrect".to_owned(),
                    "Julgamento ou lance de comprovação incorreto".to_owned(),
                )
            }
        }
        "guess_master" => {
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            if expected_uci.first().is_some_and(|exp| exp == &u) {
                (
                    true,
                    100.0,
                    "master_played".to_owned(),
                    "Exato! Você encontrou o lance jogado pelo mestre!".to_owned(),
                )
            } else if accepted_alt_uci.contains(&u) {
                (
                    true,
                    90.0,
                    "equivalent_alternative".to_owned(),
                    "Alternativa equivalente sã (veja também a escolha histórica do mestre)"
                        .to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "inferior_choice".to_owned(),
                    "Lance inferior ao plano conduzido pelo mestre".to_owned(),
                )
            }
        }
        _ => {
            // "exact_or_alt_uci" (move_choice, winning_endgame_conversion, drawn_endgame_defense, engine_practice, mastery_assessment, unseen_transfer_exercise, content_review)
            let (u, _s) = parse_flexible_move_to_uci(&board, &req.submitted_move)?;
            normalized_move_uci = u.clone();
            if expected_uci.first().is_some_and(|exp| exp == &u) {
                (
                    true,
                    100.0,
                    "primary_solution".to_owned(),
                    "Solução principal exata!".to_owned(),
                )
            } else if accepted_alt_uci.contains(&u) {
                (
                    true,
                    95.0,
                    "accepted_alternative".to_owned(),
                    "Alternativa vencedora/defensiva aceita!".to_owned(),
                )
            } else {
                (
                    false,
                    0.0,
                    "incorrect_move".to_owned(),
                    "Lance não cumpre o objetivo técnico da posição".to_owned(),
                )
            }
        }
    };

    conn.execute(
        "INSERT INTO book_attempts (
            book_id, unit_id, exercise_id, study_mode, activity_type,
            submitted_move_uci, submitted_line_san, submitted_choice, submitted_reasoning,
            passed, score_pct, hints_used, elapsed_ms, is_unseen_transfer, feedback_verdict, attempted_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            req.book_id,
            req.unit_id,
            req.exercise_id,
            req.study_mode,
            activity_type,
            normalized_move_uci,
            normalized_line_san,
            req.submitted_choice,
            req.submitted_reasoning,
            i64::from(passed),
            score_pct,
            req.hints_used.max(0),
            req.elapsed_ms.max(0),
            i64::from(is_unseen),
            verdict_code,
            now
        ],
    )
    .map_err(db_error)?;

    // Atualiza ou cria agendamento FSRS-5 em `book_review_schedule`
    let existing_srs = conn
        .query_row(
            "SELECT srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses, srs_last_review_ms
             FROM book_review_schedule WHERE book_id = ?1 AND exercise_id = ?2",
            params![req.book_id, req.exercise_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    let (card_state, last_rev) = match existing_srs {
        Some((st, stab, diff, reps, lapses, lr)) => (
            FsrsCardState {
                state: SrsState::from_db(&st),
                stability: stab,
                difficulty: diff,
                reps: reps.max(0) as u32,
                lapses: lapses.max(0) as u32,
            },
            lr,
        ),
        None => (
            FsrsCardState {
                state: SrsState::New,
                stability: 0.0,
                difficulty: 5.0,
                reps: 0,
                lapses: 0,
            },
            None,
        ),
    };

    let elapsed_days = last_rev
        .map(|prev| ((now - prev).max(0) as f64) / 86_400_000.0)
        .unwrap_or(0.0);
    let rating = if !passed {
        FsrsRating::Again
    } else if req.hints_used > 0 {
        FsrsRating::Hard
    } else if is_unseen {
        FsrsRating::Easy
    } else {
        FsrsRating::Good
    };
    let srs_out = schedule_review(card_state, rating, elapsed_days, DEFAULT_DESIRED_RETENTION);
    let due_at_ms = now + (srs_out.scheduled_days * 86_400_000.0).round() as i64;
    let source_reason = if !passed {
        "previous_error"
    } else if req.hints_used > 0 {
        "unmastered_concept"
    } else {
        "forgotten_exercise"
    };

    conn.execute(
        "INSERT INTO book_review_schedule (
            id, book_id, unit_id, exercise_id, concept_tag, source_reason,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT(book_id, exercise_id) DO UPDATE SET
            source_reason = excluded.source_reason,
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
            format!("brs-{}-{}", req.book_id, req.exercise_id),
            req.book_id,
            req.unit_id,
            req.exercise_id,
            primary_concept,
            source_reason,
            srs_out.state.as_str(),
            srs_out.stability,
            srs_out.difficulty,
            srs_out.reps as i64,
            srs_out.lapses as i64,
            due_at_ms,
            now,
            srs_out.scheduled_days,
            FSRS_ALGO_VERSION,
            now
        ],
    )
    .map_err(db_error)?;

    // Atualiza timestamp de última atividade
    conn.execute(
        "UPDATE book_progress SET last_activity_at_ms = ?1, last_mode = ?2, last_unit_id = ?3 WHERE book_id = ?4",
        params![now, req.study_mode, req.unit_id, req.book_id],
    )
    .map_err(db_error)?;

    let updated_progress = recompute_and_persist_book_progress(conn, &req.book_id)?;

    Ok(SubmitBookAttemptResult {
        passed,
        score_pct,
        verdict_code,
        verdict_label,
        explanation_original: sol_expl,
        refutation_or_mainline_san: refutation_san,
        srs_state: srs_out.state.as_str().to_owned(),
        srs_stability: srs_out.stability,
        srs_scheduled_days: srs_out.scheduled_days,
        updated_progress,
    })
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
