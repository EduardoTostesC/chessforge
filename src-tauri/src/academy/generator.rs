use cozy_chess::{util::parse_uci_move, Board, Color, GameStatus};
use rusqlite::{params, TransactionBehavior};
use serde::Serialize;
use std::{collections::HashMap, path::Path};

use crate::{
    analysis::{
        metrics::{EvalSnapshot, MoveAlternative},
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    engine::{validate_fen, Score},
    intelligence::{aggregator::IntelligenceQuery, generate_report},
    openings::book::repertoire_pos_key,
    persistence::{connect, db_error},
    AppResult,
};

use super::{classify_endgame_type, now_ms, EquivalentMove};

/// Diferença máxima em probabilidade esperada de vitória ($\Delta W \le 2{,}0\%$) para que uma
/// alternativa MultiPV legal seja aceita como equivalente (nunca rejeitada incorretamente).
const EQUIVALENT_WIN_PCT_TOLERANCE: f64 = 2.0;

/// Limiar mínimo de profundidade da análise Stockfish para gerar um exercício confiável.
const MIN_STOCKFISH_DEPTH: i32 = 10;

/// Limiar mínimo de queda $\Delta W$ no lance real do jogador para ter relevância pedagógica.
const MIN_WIN_PCT_LOSS: f64 = 10.0;

/// Máximo de lances igualmente bons em posição quieta antes de considerar o objetivo ambíguo.
const MAX_AMBIGUOUS_EQUIVALENT_MOVES: usize = 3;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseGenerationAudit {
    pub candidates_scanned: usize,
    pub generated_or_updated: usize,
    pub rejected_illegal_or_terminal: usize,
    pub rejected_low_stockfish_quality: usize,
    pub rejected_no_relevant_solution: usize,
    pub rejected_ambiguous_objective: usize,
    pub rejected_low_pedagogical_value: usize,
}

struct CandidateRow {
    game_id: i64,
    ply: i64,
    player_color: String,
    played_san: String,
    played_uci: String,
    fen_before: String,
    eval_before_json: String,
    depth_before: i32,
    win_pct_loss: f64,
    cpl: Option<f64>,
    classification: String,
    best_move_uci: Option<String>,
    alternatives_json: String,
    reason: String,
    low_confidence: bool,
    budget_comparable: bool,
    eco: String,
    opening_name: String,
    white: String,
    black: String,
    patterns: Vec<(String, String, f64, String)>, // (pattern, phase, confidence, evidence)
}

/// Gera exercícios pedagógicos validados diretamente a partir dos erros reais analisados do
/// jogador, aplicando os 7 critérios obrigatórios de verificação de qualidade.
pub fn generate_own_game_exercises(
    path: &Path,
    max_exercises: usize,
) -> AppResult<ExerciseGenerationAudit> {
    let limit = max_exercises.clamp(1, 500);

    // Consulta as prioridades atuais do Player Intelligence para ranquear exercícios pelas fraquezas reais.
    let priority_by_pattern: HashMap<String, f64> =
        match generate_report(path, &IntelligenceQuery::default()) {
            Ok(report) => report
                .priorities
                .into_iter()
                .map(|w| (w.pattern.as_str().to_owned(), w.priority_score))
                .collect(),
            Err(_) => HashMap::new(),
        };

    let mut conn = connect(path)?;
    let candidates = load_candidates(&conn)?;
    let mut audit = ExerciseGenerationAudit {
        candidates_scanned: candidates.len(),
        ..Default::default()
    };

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();

    for cand in candidates {
        if audit.generated_or_updated >= limit {
            break;
        }

        // CRITÉRIO 1: Legalidade da posição e do melhor lance (e posição não terminal).
        let Ok(board) = validate_fen(&cand.fen_before) else {
            audit.rejected_illegal_or_terminal += 1;
            continue;
        };
        if board.status() != GameStatus::Ongoing {
            audit.rejected_illegal_or_terminal += 1;
            continue;
        }
        let side_str = match board.side_to_move() {
            Color::White => "white",
            Color::Black => "black",
        };
        if !cand.player_color.is_empty() && cand.player_color != side_str {
            audit.rejected_illegal_or_terminal += 1;
            continue;
        }

        // CRITÉRIO 2: Qualidade da análise Stockfish (orçamento comparável, alta confiança, profundidade >= 10).
        if !cand.budget_comparable
            || cand.low_confidence
            || cand.depth_before < MIN_STOCKFISH_DEPTH
            || cand.classification == "incomplete"
            || cand.classification == "best"
            || cand.classification == "good"
        {
            audit.rejected_low_stockfish_quality += 1;
            continue;
        }

        let Some(best_uci_raw) = cand.best_move_uci.as_deref() else {
            audit.rejected_low_stockfish_quality += 1;
            continue;
        };
        let Ok(best_mv) = parse_uci_move(&board, best_uci_raw) else {
            audit.rejected_illegal_or_terminal += 1;
            continue;
        };
        if !board.is_legal(best_mv) {
            audit.rejected_illegal_or_terminal += 1;
            continue;
        }
        let best_uci = move_to_standard_uci(&board, best_mv);
        let best_san = move_to_san(&board, best_mv);
        if best_uci == cand.played_uci {
            audit.rejected_no_relevant_solution += 1;
            continue;
        }

        // CRITÉRIO 3: Existência de solução relevante (não gera exercício em posição já perdida -550cp
        // sem recurso nem onde o erro foi irrelevante).
        let is_white = board.side_to_move() == Color::White;
        let eval_before: Option<EvalSnapshot> = serde_json::from_str(&cand.eval_before_json).ok();
        let mover_score_before = eval_before
            .as_ref()
            .map(|e| score_for_mover(e.white_score, is_white));
        let is_forced_mate_best = matches!(mover_score_before, Some(Score::Mate(m)) if m > 0);
        let eval_before_cp = match mover_score_before {
            Some(Score::Cp(cp)) => Some(cp),
            _ => None,
        };
        let eval_before_win = eval_before
            .as_ref()
            .map(|e| eval_to_win_pct(e, is_white))
            .unwrap_or(50.0);

        if cand.win_pct_loss < MIN_WIN_PCT_LOSS && !is_forced_mate_best {
            audit.rejected_no_relevant_solution += 1;
            continue;
        }
        if let Some(cp) = eval_before_cp {
            // Se já estava completamente perdido (< -550cp) antes do lance, não há solução relevante.
            if cp < -550 && !is_forced_mate_best {
                audit.rejected_no_relevant_solution += 1;
                continue;
            }
        }

        // CRITÉRIO 4 e 7: Alternativas equivalentes + ausência de soluções incorretamente rejeitadas.
        // Inclui TODA alternativa MultiPV legal dentro de 2.0% de ΔW E qualquer mate-em-1 legal direto!
        let alts: Vec<MoveAlternative> =
            serde_json::from_str(&cand.alternatives_json).unwrap_or_default();
        let mut equivalent_moves: Vec<EquivalentMove> = Vec::new();
        let mut seen_uci: HashMap<String, ()> = HashMap::new();
        seen_uci.insert(best_uci.clone(), ());

        let best_alt_win = alts
            .first()
            .map(|a| alt_to_win_pct(a, is_white))
            .unwrap_or(eval_before_win);
        let mut non_equivalent_gap = cand.win_pct_loss;

        for alt in &alts {
            let Ok(alt_mv) = parse_uci_move(&board, &alt.move_uci) else {
                continue;
            };
            if !board.is_legal(alt_mv) {
                continue;
            }
            let norm_uci = move_to_standard_uci(&board, alt_mv);
            if seen_uci.contains_key(&norm_uci) {
                continue;
            }
            let alt_win = alt_to_win_pct(alt, is_white);
            let diff = (best_alt_win - alt_win).abs();
            let alt_mover_score = score_for_mover(alt.white_score, is_white);
            let both_mate_win =
                is_forced_mate_best && matches!(alt_mover_score, Score::Mate(m) if m > 0);

            if diff <= EQUIVALENT_WIN_PCT_TOLERANCE || both_mate_win {
                seen_uci.insert(norm_uci.clone(), ());
                equivalent_moves.push(EquivalentMove {
                    move_uci: norm_uci,
                    move_san: move_to_san(&board, alt_mv),
                    win_pct_diff: (diff * 10.0).round() / 10.0,
                    note: "Alternativa equivalente validada pela engine MultiPV.".into(),
                });
            } else if diff < non_equivalent_gap {
                non_equivalent_gap = diff;
            }
        }

        // Garantia absoluta contra falsa rejeição: se a posição permite mate em 1, TODO lance legal
        // que entrega xeque-mate imediato é aceito automaticamente!
        let best_gives_mate_in_1 = {
            let mut after = board.clone();
            after.play_unchecked(best_mv);
            after.status() == GameStatus::Won
        };
        if best_gives_mate_in_1 {
            board.generate_moves(|piece_moves| {
                for mv in piece_moves {
                    let mut after = board.clone();
                    after.play_unchecked(mv);
                    if after.status() == GameStatus::Won {
                        let norm_uci = move_to_standard_uci(&board, mv);
                        if seen_uci.insert(norm_uci.clone(), ()).is_none() {
                            equivalent_moves.push(EquivalentMove {
                                move_uci: norm_uci,
                                move_san: move_to_san(&board, mv),
                                win_pct_diff: 0.0,
                                note: "Xeque-mate imediato equivalente verificado.".into(),
                            });
                        }
                    }
                }
                false
            });
        }

        // CRITÉRIO 5: Clareza do objetivo — rejeita posições amorfas onde >= 4 lances distintos são
        // igualmente bons e não se trata de mate forçado.
        let total_accepted = 1 + equivalent_moves.len();
        if total_accepted > MAX_AMBIGUOUS_EQUIVALENT_MOVES && !best_gives_mate_in_1 {
            audit.rejected_ambiguous_objective += 1;
            continue;
        }

        // CRITÉRIO 6: Valor pedagógico (clareza da diferença + padrão diagnosticado + prioridade real).
        let primary_tag = cand
            .patterns
            .iter()
            .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        let error_pattern = primary_tag
            .map(|t| t.0.as_str())
            .unwrap_or(if cand.ply <= 20 {
                "opening_error"
            } else {
                "material_loss"
            });
        let phase = primary_tag
            .map(|t| normalize_phase_label(&t.1))
            .unwrap_or_else(|| infer_phase_from_board(&board, cand.ply));
        let tag_conf = primary_tag.map(|t| t.2).unwrap_or(0.65);

        let gap_score = (non_equivalent_gap.min(35.0) / 35.0) * 45.0;
        let depth_score = ((cand.depth_before.min(20) - 8).max(0) as f64 / 12.0) * 20.0;
        let clarity_score = if equivalent_moves.is_empty() {
            20.0
        } else if equivalent_moves.len() == 1 {
            16.0
        } else {
            11.0
        };
        let motif_score = tag_conf * 15.0;
        let pedagogical_score =
            ((gap_score + depth_score + clarity_score + motif_score) * 10.0).round() / 10.0;
        if pedagogical_score < 45.0 {
            audit.rejected_low_pedagogical_value += 1;
            continue;
        }

        // Constrói linha de solução (até 3 meios-lances usando a PV do melhor lance quando legal).
        let (solution_uci, solution_san) =
            build_verified_solution_line(&board, best_mv, alts.first());

        let endgame_type = classify_endgame_type(&board);
        let category = map_pattern_to_category(error_pattern, phase, solution_uci.len());
        let objective = objective_for_pattern(error_pattern, eval_before_win, is_forced_mate_best);
        let priority_score = priority_by_pattern
            .get(error_pattern)
            .copied()
            .unwrap_or_else(|| (45.0 + cand.win_pct_loss.min(45.0)).min(95.0));
        let difficulty_rating =
            estimate_difficulty_rating(cand.win_pct_loss, solution_uci.len(), phase);

        let themes: Vec<String> = if cand.patterns.is_empty() {
            vec![error_pattern.to_owned()]
        } else {
            cand.patterns.iter().map(|t| t.0.clone()).collect()
        };

        let pos_key = repertoire_pos_key(&board);
        let external_key = format!("own:{}:{}:{}", cand.game_id, cand.ply, pos_key);
        let move_num = (cand.ply + 1) / 2;
        let title = format!(
            "Sua partida #{}: lance {move_num} ({} vs {})",
            cand.game_id, cand.white, cand.black
        );
        let alt_summary = if equivalent_moves.is_empty() {
            String::new()
        } else {
            let names: Vec<&str> = equivalent_moves
                .iter()
                .map(|m| m.move_san.as_str())
                .collect();
            format!(
                " Alternativas equivalentes também aceitas: {}.",
                names.join(", ")
            )
        };
        let evidence_text = primary_tag
            .map(|t| t.3.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(cand.reason.as_str());
        let explanation = format!(
            "Na partida {} vs {} (lance {move_num}), você jogou {} (perda de {:.1}% de chance esperada{}). O recurso recomendado é {}. {}{}",
            cand.white,
            cand.black,
            cand.played_san,
            cand.win_pct_loss,
            cand.cpl
                .map(|c| format!(", {:.0} cp", c))
                .unwrap_or_default(),
            best_san,
            evidence_text,
            alt_summary
        );
        let hint_text = format!(
            "Evite {} — procure um lance que {}.",
            cand.played_san,
            objective.to_lowercase()
        );

        tx.execute(
            "INSERT INTO academy_exercises (
                external_key, source_kind, source_attribution, source_license, source_url,
                source_game_id, source_ply, title, prompt_fen, setup_fen, setup_move_uci, setup_move_san,
                pos_key, player_color, solution_uci_json, solution_san_json, equivalent_first_moves_json,
                category, phase, themes_json, error_pattern, endgame_type,
                opening_eco, opening_tags, difficulty_rating, popularity,
                pedagogical_score, priority_score, objective, explanation, hint_text,
                created_at_ms, srs_due_at_ms
             ) VALUES (
                ?1, 'own_game', ?2, 'user_own_game', '',
                ?3, ?4, ?5, ?6, ?6, '', '',
                ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15, ?16,
                ?17, ?18, ?19, 100,
                ?20, ?21, ?22, ?23, ?24,
                ?25, ?25
             )
             ON CONFLICT(external_key) DO UPDATE SET
                solution_uci_json = excluded.solution_uci_json,
                solution_san_json = excluded.solution_san_json,
                equivalent_first_moves_json = excluded.equivalent_first_moves_json,
                pedagogical_score = excluded.pedagogical_score,
                priority_score = excluded.priority_score,
                explanation = excluded.explanation",
            params![
                external_key,
                format!("Partida própria #{} ({} vs {})", cand.game_id, cand.white, cand.black),
                cand.game_id,
                cand.ply,
                title,
                cand.fen_before,
                pos_key,
                side_str,
                serde_json::to_string(&solution_uci).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&solution_san).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&equivalent_moves).unwrap_or_else(|_| "[]".into()),
                category,
                phase,
                serde_json::to_string(&themes).unwrap_or_else(|_| "[]".into()),
                error_pattern,
                endgame_type,
                cand.eco,
                cand.opening_name,
                difficulty_rating,
                pedagogical_score,
                priority_score,
                objective,
                explanation,
                hint_text,
                now,
            ],
        )
        .map_err(db_error)?;
        audit.generated_or_updated += 1;
    }

    tx.commit().map_err(db_error)?;
    Ok(audit)
}

fn load_candidates(conn: &rusqlite::Connection) -> AppResult<Vec<CandidateRow>> {
    let mut stmt = conn
        .prepare(
            "SELECT
                g.id, m.ply, g.player_color, m.move_san, m.move_uci, m.fen_before,
                m.eval_before_json, m.depth_before, m.win_pct_loss, m.cpl,
                m.classification, m.best_move_uci, m.alternatives_json, m.reason,
                m.low_confidence, m.budget_comparable, g.eco, g.opening_name,
                g.white, g.black, a.id
             FROM game_move_analyses m
             JOIN game_analyses a ON a.id = m.analysis_id
             JOIN games g ON g.id = a.game_id
             WHERE g.ownership = 'personal'
               AND m.classification IN ('mistake', 'blunder', 'inaccuracy')
               AND (
                    (g.player_color = 'white' AND m.ply % 2 = 1)
                 OR (g.player_color = 'black' AND m.ply % 2 = 0)
                 OR g.player_color = ''
               )
             ORDER BY g.played_at_ms DESC, m.win_pct_loss DESC
             LIMIT 400",
        )
        .map_err(db_error)?;

    let mut tag_stmt = conn
        .prepare(
            "SELECT pattern, phase, confidence, evidence
             FROM move_diagnostic_tags
             WHERE analysis_id = ?1 AND ply = ?2",
        )
        .map_err(db_error)?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                CandidateRow {
                    game_id: row.get(0)?,
                    ply: row.get(1)?,
                    player_color: row.get::<_, String>(2)?.to_ascii_lowercase(),
                    played_san: row.get(3)?,
                    played_uci: row.get(4)?,
                    fen_before: row.get(5)?,
                    eval_before_json: row.get(6)?,
                    depth_before: row.get(7)?,
                    win_pct_loss: row.get(8)?,
                    cpl: row.get(9)?,
                    classification: row.get(10)?,
                    best_move_uci: row.get(11)?,
                    alternatives_json: row.get(12)?,
                    reason: row.get(13)?,
                    low_confidence: row.get::<_, i64>(14)? != 0,
                    budget_comparable: row.get::<_, i64>(15)? != 0,
                    eco: row.get(16)?,
                    opening_name: row.get(17)?,
                    white: row.get(18)?,
                    black: row.get(19)?,
                    patterns: Vec::new(),
                },
                row.get::<_, i64>(20)?,
            ))
        })
        .map_err(db_error)?;

    let mut out = Vec::new();
    for item in rows {
        let (mut cand, analysis_id) = item.map_err(db_error)?;
        let tags = tag_stmt
            .query_map(params![analysis_id, cand.ply], |trow| {
                Ok((
                    trow.get::<_, String>(0)?,
                    trow.get::<_, String>(1)?,
                    trow.get::<_, f64>(2)?,
                    trow.get::<_, String>(3)?,
                ))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        cand.patterns = tags;
        out.push(cand);
    }
    Ok(out)
}

fn score_for_mover(white_score: Score, is_white: bool) -> Score {
    if is_white {
        white_score
    } else {
        match white_score {
            Score::Cp(v) => Score::Cp(-v),
            Score::Mate(m) => Score::Mate(-m),
        }
    }
}

fn score_to_win_pct(score: Score, wdl_white: Option<[u16; 3]>, is_white: bool) -> f64 {
    if let Some([w, d, l]) = wdl_white {
        let total = f64::from(w) + f64::from(d) + f64::from(l);
        if total > 0.0 {
            let white_exp = (f64::from(w) + 0.5 * f64::from(d)) * 100.0 / total;
            return if is_white {
                white_exp
            } else {
                100.0 - white_exp
            };
        }
    }
    match score_for_mover(score, is_white) {
        Score::Mate(m) if m > 0 => 100.0,
        Score::Mate(m) if m < 0 => 0.0,
        Score::Mate(_) => 50.0,
        Score::Cp(cp) => 50.0 + 50.0 * (2.0 / (1.0 + (-0.00368208 * f64::from(cp)).exp()) - 1.0),
    }
}

fn eval_to_win_pct(e: &EvalSnapshot, is_white: bool) -> f64 {
    score_to_win_pct(e.white_score, e.wdl_white, is_white)
}

fn alt_to_win_pct(a: &MoveAlternative, is_white: bool) -> f64 {
    score_to_win_pct(a.white_score, a.wdl_white, is_white)
}

fn build_verified_solution_line(
    board: &Board,
    best_mv: cozy_chess::Move,
    top_alt: Option<&MoveAlternative>,
) -> (Vec<String>, Vec<String>) {
    let mut replay = board.clone();
    let mut ucis = vec![move_to_standard_uci(&replay, best_mv)];
    let mut sans = vec![move_to_san(&replay, best_mv)];
    replay.play_unchecked(best_mv);

    if let Some(alt) = top_alt {
        if alt.pv_uci.len() >= 3 && alt.pv_uci[0].eq_ignore_ascii_case(&ucis[0]) {
            // Tenta adicionar resposta do adversário + continuação do usuário se legais (máx 3 lances).
            let mut probe = replay.clone();
            if let Ok(opp_mv) = parse_uci_move(&probe, &alt.pv_uci[1]) {
                if probe.is_legal(opp_mv) {
                    let opp_u = move_to_standard_uci(&probe, opp_mv);
                    let opp_s = move_to_san(&probe, opp_mv);
                    probe.play_unchecked(opp_mv);
                    if let Ok(user2_mv) = parse_uci_move(&probe, &alt.pv_uci[2]) {
                        if probe.is_legal(user2_mv) {
                            let u2 = move_to_standard_uci(&probe, user2_mv);
                            let s2 = move_to_san(&probe, user2_mv);
                            ucis.push(opp_u);
                            sans.push(opp_s);
                            ucis.push(u2);
                            sans.push(s2);
                        }
                    }
                }
            }
        }
    }
    (ucis, sans)
}

fn normalize_phase_label(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "opening" => "Opening",
        "endgame" => "Endgame",
        _ => "Middlegame",
    }
}

fn infer_phase_from_board(board: &Board, ply: i64) -> &'static str {
    let fullmove = ((ply + 1) / 2).max(1) as u32;
    super::infer_phase(board, &[], fullmove)
}

fn map_pattern_to_category(pattern: &str, phase: &str, solution_plies: usize) -> &'static str {
    match pattern {
        "advantage_conversion" => "advantage_conversion",
        "inferior_defense" | "unanswered_threat" | "king_safety" => "defense",
        "endgame_error" | "passed_pawn" => "endgame",
        "opening_error" => "opening",
        "missed_mate" if solution_plies >= 3 => "calculation",
        _ if phase == "Endgame" => "endgame",
        _ if solution_plies >= 3 => "calculation",
        _ => "tactics",
    }
}

fn objective_for_pattern(pattern: &str, eval_before_win: f64, is_mate: bool) -> String {
    if is_mate {
        return "Encontrar a sequência de xeque-mate forçado".into();
    }
    match pattern {
        "advantage_conversion" => "Converter a vantagem decisiva sem conceder contrajogo".into(),
        "inferior_defense" => "Encontrar o recurso defensivo mais resistente".into(),
        "endgame_error" | "passed_pawn" => "Conduzir o final com precisão técnica".into(),
        "opening_error" => "Escolher a continuação saudável na abertura".into(),
        "hanging_piece" | "unanswered_threat" => {
            "Proteger material e neutralizar a ameaça imediata".into()
        }
        "fork" | "pin" | "skewer" | "discovered_attack" => {
            "Explorar o motivo tático decisivo".into()
        }
        _ if eval_before_win >= 70.0 => "Manter e ampliar a vantagem na posição".into(),
        _ if eval_before_win <= 35.0 => "Estabilizar a defesa na posição inferior".into(),
        _ => "Encontrar a continuação mais precisa na posição".into(),
    }
}

fn estimate_difficulty_rating(win_pct_loss: f64, solution_plies: usize, phase: &str) -> i32 {
    let mut base = 1350;
    if solution_plies >= 3 {
        base += 180;
    }
    if phase == "Endgame" {
        base += 100;
    }
    if win_pct_loss < 18.0 {
        base += 120; // Erros mais sutis tendem a ser exercícios mais difíceis
    }
    base.clamp(1000, 2200)
}
