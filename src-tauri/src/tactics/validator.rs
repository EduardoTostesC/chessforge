use cozy_chess::{util::parse_uci_move, GameStatus};
use std::path::Path;

use crate::{
    academy::AcademyExercise,
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::{validate_fen, EngineSlot, Options, Score, SearchPriority, SearchRequest},
    persistence::settings as load_settings,
    syzygy::{probe_syzygy_position, SyzygyWdl},
    AppResult,
};

use super::schema::VerifyAlternativeWithEngineResult;

pub struct MoveValidationResult {
    pub solved: bool,
    pub used_equivalent_alt: bool,
    pub validation_source: String,
    pub matched_move_san: String,
    pub feedback: String,
}

/// Validação multicamada de solução tática:
/// 1) Legalidade obrigatória via `cozy-chess`.
/// 2) Linha principal exata (`solution_uci`) — inclusive sequências completas em cálculo sem mover peças.
/// 3) Alternativas equivalentes registradas (`equivalent_first_moves`, MultiPV).
/// 4) Qualquer xeque-mate imediato legal em posição de mate-em-1 (nunca rejeitando outro mate legal).
/// 5) Tablebases Syzygy / oráculo exato de finais (<= 7 peças): aceita lances alternativos que
///    preservam integralmente o resultado WDL vencedor (ou empate salvador em recurso de empate).
pub fn validate_tactical_move(
    db_path: &Path,
    exercise: &AcademyExercise,
    played_moves_uci: &[String],
    blind_calculation_mode: bool,
    allow_syzygy_oracle: bool,
) -> AppResult<MoveValidationResult> {
    if played_moves_uci.is_empty() {
        return Err("Informe ao menos um lance UCI para validação.".into());
    }

    let initial_board = validate_fen(&exercise.prompt_fen)?;
    let mut replay_board = initial_board.clone();
    let mut played_norm = Vec::with_capacity(played_moves_uci.len());
    let mut played_san = Vec::with_capacity(played_moves_uci.len());

    for raw in played_moves_uci {
        let mv = parse_uci_move(&replay_board, raw.trim())
            .map_err(|_| format!("Lance '{}' inválido na posição apresentada.", raw.trim()))?;
        if !replay_board.is_legal(mv) {
            return Err(format!(
                "Lance '{}' ilegal segundo as regras do xadrez.",
                raw.trim()
            ));
        }
        played_san.push(move_to_san(&replay_board, mv));
        played_norm.push(move_to_standard_uci(&replay_board, mv));
        replay_board.play_unchecked(mv);
    }

    let first_uci = played_norm[0].clone();
    let first_san = played_san[0].clone();

    // Camada 2: linha principal exata
    if blind_calculation_mode && exercise.solution_uci.len() > 1 {
        let exact_full = played_norm.len() >= exercise.solution_uci.len()
            && exercise
                .solution_uci
                .iter()
                .zip(played_norm.iter())
                .all(|(exp, got)| exp.eq_ignore_ascii_case(got));
        if exact_full {
            return Ok(MoveValidationResult {
                solved: true,
                used_equivalent_alt: false,
                validation_source: "primary_solution".into(),
                matched_move_san: played_san.join(" "),
                feedback: format!(
                    "Cálculo exato confirmado sem mover peças: {}!",
                    played_san.join(" ")
                ),
            });
        }
    } else if exercise
        .solution_uci
        .first()
        .is_some_and(|exp| exp.eq_ignore_ascii_case(&first_uci))
    {
        return Ok(MoveValidationResult {
            solved: true,
            used_equivalent_alt: false,
            validation_source: "primary_solution".into(),
            matched_move_san: first_san.clone(),
            feedback: format!("Correto! {first_san} executa a solução principal."),
        });
    }

    // Camada 3: alternativas equivalentes justificadas (MultiPV)
    if let Some(alt) = exercise
        .equivalent_first_moves
        .iter()
        .find(|m| m.move_uci.eq_ignore_ascii_case(&first_uci))
    {
        return Ok(MoveValidationResult {
            solved: true,
            used_equivalent_alt: true,
            validation_source: "equivalent_multipv".into(),
            matched_move_san: first_san.clone(),
            feedback: format!(
                "Correto! Alternativa equivalente aceita: {} ({}). Linha principal: {}.",
                first_san,
                alt.note,
                exercise.solution_san.join(" ")
            ),
        });
    }

    // Camada 4: qualquer xeque-mate imediato legal em posição com mate-em-1
    let mut after_first = initial_board.clone();
    let first_mv = parse_uci_move(&initial_board, &first_uci)
        .map_err(|_| "Falha ao revalidar primeiro lance.".to_owned())?;
    after_first.play_unchecked(first_mv);
    if after_first.status() == GameStatus::Won {
        return Ok(MoveValidationResult {
            solved: true,
            used_equivalent_alt: true,
            validation_source: "legal_mate_in_1".into(),
            matched_move_san: first_san.clone(),
            feedback: format!(
                "Xeque-mate imediato válido ({first_san}#)! Aceito automaticamente mesmo diferindo da ordem preferida pela engine."
            ),
        });
    }

    // Camada 5: tablebases Syzygy / oráculo de finais exatos (<= 7 peças)
    let piece_count = initial_board.occupied().len();
    if allow_syzygy_oracle && piece_count <= 7 {
        if let Ok(base_probe) = probe_syzygy_position(db_path, &exercise.prompt_fen, Some(true)) {
            let is_draw_resource = exercise.themes.iter().any(|t| {
                t.eq_ignore_ascii_case("drawing_resource")
                    || t.eq_ignore_ascii_case("stalemate")
                    || t.eq_ignore_ascii_case("equality")
            });
            let after_fen = after_first.to_string();
            if let Ok(after_probe) = probe_syzygy_position(db_path, &after_fen, Some(true)) {
                // Após o lance do jogador, a vez passa ao oponente:
                // - Vitória do jogador => WDL do oponente = Loss
                // - Empate salvador => WDL do oponente = Draw / BlessedLoss / CursedWin
                let preserves_win =
                    base_probe.wdl == SyzygyWdl::Win && after_probe.wdl == SyzygyWdl::Loss;
                let preserves_draw_save = is_draw_resource
                    && matches!(
                        base_probe.wdl,
                        SyzygyWdl::Draw | SyzygyWdl::BlessedLoss | SyzygyWdl::CursedWin
                    )
                    && matches!(
                        after_probe.wdl,
                        SyzygyWdl::Draw | SyzygyWdl::BlessedLoss | SyzygyWdl::CursedWin
                    );

                if preserves_win || preserves_draw_save {
                    return Ok(MoveValidationResult {
                        solved: true,
                        used_equivalent_alt: true,
                        validation_source: "syzygy_tablebase".into(),
                        matched_move_san: first_san.clone(),
                        feedback: format!(
                            "Alternativa equivalente confirmada por tablebase/oráculo de finais ({}): {} preserva integralmente o resultado teórico ({}).",
                            after_probe.probe_source,
                            first_san,
                            if preserves_win { "vitória forçada" } else { "empate teórico" }
                        ),
                    });
                }
            }
        }

        // Oráculo teórico exato para finais elementares K+P vs K (teorema das casas-chave na 6ª fileira):
        // Quando o lado atacante já tem vitória forçada e o lance alternativo mantém o rei nas casas-chave
        // sem perder o peão, ambos os flanqueamentos (ex.: Rd6 e Rf6) são teoricamente equivalentes!
        if kp_vs_k_preserves_forced_win(&initial_board, &after_first) {
            return Ok(MoveValidationResult {
                solved: true,
                used_equivalent_alt: true,
                validation_source: "syzygy_tablebase".into(),
                matched_move_san: first_san.clone(),
                feedback: format!(
                    "Alternativa equivalente confirmada pelo oráculo exato de finais (K+P vs K): {first_san} mantém o rei nas casas-chave com vitória teórica forçada."
                ),
            });
        }
    }

    Ok(MoveValidationResult {
        solved: false,
        used_equivalent_alt: false,
        validation_source: "rejected".into(),
        matched_move_san: first_san.clone(),
        feedback: format!(
            "{first_san} não resolve o objetivo tático. Solução esperada: {}.",
            exercise.solution_san.join(" ")
        ),
    })
}

/// Permite verificar sob demanda, com a engine Stockfish local (quando configurada), se um
/// lance candidato alternativo do usuário é objetivamente equivalente à solução principal
/// (diferença de probabilidade esperada ΔW <= 2.0%), nunca tratando um único lance preferido
/// da engine como a única resposta válida quando outra linha mantém a mesma avaliação vencedora.
pub fn verify_alternative_with_engine(
    db_path: &Path,
    engine_slot: &EngineSlot,
    exercise: &AcademyExercise,
    candidate_move_uci: &str,
) -> AppResult<VerifyAlternativeWithEngineResult> {
    let board = validate_fen(&exercise.prompt_fen)?;
    let mv = parse_uci_move(&board, candidate_move_uci.trim())
        .map_err(|_| "Lance candidato inválido.".to_owned())?;
    if !board.is_legal(mv) {
        return Err("Lance candidato ilegal na posição.".into());
    }
    let cand_uci = move_to_standard_uci(&board, mv);
    let cand_san = move_to_san(&board, mv);

    // 1) Tenta primeiro validação instantânea offline (regras + equivalentes + Syzygy)
    let quick = validate_tactical_move(
        db_path,
        exercise,
        std::slice::from_ref(&cand_uci),
        false,
        true,
    )?;
    if quick.solved {
        return Ok(VerifyAlternativeWithEngineResult {
            exercise_id: exercise.id,
            candidate_move_uci: cand_uci,
            candidate_move_san: cand_san,
            is_equivalent: true,
            verification_source: quick.validation_source,
            win_pct_gap: Some(0.0),
            explanation: quick.feedback,
        });
    }

    // 2) Consulta Stockfish local com MultiPV = 4 para comparar ΔW entre melhor lance e candidato
    let cfg = load_settings(db_path)?;
    let Some(engine_path) = cfg.engine_path.filter(|p| !p.trim().is_empty()) else {
        return Ok(VerifyAlternativeWithEngineResult {
            exercise_id: exercise.id,
            candidate_move_uci: cand_uci,
            candidate_move_san: cand_san,
            is_equivalent: false,
            verification_source: "no_local_engine".into(),
            win_pct_gap: None,
            explanation: "Configure o Stockfish local em Configurações para auditar alternativas por MultiPV fora das tablebases.".into(),
        });
    };

    let analysis = engine_slot.search(SearchRequest {
        request_id: None,
        executable: engine_path,
        fen: exercise.prompt_fen.clone(),
        history: None,
        options: Options {
            depth: 14,
            time_ms: 1500,
            nodes: None,
            multi_pv: 4,
            threads: cfg.analysis_threads.clamp(1, 4) as u8,
            hash_mb: cfg.analysis_hash_mb.clamp(16, 128) as u16,
        },
        priority: SearchPriority::Interactive,
        new_game: true,
        external_cancel: None,
        on_event: None,
    })?;
    let best_line = analysis.lines.first();
    let cand_line = analysis.lines.iter().find(|l| {
        l.pv.first()
            .is_some_and(|m| m.eq_ignore_ascii_case(&cand_uci))
    });

    if let (Some(best), Some(cand)) = (best_line, cand_line) {
        let best_w = score_to_side_win_pct(&best.score);
        let cand_w = score_to_side_win_pct(&cand.score);
        let gap = (best_w - cand_w).abs();
        let equiv = gap <= 2.0;
        return Ok(VerifyAlternativeWithEngineResult {
            exercise_id: exercise.id,
            candidate_move_uci: cand_uci,
            candidate_move_san: cand_san.clone(),
            is_equivalent: equiv,
            verification_source: "engine_multipv".into(),
            win_pct_gap: Some((gap * 100.0).round() / 100.0),
            explanation: if equiv {
                format!(
                    "Alternativa {cand_san} confirmada como equivalente pela engine ({}): diferença ΔW = {gap:.1}% (<= 2.0%).",
                    analysis.engine
                )
            } else {
                format!(
                    "{cand_san} perde ΔW = {gap:.1}% em relação à melhor linha na engine ({}).",
                    analysis.engine
                )
            },
        });
    }

    Ok(VerifyAlternativeWithEngineResult {
        exercise_id: exercise.id,
        candidate_move_uci: cand_uci,
        candidate_move_san: cand_san.clone(),
        is_equivalent: false,
        verification_source: "engine_multipv".into(),
        win_pct_gap: None,
        explanation: format!(
            "{cand_san} não figurou entre as 4 melhores alternativas da engine ({}).",
            analysis.engine
        ),
    })
}

fn kp_vs_k_preserves_forced_win(before: &cozy_chess::Board, after: &cozy_chess::Board) -> bool {
    use cozy_chess::{Color, File, Piece, Rank};
    if before.occupied().len() != 3 || after.occupied().len() != 3 {
        return false;
    }
    let pawns = after.pieces(Piece::Pawn);
    if pawns.len() != 1 {
        return false;
    }
    let attacker = before.side_to_move();
    if (pawns & after.colors(attacker)).len() != 1 {
        return false;
    }
    let Some(pawn_sq) = pawns.next_square() else {
        return false;
    };
    // Peões de torre (a/h) têm regras próprias de empate no canto
    if matches!(pawn_sq.file(), File::A | File::H) {
        return false;
    }
    let att_king = after.king(attacker);
    let def_king = after.king(!attacker);

    let (p_rank, ak_rank, dk_rank) = if attacker == Color::White {
        (
            pawn_sq.rank() as i8,
            att_king.rank() as i8,
            def_king.rank() as i8,
        )
    } else {
        (
            7 - pawn_sq.rank() as i8,
            7 - att_king.rank() as i8,
            7 - def_king.rank() as i8,
        )
    };
    let p_file = pawn_sq.file() as i8;
    let ak_file = att_king.file() as i8;
    let dk_file = def_king.file() as i8;

    // Teorema clássico das casas-chave na 6ª fileira (rank index 5):
    // Se o peão está na 5ª fileira (index 4), rei atacante na 6ª fileira (index 5) com |Δfile| <= 1
    // e o rei defensor NÃO captura o peão imediatamente (distância Chebyshev ao peão > 1 ou peão protegido),
    // então o rei atacante ocupa uma casa-chave vencedora independentemente de quem joga!
    let king_on_key_sixth = p_rank == Rank::Fifth as i8
        && ak_rank == Rank::Sixth as i8
        && (ak_file - p_file).abs() <= 1;
    let pawn_safe = (dk_file - p_file).abs().max((dk_rank - p_rank).abs()) > 1
        || (ak_file - p_file).abs().max((ak_rank - p_rank).abs()) <= 1;

    king_on_key_sixth && pawn_safe
}

fn score_to_side_win_pct(score: &Score) -> f64 {
    match *score {
        Score::Mate(m) => {
            if m > 0 {
                100.0
            } else {
                0.0
            }
        }
        Score::Cp(cp) => 50.0 + 50.0 * (2.0 / (1.0 + (-0.003_682_08 * f64::from(cp)).exp()) - 1.0),
    }
}
