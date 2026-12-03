use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

use cozy_chess::{util::parse_uci_move, Board, Color, Piece, Square};
use rusqlite::params;

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    catalog_40::{find_endgame_module, level_label_pt},
    schema::{
        EndgameModuleRecommendation, PersonalEndgameExerciseView, PlayerEndgameClassStat,
        PlayerEndgameDiagnosticReport,
    },
};

/// Classifica exatamente a classe de final de uma posição FEN a partir do material remanescente.
/// Devolve `None` se a posição ainda for abertura/meio-jogo (ex.: muitas peças pesadas e menores).
pub fn classify_endgame_board(board: &Board) -> Option<(&'static str, &'static str)> {
    let w_q = (board.pieces(Piece::Queen) & board.colors(Color::White)).len();
    let b_q = (board.pieces(Piece::Queen) & board.colors(Color::Black)).len();
    let w_r = (board.pieces(Piece::Rook) & board.colors(Color::White)).len();
    let b_r = (board.pieces(Piece::Rook) & board.colors(Color::Black)).len();
    let w_b = (board.pieces(Piece::Bishop) & board.colors(Color::White)).len();
    let b_b = (board.pieces(Piece::Bishop) & board.colors(Color::Black)).len();
    let w_n = (board.pieces(Piece::Knight) & board.colors(Color::White)).len();
    let b_n = (board.pieces(Piece::Knight) & board.colors(Color::Black)).len();

    let non_pawn_w = w_q * 9 + w_r * 5 + (w_b + w_n) * 3;
    let non_pawn_b = b_q * 9 + b_r * 5 + (b_b + b_n) * 3;
    let total_queens = w_q + b_q;
    let total_rooks = w_r + b_r;
    let total_bishops = w_b + b_b;
    let total_knights = w_n + b_n;

    // Critério transparente de final: sem damas e <= 13 pontos por lado, ou com damas e <= 12 pontos por lado
    let is_endgame = (total_queens == 0 && non_pawn_w <= 13 && non_pawn_b <= 13)
        || (total_queens > 0 && non_pawn_w <= 12 && non_pawn_b <= 12);
    if !is_endgame {
        return None;
    }

    if total_queens == 0 && total_rooks == 0 && total_bishops == 0 && total_knights == 0 {
        return Some(("pawn", "Finais de Rei e Peões"));
    }
    if total_queens == 0 && total_rooks > 0 && total_bishops == 0 && total_knights == 0 {
        return Some(("rook", "Finais de Torres"));
    }
    if total_queens == 0 && total_rooks == 0 && total_bishops > 0 && total_knights == 0 {
        if w_b == 1 && b_b == 1 {
            let sq_w = (board.pieces(Piece::Bishop) & board.colors(Color::White))
                .next_square()
                .unwrap();
            let sq_b = (board.pieces(Piece::Bishop) & board.colors(Color::Black))
                .next_square()
                .unwrap();
            let color_of = |sq: Square| ((sq.file() as u8) + (sq.rank() as u8)) % 2;
            if color_of(sq_w) != color_of(sq_b) {
                return Some(("opposite_bishops", "Bispos de Cores Opostas"));
            }
        }
        return Some(("bishop", "Finais de Bispos"));
    }
    if total_queens == 0 && total_rooks == 0 && total_bishops == 0 && total_knights > 0 {
        return Some(("knight", "Finais de Cavalos"));
    }
    if total_queens == 0 && total_rooks == 0 && total_bishops > 0 && total_knights > 0 {
        return Some(("bishop_vs_knight", "Bispo contra Cavalo / Peças Menores"));
    }
    if total_queens == 0 && total_rooks > 0 && (total_bishops + total_knights) > 0 {
        return Some(("rook_vs_minor", "Torre contra Peça Menor / Complexo"));
    }
    if total_queens > 0 && total_rooks == 0 && total_bishops == 0 && total_knights == 0 {
        return Some(("queen", "Finais de Damas"));
    }
    if total_queens > 0 && total_rooks > 0 && total_bishops == 0 && total_knights == 0 {
        return Some(("queen_vs_rook", "Dama contra Torre"));
    }
    Some(("complex", "Finais Complexos"))
}

pub fn recommended_modules_for_class(endgame_class: &str, loss_kind: &str) -> Vec<&'static str> {
    let mut out = match endgame_class {
        "pawn" => vec!["kp_vs_k", "opposition", "key_squares", "passed_pawns"],
        "rook" => {
            if loss_kind == "unpreserved_draw" {
                vec!["philidor", "short_side_defense", "vancura"]
            } else {
                vec!["lucena", "basic_rook_endgames", "rook_multi_pawn"]
            }
        }
        "opposite_bishops" => vec!["same_opposite_bishops", "fortresses"],
        "bishop" => vec!["bishop_endgames", "same_opposite_bishops"],
        "knight" => vec!["knight_endgames", "outside_passed_pawn"],
        "bishop_vs_knight" => vec!["bishop_vs_knight", "minor_piece_endgames"],
        "rook_vs_minor" => vec!["rook_vs_minor", "complex_endgames"],
        "queen" => vec!["queen_endgames", "queen_vs_pawn"],
        "queen_vs_rook" => vec!["queen_vs_rook", "fortresses"],
        _ => vec!["complex_endgames", "converting_advantage"],
    };
    if loss_kind == "wasted_win" && !out.contains(&"converting_advantage") {
        out.push("converting_advantage");
    }
    if loss_kind == "unpreserved_draw" && !out.contains(&"defending_difficult") {
        out.push("defending_difficult");
    }
    out
}

pub fn list_personal_endgame_exercises(path: &Path) -> AppResult<Vec<PersonalEndgameExerciseView>> {
    let conn = connect(path)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, game_id, ply, fen, side, endgame_class, recommended_module_slug, goal,
                    best_move_uci, best_move_san, played_move_san, loss_kind,
                    win_pct_before, win_pct_after, evidence_note, attempts, solved
             FROM endgame_personal_exercises
             ORDER BY id DESC
             LIMIT 100",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| {
            let slug: String = r.get(6)?;
            let title = find_endgame_module(&slug)
                .map(|m| m.title.to_owned())
                .unwrap_or_else(|| slug.clone());
            Ok(PersonalEndgameExerciseView {
                id: r.get(0)?,
                game_id: r.get(1)?,
                ply: r.get(2)?,
                fen: r.get(3)?,
                side: r.get(4)?,
                endgame_class: r.get(5)?,
                recommended_module_slug: slug,
                recommended_module_title: title,
                goal: r.get(7)?,
                best_move_uci: r.get(8)?,
                best_move_san: r.get(9)?,
                played_move_san: r.get(10)?,
                loss_kind: r.get(11)?,
                win_pct_before: r.get(12)?,
                win_pct_after: r.get(13)?,
                evidence_note: r.get(14)?,
                attempts: r.get(15)?,
                solved: r.get(16)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item.map_err(db_error)?);
    }
    Ok(out)
}

/// Analisa todos os finais alcançados nas partidas pessoais analisadas do usuário
/// (isolando estritamente partidas de adversários `ownership != 'opponent'`),
/// identifica vitórias teóricas desperdiçadas, empates não preservados e dificuldades recorrentes,
/// recomenda módulos exatos do currículo de 40 módulos e opcionalmente gera exercícios reais
/// em `endgame_personal_exercises`.
pub fn analyze_player_endgames(
    path: &Path,
    auto_generate_exercises: bool,
) -> AppResult<PlayerEndgameDiagnosticReport> {
    let conn = connect(path)?;
    let now = now_ms();

    // Contas vinculadas para saber qual cor é o jogador (se houver contas vinculadas)
    let mut linked_names: HashSet<String> = HashSet::new();
    let mut acc_stmt = conn
        .prepare("SELECT LOWER(username) FROM player_accounts")
        .map_err(db_error)?;
    for row in acc_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_error)?
    {
        linked_names.insert(row.map_err(db_error)?);
    }

    // Jogos pessoais analisados
    let mut g_stmt = conn
        .prepare(
            "SELECT g.id, g.white, g.black, g.result, a.id
             FROM games g
             INNER JOIN game_analyses a ON a.game_id = g.id
             WHERE g.ownership != 'opponent'
             ORDER BY g.id DESC",
        )
        .map_err(db_error)?;
    let analyzed_games: Vec<(i64, String, String, String, i64)> = g_stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut games_reaching_endgame: HashSet<i64> = HashSet::new();
    let mut wasted_theoretical_wins = 0usize;
    let mut unpreserved_draws = 0usize;
    let mut recurring_endgame_errors = 0usize;
    let mut generated_new_exercises = 0usize;

    // class_key -> (label, game_ids, total_loss, loss_samples, wasted_wins, unpreserved_draws)
    #[allow(clippy::type_complexity)]
    let mut class_agg: BTreeMap<
        &'static str,
        (&'static str, HashSet<i64>, f64, usize, usize, usize),
    > = BTreeMap::new();
    // module_slug -> (count, reasons, sample_game_ids)
    let mut rec_agg: HashMap<&'static str, (usize, Vec<String>, Vec<i64>)> = HashMap::new();

    let mut mv_stmt = conn
        .prepare(
            "SELECT ply, side, move_san, fen_before, win_pct_before, win_pct_after,
                    win_pct_loss, classification, best_move_uci
             FROM game_move_analyses
             WHERE analysis_id = ?1
             ORDER BY ply ASC",
        )
        .map_err(db_error)?;

    for (game_id, white, black, result, analysis_id) in &analyzed_games {
        let user_side: Option<&str> = if linked_names.is_empty() {
            None
        } else if linked_names.contains(&white.to_ascii_lowercase()) {
            Some("white")
        } else if linked_names.contains(&black.to_ascii_lowercase()) {
            Some("black")
        } else {
            None
        };

        #[allow(clippy::type_complexity)]
        let moves: Vec<(
            i64,
            String,
            String,
            String,
            Option<f64>,
            Option<f64>,
            Option<f64>,
            String,
            Option<String>,
        )> = mv_stmt
            .query_map(params![analysis_id], |r| {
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
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let mut game_seen_classes: HashSet<&'static str> = HashSet::new();

        for (ply, side, move_san, fen_before, wb, wa, wloss, classification, best_uci_opt) in moves
        {
            if let Some(u_side) = user_side {
                if side != u_side {
                    continue;
                }
            }
            let Ok(board) = validate_fen(&fen_before) else {
                continue;
            };
            let Some((class_key, class_label)) = classify_endgame_board(&board) else {
                continue;
            };

            games_reaching_endgame.insert(*game_id);
            let entry = class_agg
                .entry(class_key)
                .or_insert_with(|| (class_label, HashSet::new(), 0.0, 0, 0, 0));
            if game_seen_classes.insert(class_key) {
                entry.1.insert(*game_id);
            }

            let before = wb.unwrap_or(50.0);
            let after = wa.unwrap_or(before);
            let loss = wloss.unwrap_or((before - after).max(0.0));
            entry.2 += loss;
            entry.3 += 1;

            // Detecta vitória teórica desperdiçada ou empate não preservado
            let player_won_game =
                (side == "white" && result == "1-0") || (side == "black" && result == "0-1");
            let is_wasted_win = before >= 82.0 && after <= 60.0 && !player_won_game;
            let is_unpreserved_draw = (38.0..=62.0).contains(&before) && after <= 25.0;
            let is_severe_error =
                matches!(classification.as_str(), "mistake" | "blunder") && loss >= 12.0;

            let loss_kind = if is_wasted_win {
                wasted_theoretical_wins += 1;
                entry.4 += 1;
                Some("wasted_win")
            } else if is_unpreserved_draw {
                unpreserved_draws += 1;
                entry.5 += 1;
                Some("unpreserved_draw")
            } else if is_severe_error {
                recurring_endgame_errors += 1;
                Some("endgame_error")
            } else {
                None
            };

            if let Some(kind) = loss_kind {
                let mods = recommended_modules_for_class(class_key, kind);
                let primary_mod = mods.first().copied().unwrap_or("converting_advantage");
                let reason = match kind {
                    "wasted_win" => format!(
                        "Vitória teórica desperdiçada em {class_label} (lance {ply}: {before:.0}% → {after:.0}%)."
                    ),
                    "unpreserved_draw" => format!(
                        "Empate não preservado em {class_label} (lance {ply}: {before:.0}% → {after:.0}%)."
                    ),
                    _ => format!(
                        "Erro recorrente em {class_label} (lance {ply}, queda de {loss:.1}%)."
                    ),
                };

                for &mslug in mods.iter().take(2) {
                    let rec = rec_agg
                        .entry(mslug)
                        .or_insert_with(|| (0, Vec::new(), Vec::new()));
                    rec.0 += 1;
                    if rec.1.len() < 3 {
                        rec.1.push(reason.clone());
                    }
                    if rec.2.len() < 5 && !rec.2.contains(game_id) {
                        rec.2.push(*game_id);
                    }
                }

                // Conversão automática em exercício de final verificado via cozy-chess!
                if auto_generate_exercises {
                    if let Some(best_uci) = best_uci_opt.as_deref() {
                        if let Ok(bmv) = parse_uci_move(&board, best_uci) {
                            if board.is_legal(bmv) {
                                let best_san = move_to_san(&board, bmv);
                                let best_std = move_to_standard_uci(&board, bmv);
                                let goal = match kind {
                                    "wasted_win" => "win",
                                    "unpreserved_draw" => "draw",
                                    _ => "find_best",
                                };
                                let inserted = conn
                                    .execute(
                                        "INSERT OR IGNORE INTO endgame_personal_exercises (
                                            game_id, ply, fen, side, endgame_class,
                                            recommended_module_slug, goal, best_move_uci,
                                            best_move_san, played_move_san, loss_kind,
                                            win_pct_before, win_pct_after, evidence_note, created_at_ms
                                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                                        params![
                                            game_id,
                                            ply,
                                            fen_before,
                                            side,
                                            class_key,
                                            primary_mod,
                                            goal,
                                            best_std,
                                            best_san,
                                            move_san,
                                            kind,
                                            before,
                                            after,
                                            reason,
                                            now
                                        ],
                                    )
                                    .unwrap_or(0);
                                if inserted > 0 {
                                    generated_new_exercises += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Também agrega tags diagnósticas de fase `endgame` do Player Intelligence (caso existam)
    let mut tag_stmt = conn
        .prepare(
            "SELECT t.game_id, t.pattern, t.evidence
             FROM move_diagnostic_tags t
             INNER JOIN games g ON g.id = t.game_id
             WHERE t.phase = 'endgame' AND g.ownership != 'opponent'
             LIMIT 100",
        )
        .map_err(db_error)?;
    for row in tag_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db_error)?
    {
        let (gid, pattern, evidence) = row.map_err(db_error)?;
        let target_mod = if pattern.to_ascii_lowercase().contains("conversion") {
            "converting_advantage"
        } else if pattern.to_ascii_lowercase().contains("defense") {
            "defending_difficult"
        } else {
            "basic_rook_endgames"
        };
        let rec = rec_agg
            .entry(target_mod)
            .or_insert_with(|| (0, Vec::new(), Vec::new()));
        rec.0 += 1;
        if rec.1.len() < 3 {
            rec.1.push(format!("Diagnóstico {pattern}: {evidence}"));
        }
        if rec.2.len() < 5 && !rec.2.contains(&gid) {
            rec.2.push(gid);
        }
    }

    let mut class_stats: Vec<PlayerEndgameClassStat> = class_agg
        .into_iter()
        .map(|(key, (label, gids, loss_sum, samples, w_wins, u_draws))| {
            let dominant_kind = if u_draws > w_wins {
                "unpreserved_draw"
            } else {
                "wasted_win"
            };
            PlayerEndgameClassStat {
                endgame_class: key.to_owned(),
                label: label.to_owned(),
                games_count: gids.len(),
                avg_win_pct_loss: if samples > 0 {
                    ((loss_sum / samples as f64) * 10.0).round() / 10.0
                } else {
                    0.0
                },
                wasted_wins: w_wins,
                unpreserved_draws: u_draws,
                recommended_modules: recommended_modules_for_class(key, dominant_kind)
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            }
        })
        .collect();
    class_stats.sort_by_key(|s| std::cmp::Reverse(s.games_count));

    let mut recommendations: Vec<EndgameModuleRecommendation> = rec_agg
        .into_iter()
        .filter_map(|(slug, (count, reasons, gids))| {
            let spec = find_endgame_module(slug)?;
            Some(EndgameModuleRecommendation {
                module_slug: slug.to_owned(),
                module_title: spec.title.to_owned(),
                level_label: level_label_pt(spec.level).to_owned(),
                reason: reasons.join(" | "),
                evidence_count: count,
                sample_game_ids: gids,
            })
        })
        .collect();
    recommendations.sort_by_key(|r| std::cmp::Reverse(r.evidence_count));

    let personal_exercises = list_personal_endgame_exercises(path)?;

    Ok(PlayerEndgameDiagnosticReport {
        total_analyzed_personal_games: analyzed_games.len(),
        games_reaching_endgame: games_reaching_endgame.len(),
        wasted_theoretical_wins,
        unpreserved_draws,
        recurring_endgame_errors,
        class_stats,
        recommendations,
        personal_exercises,
        generated_new_exercises,
        methodology_note: "Classifica posições reais de final por composição material exata (excluindo partidas de adversários), sinaliza vitórias desperdiçadas (win% ≥ 82% → ≤ 60%) e empates perdidos (38–62% → ≤ 25%), e valida cada exercício extraído com cozy-chess.".into(),
    })
}
