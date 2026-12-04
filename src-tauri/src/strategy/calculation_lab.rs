use std::path::Path;

use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board,
};

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::{EngineSlot, Options, Score, SearchPriority, SearchRequest},
    persistence::settings as load_settings,
    AppResult,
};

use super::catalog_28::{
    eval_label_pt, find_calc_exercise, replay_pgn_prefix_to_board,
    STRATEGY_ENGINE_LIMITATIONS_POLICY,
};

pub struct ParsedProposedLine {
    pub moves_uci: Vec<String>,
    pub moves_san: Vec<String>,
    pub resulting_fen: String,
}

/// Faz o parsing flexível de uma variante proposta pelo usuário (aceitando SAN ou UCI,
/// com ou sem números de lance como `1. Bd2 Bxd2+ 2. Nxd2` ou `c1d2 b4d2 b1d2`),
/// validando estritamente a legalidade de cada lance em `cozy-chess`.
pub fn parse_user_proposed_variation(
    start_board: &Board,
    raw_line: &str,
) -> AppResult<ParsedProposedLine> {
    let cleaned = raw_line
        .replace(['\r', '\n', '\t', ','], " ")
        .trim()
        .to_owned();
    if cleaned.is_empty() {
        return Err(
            "Informe pelo menos um lance na variante proposta (ex.: Bd2 Bxd2+ ou c1d2).".into(),
        );
    }

    let mut tokens: Vec<String> = Vec::new();
    for raw_tok in cleaned.split_whitespace() {
        // Ignora marcadores de resultado e números puros como "1." ou "12..."
        if matches!(raw_tok, "1-0" | "0-1" | "1/2-1/2" | "*") {
            continue;
        }
        let stripped = raw_tok
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
            .trim_end_matches(['!', '?']);
        if stripped.is_empty() {
            continue;
        }
        tokens.push(stripped.to_owned());
    }

    if tokens.is_empty() {
        return Err("Nenhum lance reconhecido na variante informada.".into());
    }
    if tokens.len() > 24 {
        return Err("A variante proposta deve conter no máximo 24 meios-lances.".into());
    }

    let mut board = start_board.clone();
    let mut moves_uci = Vec::with_capacity(tokens.len());
    let mut moves_san = Vec::with_capacity(tokens.len());

    for (idx, tok) in tokens.iter().enumerate() {
        let mv = parse_san_move(&board, tok)
            .or_else(|_| parse_uci_move(&board, &tok.to_ascii_lowercase()))
            .map_err(|_| {
                format!(
                    "Lance '{}' (passo {}) inválido ou ilegal nesta posição segundo cozy-chess.",
                    tok,
                    idx + 1
                )
            })?;
        if !board.is_legal(mv) {
            return Err(format!(
                "O lance '{}' (passo {}) não é legal nesta posição.",
                tok,
                idx + 1
            ));
        }
        moves_san.push(move_to_san(&board, mv));
        moves_uci.push(move_to_standard_uci(&board, mv));
        board.play_unchecked(mv);
    }

    Ok(ParsedProposedLine {
        moves_uci,
        moves_san,
        resulting_fen: board.to_string(),
    })
}

fn eval_direction_matches(user_eval: &str, expected_eval: &str) -> bool {
    if user_eval == expected_eval {
        return true;
    }
    matches!(
        (user_eval, expected_eval),
        ("white_winning", "white_better")
            | ("white_better", "white_winning")
            | ("black_winning", "black_better")
            | ("black_better", "black_winning")
    )
}

pub struct CalcAssessmentOutcome {
    pub concept_slug: String,
    pub category: String,
    pub accepted_defensible: bool,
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
}

/// Avalia uma variante livre proposta pelo usuário + avaliação posicional registrada,
/// SEM limitar o cálculo à reprodução de uma única PV da engine: aceita planos primários,
/// alternativas defensáveis e escolhas práticas válidas, usando Stockfish opcional para
/// auditar consequências de variantes livres e declarando limitações da engine.
pub fn assess_calculation_proposal(
    db_path: &Path,
    engine_slot: &EngineSlot,
    exercise_id: &str,
    proposed_line: &str,
    user_eval: &str,
    user_reasoning: &str,
) -> AppResult<CalcAssessmentOutcome> {
    let spec = find_calc_exercise(exercise_id)
        .ok_or_else(|| format!("Exercício de cálculo não encontrado: '{exercise_id}'."))?;
    let norm_eval = user_eval.trim().to_ascii_lowercase();
    if !matches!(
        norm_eval.as_str(),
        "white_winning" | "white_better" | "equal_dynamic" | "black_better" | "black_winning"
    ) {
        return Err(
            "Avaliação posicional inválida (use white_winning, white_better, equal_dynamic, black_better ou black_winning)."
                .into(),
        );
    }

    let (start_board, start_fen) = replay_pgn_prefix_to_board(spec.pgn_prefix)?;
    let parsed = parse_user_proposed_variation(&start_board, proposed_line)?;
    let first_uci = parsed.moves_uci[0].as_str();
    let eval_matches = eval_direction_matches(&norm_eval, spec.expected_eval);
    let expected_eval_label = eval_label_pt(spec.expected_eval).to_owned();

    let is_primary = spec
        .primary_line_uci
        .first()
        .is_some_and(|u| u.eq_ignore_ascii_case(first_uci));
    let is_defensible = spec
        .defensible_first_ucis
        .iter()
        .any(|u| u.eq_ignore_ascii_case(first_uci));
    let is_practical = spec
        .practical_first_ucis
        .iter()
        .any(|u| u.eq_ignore_ascii_case(first_uci));

    let mut validation_source = "curated_verified".to_owned();
    let mut engine_note =
        "Variante legal verificada via cozy-chess; sem dependência de reprodução literal de uma única PV.".to_owned();

    let (verdict, verdict_label, accepted) = if is_primary {
        (
            "primary_plan".to_owned(),
            "Plano principal".to_owned(),
            true,
        )
    } else if is_defensible {
        (
            "defensible_alternative".to_owned(),
            "Alternativa defensável aceita".to_owned(),
            true,
        )
    } else if is_practical {
        (
            "practical_acceptable".to_owned(),
            "Decisão prática aceitável".to_owned(),
            true,
        )
    } else {
        // Variante livre fora das listas pré-curadas: se Stockfish estiver configurado, audita as consequências reais!
        let mut engine_verdict: Option<(String, String, bool, String)> = None;
        if let Ok(settings) = load_settings(db_path) {
            if let Some(exec) = settings
                .engine_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let opts = Options {
                    depth: 13,
                    time_ms: 900,
                    nodes: Some(150_000),
                    multi_pv: 1,
                    threads: settings.analysis_threads.clamp(1, 2),
                    hash_mb: settings.analysis_hash_mb.clamp(16, 128),
                };
                if let (Ok(base_eval), Ok(after_eval)) = (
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
                        fen: parsed.resulting_fen.clone(),
                        history: None,
                        options: opts,
                        priority: SearchPriority::Interactive,
                        new_game: true,
                        external_cancel: None,
                        on_event: None,
                    }),
                ) {
                    if let (Some(b_line), Some(a_line)) =
                        (base_eval.lines.first(), after_eval.lines.first())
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
                        let base_cp = to_cp(b_line.score);
                        // Se a variante tiver número ímpar de meios-lances, inverte perspectiva do score final
                        let raw_after = to_cp(a_line.score);
                        let after_cp = if parsed.moves_uci.len() % 2 == 1 {
                            -raw_after
                        } else {
                            raw_after
                        };
                        let drop = base_cp - after_cp;
                        validation_source = "stockfish_consequence_check".to_owned();
                        let note = format!(
                            "Auditoria de consequências em {} (prof. {}): variação estimada de {:+.2} peões (sem invenção de plano fictício).",
                            after_eval.engine,
                            a_line.depth,
                            f64::from(after_cp - base_cp) / 100.0
                        );
                        if drop <= 45 {
                            engine_verdict = Some((
                                "defensible_alternative".into(),
                                "Alternativa defensável (confirmada pela engine)".into(),
                                true,
                                note,
                            ));
                        } else if drop <= 110 {
                            engine_verdict = Some((
                                "practical_acceptable".into(),
                                "Decisão prática aceitável".into(),
                                true,
                                note,
                            ));
                        } else {
                            engine_verdict = Some((
                                "objective_error".into(),
                                "Erro objetivo nas consequências".into(),
                                false,
                                note,
                            ));
                        }
                    }
                }
            }
        }

        if let Some((v, lbl, ok, note)) = engine_verdict {
            engine_note = note;
            (v, lbl, ok)
        } else {
            validation_source = "offline_curated_only".to_owned();
            engine_note = "Sem Stockfish configurado para auditar variantes livres adicionais; apenas os planos curados verificados foram comparados.".to_owned();
            (
                "objective_error".to_owned(),
                "Fora das alternativas curadas verificadas".to_owned(),
                false,
            )
        }
    };

    let reasoning_ack = if user_reasoning.trim().is_empty() {
        ""
    } else {
        " Seu raciocínio posicional foi registrado no histórico de cálculo."
    };
    let eval_ack = if eval_matches {
        format!(" Sua avaliação ('{}') está coerente com o diagnóstico esperado ({expected_eval_label}).", eval_label_pt(&norm_eval))
    } else {
        format!(
            " Revise sua avaliação posicional: você registrou '{}', enquanto a referência aponta '{}'.",
            eval_label_pt(&norm_eval),
            expected_eval_label
        )
    };

    let feedback = format!(
        "{verdict_label} — Variante validada: {}. {}{eval_ack}{reasoning_ack}",
        parsed.moves_san.join(" "),
        spec.strategic_explanation
    );

    Ok(CalcAssessmentOutcome {
        concept_slug: spec.concept_slug.to_owned(),
        category: spec.category.to_owned(),
        accepted_defensible: accepted,
        verdict,
        verdict_label,
        proposed_line_san: parsed.moves_san,
        proposed_line_uci: parsed.moves_uci,
        resulting_fen: parsed.resulting_fen,
        user_eval_matches_direction: eval_matches,
        expected_eval_label,
        validation_source,
        engine_note,
        engine_limitation_note: format!(
            "{} {}",
            spec.engine_limitation_note, STRATEGY_ENGINE_LIMITATIONS_POLICY
        ),
        feedback,
    })
}
