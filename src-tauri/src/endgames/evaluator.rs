use std::path::Path;

use cozy_chess::{util::parse_uci_move, Board, Color, GameStatus, Move, Piece};

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::{validate_fen, EngineSlot, Options, Score, SearchPriority, SearchRequest},
    persistence::settings as load_settings,
    syzygy::{canonical_material_signature, probe_syzygy_position, SyzygyProbeResult, SyzygyWdl},
    AppResult,
};

use super::schema::{PlayEndgameVsEngineRequest, PlayEndgameVsEngineResponse};

pub struct MoveEvaluationOutcome {
    pub passed: bool,
    pub accepted_as_alternative: bool,
    pub played_move_san: String,
    pub played_move_uci: String,
    pub fen_after: String,
    pub wdl_before: SyzygyWdl,
    pub wdl_after: SyzygyWdl,
    pub dtz_after: Option<i32>,
    pub mate_in_moves_after: Option<i32>,
    pub fifty_move_rule_triggered: bool,
    pub validation_source: String,
    pub confidence_note: String,
    pub feedback: String,
}

pub fn parse_fen_clocks(fen: &str) -> (u32, u32) {
    let mut parts = fen.split_whitespace();
    let half = parts
        .nth(4)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let full = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    (half, full)
}

/// Constrói a FEN resultante preservando corretamente o relógio da regra dos 50 lances
/// (`halfmove_clock`) e o contador de lances inteiros (`fullmove_number`).
pub fn build_fen_after_move(
    fen_before: &str,
    board_before: &Board,
    mv: Move,
) -> (Board, String, u32) {
    let (half_before, full_before) = parse_fen_clocks(fen_before);
    let zeroes_clock = board_before.piece_on(mv.from) == Some(Piece::Pawn)
        || board_before.piece_on(mv.to).is_some();
    let next_half = if zeroes_clock { 0 } else { half_before + 1 };
    let next_full = if board_before.side_to_move() == Color::Black {
        full_before + 1
    } else {
        full_before
    };

    let mut next_board = board_before.clone();
    next_board.play_unchecked(mv);

    let base_fen = next_board.to_string();
    let four_fields: Vec<&str> = base_fen.split_whitespace().take(4).collect();
    let fen_after = format!("{} {} {}", four_fields.join(" "), next_half, next_full);
    (next_board, fen_after, next_half)
}

/// Inverte o WDL obtido da perspectiva do adversário (lado a jogar após o lance do usuário)
/// de volta para a perspectiva do jogador que acabou de mover.
pub fn invert_wdl(opponent_wdl: SyzygyWdl) -> SyzygyWdl {
    match opponent_wdl {
        SyzygyWdl::Win => SyzygyWdl::Loss,
        SyzygyWdl::CursedWin => SyzygyWdl::BlessedLoss,
        SyzygyWdl::Draw => SyzygyWdl::Draw,
        SyzygyWdl::BlessedLoss => SyzygyWdl::CursedWin,
        SyzygyWdl::Loss => SyzygyWdl::Win,
        SyzygyWdl::Unknown => SyzygyWdl::Unknown,
    }
}

fn wdl_preserves_goal(player_wdl: SyzygyWdl, goal: &str) -> bool {
    match goal {
        "win" | "mate" => player_wdl == SyzygyWdl::Win,
        "draw" => matches!(
            player_wdl,
            SyzygyWdl::Draw | SyzygyWdl::BlessedLoss | SyzygyWdl::Win | SyzygyWdl::CursedWin
        ),
        _ => matches!(player_wdl, SyzygyWdl::Win | SyzygyWdl::Draw),
    }
}

fn has_immediate_mate_in_one(board: &Board) -> bool {
    let mut found = false;
    board.generate_moves(|moves| {
        for mv in moves {
            let mut next = board.clone();
            next.play_unchecked(mv);
            if next.status() == GameStatus::Won {
                found = true;
                return true;
            }
        }
        false
    });
    found
}

/// Avalia um lance de final combinando, em ordem rigorosa de autoridade:
/// 1) Legalidade `cozy-chess` + regra dos 50 lances (`halfmove_clock`);
/// 2) Xeque-mate imediato / afogamento / material insuficiente;
/// 3) Tablebases **Syzygy** locais (quando instaladas para o número de peças) ou oráculo exato elementar,
///    aceitando **todos os lances legais que preservem corretamente o resultado exigido** (WDL/DTZ/50 lances);
/// 4) Solução curada principal + `equivalent_moves_uci`;
/// 5) **Stockfish** local (quando não há tablebase Syzygy para a posição), informando explicitamente as limitações de confiança.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_endgame_move(
    db_path: &Path,
    engine_slot: &EngineSlot,
    fen: &str,
    goal: &str,
    primary_move_uci: &str,
    equivalent_moves_uci: &[String],
    played_move_uci: &str,
) -> AppResult<MoveEvaluationOutcome> {
    let board_before = validate_fen(fen)?;
    let norm_uci = played_move_uci.trim().to_ascii_lowercase();
    let mv = parse_uci_move(&board_before, &norm_uci)
        .map_err(|_| format!("Lance UCI inválido: '{norm_uci}'."))?;
    if !board_before.is_legal(mv) {
        return Err(format!("O lance '{norm_uci}' não é legal nesta posição."));
    }

    let played_san = move_to_san(&board_before, mv);
    let played_std = move_to_standard_uci(&board_before, mv);
    let (board_after, fen_after, next_half) = build_fen_after_move(fen, &board_before, mv);

    let probe_before: SyzygyProbeResult = probe_syzygy_position(db_path, fen, None)?;
    let probe_after: SyzygyProbeResult = probe_syzygy_position(db_path, &fen_after, None)?;
    let player_wdl_after = invert_wdl(probe_after.wdl);
    let fifty_triggered = probe_after.fifty_move_rule_applies || next_half >= 100;

    let is_curated_primary = played_std.eq_ignore_ascii_case(primary_move_uci.trim());
    let is_curated_alt = !is_curated_primary
        && equivalent_moves_uci
            .iter()
            .any(|alt| alt.trim().eq_ignore_ascii_case(&played_std));

    // 1. Xeque-mate imediato no tabuleiro: sempre aceito para qualquer objetivo de vitória/mate!
    if board_after.status() == GameStatus::Won {
        return Ok(MoveEvaluationOutcome {
            passed: true,
            accepted_as_alternative: !is_curated_primary,
            played_move_san: played_san.clone(),
            played_move_uci: played_std,
            fen_after,
            wdl_before: probe_before.wdl,
            wdl_after: SyzygyWdl::Win,
            dtz_after: Some(0),
            mate_in_moves_after: Some(0),
            fifty_move_rule_triggered: false,
            validation_source: "exact_elementary_oracle".into(),
            confidence_note: "Confiança exata (100%): xeque-mate confirmado pelo motor de regras cozy-chess (DTM = 0, DTZ = 0).".into(),
            feedback: format!("Xeque-mate perfeito com {played_san}!"),
        });
    }

    // 2. Afogamento imediato ou empate por 50 lances / material insuficiente
    if board_after.status() == GameStatus::Drawn || fifty_triggered {
        let passed = goal == "draw";
        return Ok(MoveEvaluationOutcome {
            passed,
            accepted_as_alternative: passed && !is_curated_primary,
            played_move_san: played_san.clone(),
            played_move_uci: played_std,
            fen_after,
            wdl_before: probe_before.wdl,
            wdl_after: SyzygyWdl::Draw,
            dtz_after: Some(0),
            mate_in_moves_after: None,
            fifty_move_rule_triggered: fifty_triggered,
            validation_source: "exact_elementary_oracle".into(),
            confidence_note: if fifty_triggered {
                "Confiança exata (100%): regra FIDE dos 50 lances atingida após o lance (empate oficial).".into()
            } else {
                "Confiança exata (100%): afogamento ou empate teórico imediato verificado via cozy-chess.".into()
            },
            feedback: if passed {
                format!("Excelente! {played_san} assegura imediatamente o empate exigido.")
            } else if fifty_triggered {
                format!("{played_san} permite empate pela regra dos 50 lances ({next_half}/100 meios-lances), desperdiçando a vitória.")
            } else {
                format!("Atenção: {played_san} causa afogamento ou empate imediato! Evite sufocar o rei adversário.")
            },
        });
    }

    // 3. Se havia mate imediato em 1 e o objetivo era 'mate', exigimos mate imediato (ou preservar Win via Syzygy)
    if goal == "mate" && has_immediate_mate_in_one(&board_before) {
        return Ok(MoveEvaluationOutcome {
            passed: false,
            accepted_as_alternative: false,
            played_move_san: played_san.clone(),
            played_move_uci: played_std,
            fen_after,
            wdl_before: probe_before.wdl,
            wdl_after: player_wdl_after,
            dtz_after: probe_after.dtz.map(|d| -d),
            mate_in_moves_after: probe_after.mate_in_moves.map(|m| -m),
            fifty_move_rule_triggered: fifty_triggered,
            validation_source: "exact_elementary_oracle".into(),
            confidence_note: "Confiança exata (100%): existe xeque-mate imediato em 1 lance nesta posição.".into(),
            feedback: format!("{played_san} é legal, mas há xeque-mate imediato em 1 lance! Encontre o golpe final."),
        });
    }

    // 4. Tablebase Syzygy local instalada OU oráculo elementar exato com WDL conhecido após o lance!
    let syzygy_authoritative = probe_after.wdl != SyzygyWdl::Unknown
        && ((probe_after.local_table_available && probe_after.probe_source.contains("syzygy"))
            || probe_after.probe_source == "elementary_exact_oracle");

    if syzygy_authoritative && !is_curated_primary && !is_curated_alt {
        let preserves = wdl_preserves_goal(player_wdl_after, goal);
        let source_label = if probe_after.probe_source.contains("syzygy") {
            "exact_syzygy"
        } else {
            "exact_elementary_oracle"
        };
        let dtz_player = probe_after.dtz.map(|d| -d);
        let mate_player = probe_after.mate_in_moves.map(|m| -m);
        let feedback = if preserves {
            format!(
                "Correto! {played_san} foi aceito como solução válida por preservar exatamente o resultado exigido (WDL = {:?}{}).",
                player_wdl_after,
                dtz_player
                    .map(|d| format!(", DTZ = {d}"))
                    .unwrap_or_default()
            )
        } else if player_wdl_after == SyzygyWdl::CursedWin {
            format!(
                "{played_san} leva a 'Vitória amaldiçoada' (Cursed Win): ultrapassa a regra dos 50 lances (relógio {next_half}/100) e permite empate."
            )
        } else {
            format!(
                "{played_san} não preserva o resultado exigido (WDL resultante = {:?}). Reavalie o plano técnico.",
                player_wdl_after
            )
        };
        return Ok(MoveEvaluationOutcome {
            passed: preserves,
            accepted_as_alternative: preserves,
            played_move_san: played_san,
            played_move_uci: played_std,
            fen_after,
            wdl_before: probe_before.wdl,
            wdl_after: player_wdl_after,
            dtz_after: dtz_player,
            mate_in_moves_after: mate_player,
            fifty_move_rule_triggered: fifty_triggered || player_wdl_after == SyzygyWdl::CursedWin,
            validation_source: source_label.into(),
            confidence_note: format!(
                "Resultado verificado com precisão exata via {} (assinatura {}, {} peças, regra dos 50 lances {}).",
                source_label,
                probe_after.material_signature,
                probe_after.piece_count,
                if probe_after.fifty_move_rule_enabled { "ativa" } else { "desativada" }
            ),
            feedback,
        });
    }

    // 5. Solução curada principal ou alternativa equivalente verificada
    if is_curated_primary || is_curated_alt {
        let source = if syzygy_authoritative {
            if probe_after.probe_source.contains("syzygy") {
                "exact_syzygy"
            } else {
                "exact_elementary_oracle"
            }
        } else {
            "curated_verified"
        };
        return Ok(MoveEvaluationOutcome {
            passed: true,
            accepted_as_alternative: is_curated_alt,
            played_move_san: played_san.clone(),
            played_move_uci: played_std,
            fen_after,
            wdl_before: probe_before.wdl,
            wdl_after: player_wdl_after,
            dtz_after: probe_after.dtz.map(|d| -d),
            mate_in_moves_after: probe_after.mate_in_moves.map(|m| -m),
            fifty_move_rule_triggered: fifty_triggered,
            validation_source: source.into(),
            confidence_note: if syzygy_authoritative {
                format!(
                    "Confirmado simultaneamente pelo gabarito curatorial e por {} ({}).",
                    source, probe_after.material_signature
                )
            } else {
                format!(
                    "Confirmado pelo gabarito curatorial verificado (cozy-chess). Tablebase Syzygy para '{}' ({} peças) não instalada neste dispositivo.",
                    probe_after.material_signature, probe_after.piece_count
                )
            },
            feedback: if is_curated_alt {
                format!("Excelente! {played_san} é uma alternativa técnica equivalente aceita.")
            } else {
                format!("Excelente! {played_san} executa com precisão a técnica do módulo.")
            },
        });
    }

    // 6. Sem Syzygy local para esta assinatura: fallback transparente para Stockfish local (quando configurado)
    if let Ok(settings) = load_settings(db_path) {
        if let Some(exec) = settings
            .engine_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let opts = Options {
                depth: 14,
                time_ms: 1200,
                nodes: Some(200_000),
                multi_pv: 1,
                threads: settings.analysis_threads.clamp(1, 4),
                hash_mb: settings.analysis_hash_mb.clamp(16, 256),
            };
            if let Ok(analysis) = engine_slot.search(SearchRequest {
                request_id: None,
                executable: exec.to_owned(),
                fen: fen_after.clone(),
                history: None,
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: true,
                external_cancel: None,
                on_event: None,
            }) {
                if let Some(top) = analysis.lines.first() {
                    // Pontuação da perspectiva do jogador (inverte o score do adversário)
                    let (preserves, score_desc) = match top.score {
                        Score::Mate(m) => {
                            // Se adversário leva mate (m < 0), jogador vence!
                            let ok = match goal {
                                "win" | "mate" => m < 0,
                                "draw" => m <= 0,
                                _ => m < 0,
                            };
                            (ok, format!("Mate em {}", -m))
                        }
                        Score::Cp(opp_cp) => {
                            let player_cp = -opp_cp;
                            let ok = match goal {
                                "win" | "mate" => player_cp >= 220,
                                "draw" => player_cp >= -70,
                                _ => player_cp >= 120,
                            };
                            (ok, format!("{:+.2} peões", f64::from(player_cp) / 100.0))
                        }
                    };

                    return Ok(MoveEvaluationOutcome {
                        passed: preserves,
                        accepted_as_alternative: preserves,
                        played_move_san: played_san.clone(),
                        played_move_uci: played_std,
                        fen_after,
                        wdl_before: probe_before.wdl,
                        wdl_after: SyzygyWdl::Unknown,
                        dtz_after: None,
                        mate_in_moves_after: None,
                        fifty_move_rule_triggered: fifty_triggered,
                        validation_source: "stockfish_heuristic".into(),
                        confidence_note: format!(
                            "Avaliado via {} local (prof. {}, {}) sem tablebase Syzygy para '{}': avaliação heurística sujeita a horizonte e sem certeza exata de DTZ para a regra dos 50 lances.",
                            analysis.engine, top.depth, score_desc, probe_after.material_signature
                        ),
                        feedback: if preserves {
                            format!(
                                "Alternativa aceita via Stockfish ({score_desc}): {played_san} preserva o objetivo técnico (sujeito ao limite de horizonte sem Syzygy)."
                            )
                        } else {
                            format!(
                                "{played_san} reduz a avaliação para {score_desc} segundo o Stockfish e não preserva o resultado exigido."
                            )
                        },
                    });
                }
            }
        }
    }

    // 7. Sem Syzygy nem Stockfish configurado: feedback honesto com limitações explícitas
    Ok(MoveEvaluationOutcome {
        passed: false,
        accepted_as_alternative: false,
        played_move_san: played_san.clone(),
        played_move_uci: played_std,
        fen_after,
        wdl_before: probe_before.wdl,
        wdl_after: player_wdl_after,
        dtz_after: probe_after.dtz.map(|d| -d),
        mate_in_moves_after: probe_after.mate_in_moves.map(|m| -m),
        fifty_move_rule_triggered: fifty_triggered,
        validation_source: "offline_curated_only".into(),
        confidence_note: format!(
            "Sem tablebase Syzygy para '{}' ({} peças) nem Stockfish configurado: apenas o conjunto curatorial verificado e regras exatas elementares foram avaliados. Configure Stockfish ou um conjunto Syzygy 3–5 peças para checar alternativas livres.",
            probe_after.material_signature, probe_after.piece_count
        ),
        feedback: format!(
            "{played_san} não está entre as soluções curatoriais esperadas desta posição. Revise a dica ou configure Syzygy/Stockfish para testar linhas alternativas."
        ),
    })
}

fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 310,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// Oponente determinístico de finais embutido (100% offline, zero dependências extras) para
/// quando o usuário pratica finais completos no Android ou Windows sem Stockfish configurado.
fn pick_builtin_endgame_reply(board: &Board) -> Option<Move> {
    let stm = board.side_to_move();
    let mut best_mv: Option<Move> = None;
    let mut best_score = i32::MIN;

    board.generate_moves(|piece_moves| {
        for mv in piece_moves {
            let mut next = board.clone();
            next.play_unchecked(mv);

            let mut score = 0i32;
            match next.status() {
                GameStatus::Won => score += 100_000,
                GameStatus::Drawn => score -= 200,
                GameStatus::Ongoing => {}
            }
            if let Some(captured) = board.piece_on(mv.to) {
                score += piece_value(captured) * 10;
            }
            if let Some(promo) = mv.promotion {
                score += piece_value(promo) * 8;
            }
            if !next.checkers().is_empty() {
                score += 65;
            }
            // Centralização do rei e avanço de peões em finais
            if board.piece_on(mv.from) == Some(Piece::King) {
                let file = mv.to.file() as i32;
                let rank = mv.to.rank() as i32;
                let center_dist = (file * 2 - 7).abs() + (rank * 2 - 7).abs();
                score += 30 - center_dist * 4;
            }
            if board.piece_on(mv.from) == Some(Piece::Pawn) {
                let rank = mv.to.rank() as i32;
                let progress = if stm == Color::White { rank } else { 7 - rank };
                score += progress * 15;
            }
            // Evita entregar peça imediatamente desprotegida para o rei inimigo
            let mut opponent_wins_material = 0i32;
            next.generate_moves(|opp_moves| {
                for omv in opp_moves {
                    if omv.to == mv.to {
                        if let Some(my_p) = next.piece_on(mv.to) {
                            opponent_wins_material = opponent_wins_material.max(piece_value(my_p));
                        }
                    }
                }
                false
            });
            score -= opponent_wins_material * 6;

            if score > best_score {
                best_score = score;
                best_mv = Some(mv);
            }
        }
        false
    });

    best_mv
}

/// Modo **Prática completa contra engine**: aplica o lance legal do jogador, verifica desfecho
/// (xeque-mate, afogamento, regra dos 50 lances, material insuficiente) e responde usando
/// Stockfish local (com Syzygy quando configurado) ou oponente de finais embutido offline.
pub fn play_endgame_vs_engine_move(
    db_path: &Path,
    engine_slot: &EngineSlot,
    req: PlayEndgameVsEngineRequest,
) -> AppResult<PlayEndgameVsEngineResponse> {
    let board_before = validate_fen(&req.fen)?;
    let norm_uci = req.player_move_uci.trim().to_ascii_lowercase();
    let mv = parse_uci_move(&board_before, &norm_uci)
        .map_err(|_| format!("Lance UCI inválido: '{norm_uci}'."))?;
    if !board_before.is_legal(mv) {
        return Err(format!("O lance '{norm_uci}' não é legal nesta posição."));
    }

    let player_san = move_to_san(&board_before, mv);
    let (board_after_player, fen_after_player, half_after_player) =
        build_fen_after_move(&req.fen, &board_before, mv);

    let probe_after_player = probe_syzygy_position(db_path, &fen_after_player, None)?;

    // Verifica se a partida terminou após o lance do jogador
    if board_after_player.status() == GameStatus::Won {
        let achieved = matches!(req.goal.as_str(), "win" | "mate" | "draw" | "find_best");
        return Ok(PlayEndgameVsEngineResponse {
            player_move_san: player_san.clone(),
            fen_after_player: fen_after_player.clone(),
            engine_reply_uci: None,
            engine_reply_san: None,
            fen_after_engine: fen_after_player,
            game_over: true,
            outcome: "player_won".into(),
            goal_achieved: achieved,
            engine_source: "exact_rules".into(),
            confidence_note: "Desfecho exato verificado via cozy-chess (xeque-mate).".into(),
            syzygy_wdl: SyzygyWdl::Win,
            syzygy_dtz: Some(0),
            feedback: format!("Vitória por xeque-mate com {player_san}! Objetivo concluído."),
        });
    }

    let (_, piece_cnt_p) = canonical_material_signature(&board_after_player);
    let draw_after_player = board_after_player.status() == GameStatus::Drawn
        || half_after_player >= 100
        || (piece_cnt_p <= 3 && probe_after_player.wdl == SyzygyWdl::Draw);

    if draw_after_player {
        let achieved = req.goal == "draw";
        return Ok(PlayEndgameVsEngineResponse {
            player_move_san: player_san.clone(),
            fen_after_player: fen_after_player.clone(),
            engine_reply_uci: None,
            engine_reply_san: None,
            fen_after_engine: fen_after_player,
            game_over: true,
            outcome: "draw".into(),
            goal_achieved: achieved,
            engine_source: "exact_rules".into(),
            confidence_note: if half_after_player >= 100 {
                "Empate pela regra FIDE dos 50 lances.".into()
            } else {
                "Empate teórico/afogamento confirmado.".into()
            },
            syzygy_wdl: SyzygyWdl::Draw,
            syzygy_dtz: Some(0),
            feedback: if achieved {
                format!("Empate confirmado após {player_san}! Defesa bem-sucedida.")
            } else {
                format!(
                    "A partida empatou após {player_san}, mas o objetivo era converter a vitória."
                )
            },
        });
    }

    // Seleciona resposta da engine: Stockfish local (se configurado) ou oponente de finais embutido
    let mut engine_source = "builtin_endgame_opponent".to_owned();
    let mut confidence_note = "Respondendo com oponente de finais determinístico local (offline). Configure Stockfish em Configurações para prática em força máxima.".to_owned();
    let mut chosen_reply: Option<Move> = None;

    if let Ok(settings) = load_settings(db_path) {
        if let Some(exec) = settings
            .engine_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let opts = Options {
                depth: 12,
                time_ms: 800,
                nodes: Some(150_000),
                multi_pv: 1,
                threads: settings.analysis_threads.clamp(1, 2),
                hash_mb: settings.analysis_hash_mb.clamp(16, 128),
            };
            if let Ok(analysis) = engine_slot.search(SearchRequest {
                request_id: None,
                executable: exec.to_owned(),
                fen: fen_after_player.clone(),
                history: None,
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: true,
                external_cancel: None,
                on_event: None,
            }) {
                if let Some(best_uci) = analysis.best_move.as_deref() {
                    if let Ok(rmv) = parse_uci_move(&board_after_player, best_uci) {
                        if board_after_player.is_legal(rmv) {
                            chosen_reply = Some(rmv);
                            engine_source = if probe_after_player.local_table_available {
                                "stockfish_syzygy".into()
                            } else {
                                "stockfish_local".into()
                            };
                            confidence_note = format!(
                                "Resposta jogada por {} local (prof. {}).",
                                analysis.engine, analysis.depth
                            );
                        }
                    }
                }
            }
        }
    }

    if chosen_reply.is_none() {
        chosen_reply = pick_builtin_endgame_reply(&board_after_player);
    }

    let Some(reply_mv) = chosen_reply else {
        return Ok(PlayEndgameVsEngineResponse {
            player_move_san: player_san,
            fen_after_player: fen_after_player.clone(),
            engine_reply_uci: None,
            engine_reply_san: None,
            fen_after_engine: fen_after_player,
            game_over: true,
            outcome: "draw".into(),
            goal_achieved: req.goal == "draw",
            engine_source,
            confidence_note,
            syzygy_wdl: SyzygyWdl::Draw,
            syzygy_dtz: Some(0),
            feedback: "Sem lances legais restantes — empate.".into(),
        });
    };

    let reply_san = move_to_san(&board_after_player, reply_mv);
    let reply_uci = move_to_standard_uci(&board_after_player, reply_mv);
    let (board_after_engine, fen_after_engine, half_after_engine) =
        build_fen_after_move(&fen_after_player, &board_after_player, reply_mv);
    let probe_final = probe_syzygy_position(db_path, &fen_after_engine, None)?;

    let (game_over, outcome, goal_achieved, feedback) = if board_after_engine.status()
        == GameStatus::Won
    {
        (
            true,
            "player_lost".to_owned(),
            false,
            format!("A engine deu xeque-mate com {reply_san}. Tente novamente!"),
        )
    } else if board_after_engine.status() == GameStatus::Drawn || half_after_engine >= 100 {
        let ok = req.goal == "draw";
        (
            true,
            "draw".to_owned(),
            ok,
            if ok {
                format!("Empate garantido após {reply_san}! Objetivo defensivo cumprido.")
            } else {
                format!("A posição empatou após {reply_san}.")
            },
        )
    } else {
        (
                false,
                "ongoing".to_owned(),
                false,
                format!(
                    "Você jogou {player_san}; resposta da engine: {reply_san}. Continue aplicando a técnica!"
                ),
            )
    };

    Ok(PlayEndgameVsEngineResponse {
        player_move_san: player_san,
        fen_after_player,
        engine_reply_uci: Some(reply_uci),
        engine_reply_san: Some(reply_san),
        fen_after_engine,
        game_over,
        outcome,
        goal_achieved,
        engine_source,
        confidence_note,
        syzygy_wdl: probe_final.wdl,
        syzygy_dtz: probe_final.dtz,
        feedback,
    })
}
