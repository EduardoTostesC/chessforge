use cozy_chess::{
    get_between_rays, get_bishop_moves, get_line_rays, get_rook_moves, util::parse_uci_move,
    BitBoard, Board, Color, Move, Piece, Square,
};

use crate::engine::Score;

use super::features::{
    attackers_to, lowest_attacker_value, piece_attacks, piece_name_pt, piece_value_cp,
    total_material, PositionFeatures,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TacticalMotifKind {
    HangingPiece,
    MaterialLoss,
    Fork,
    Pin,
    Skewer,
    DiscoveredAttack,
    MissedMate,
    UnansweredThreat,
}

#[derive(Clone, Debug)]
pub struct DetectedTacticalMotif {
    pub kind: TacticalMotifKind,
    pub confidence: f64,
    pub evidence: String,
}

/// Detecta motivos táticos verificáveis via geometria de tabuleiro `cozy-chess`,
/// inspecionando a posição antes/depois do lance e reproduzindo lances legais da linha
/// de refutação (adversário após o erro) e da melhor alternativa perdida.
#[allow(clippy::too_many_arguments)]
pub fn detect_tactical_motifs(
    board_before: &Board,
    board_after: &Board,
    mover: Color,
    features_before: &PositionFeatures,
    features_after: &PositionFeatures,
    score_before_mover: Option<Score>,
    score_after_mover: Option<Score>,
    refutation_pv_uci: &[String],
    best_alt_pv_uci: &[String],
) -> Vec<DetectedTacticalMotif> {
    let mut motifs = Vec::new();
    let opponent = !mover;

    // 1. Mate perdido ou mate permitido (verificação direta sobre scores da engine).
    if let (Some(sb), Some(sa)) = (score_before_mover, score_after_mover) {
        match (sb, sa) {
            (Score::Mate(mb), Score::Cp(_)) if mb > 0 => {
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::MissedMate,
                    confidence: 0.98,
                    evidence: format!("Mate forçado em {mb} lances não convertido."),
                });
            }
            (Score::Mate(mb), Score::Mate(ma)) if mb > 0 && ma < 0 => {
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::MissedMate,
                    confidence: 0.99,
                    evidence: format!(
                        "Reversão de mate a favor (M{mb}) para mate contra (M{}).",
                        ma.abs()
                    ),
                });
            }
            (Score::Cp(cp_b), Score::Mate(ma)) if ma < 0 && cp_b > -500 => {
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::MissedMate,
                    confidence: 0.96,
                    evidence: format!("Permitiu sequência forçada de mate em {} lances.", ma.abs()),
                });
            }
            _ => {}
        }
    }

    // 2. Peça pendurada imediatamente após o lance do jogador.
    let hanging_after = &features_after.side(mover).hanging_pieces;
    if let Some(worst_hanging) = hanging_after.iter().max_by_key(|p| p.value_cp) {
        // Confirma se a peça ficou recém-pendurada ou agravou-se após o lance (ou é capturada na refutação).
        let captured_in_refutation = refutation_pv_uci
            .first()
            .and_then(|uci| parse_uci_move(board_after, uci).ok())
            .is_some_and(|mv| mv.to == worst_hanging.square);
        let already_hanging_before = features_before
            .side(mover)
            .hanging_pieces
            .iter()
            .any(|p| p.square == worst_hanging.square);
        let confidence = if captured_in_refutation {
            0.95
        } else if !already_hanging_before {
            0.88
        } else {
            0.82
        };
        let detail = if worst_hanging.defenders == 0 {
            format!(
                "{} em {} ficou indefesa sob ataque adversário.",
                capitalize(piece_name_pt(worst_hanging.piece)),
                worst_hanging.square
            )
        } else {
            format!(
                "{} em {} ficou atacada por peça de menor valor sem compensação.",
                capitalize(piece_name_pt(worst_hanging.piece)),
                worst_hanging.square
            )
        };
        motifs.push(DetectedTacticalMotif {
            kind: TacticalMotifKind::HangingPiece,
            confidence,
            evidence: detail,
        });
    }

    // 3. Ameaça adversária pré-existente não respondida.
    let threatened_before = &features_before.side(mover).hanging_pieces;
    if !threatened_before.is_empty() {
        let unresolved = threatened_before.iter().find(|before_p| {
            features_after
                .side(mover)
                .hanging_pieces
                .iter()
                .any(|after_p| after_p.square == before_p.square && after_p.piece == before_p.piece)
        });
        if let Some(still_hanging) = unresolved {
            motifs.push(DetectedTacticalMotif {
                kind: TacticalMotifKind::UnansweredThreat,
                confidence: 0.90,
                evidence: format!(
                    "Ameaça prévia contra {} em {} permaneceu sem resposta.",
                    piece_name_pt(still_hanging.piece),
                    still_hanging.square
                ),
            });
        }
    }

    // 4. Perda concreta de material (imediata ou ao longo da refutação da engine até 4 meios-lances).
    let mat_before = total_material(board_before, mover) - total_material(board_before, opponent);
    let mat_after = total_material(board_after, mover) - total_material(board_after, opponent);
    let mut worst_mat_drop = (mat_before - mat_after).max(0);
    if !refutation_pv_uci.is_empty() {
        if let Some(after_pv_board) = replay_prefix(board_after, refutation_pv_uci, 4) {
            let mat_pv =
                total_material(&after_pv_board, mover) - total_material(&after_pv_board, opponent);
            worst_mat_drop = worst_mat_drop.max(mat_before - mat_pv);
        }
    }
    if worst_mat_drop >= 200 {
        motifs.push(DetectedTacticalMotif {
            kind: TacticalMotifKind::MaterialLoss,
            confidence: if worst_mat_drop >= 300 { 0.92 } else { 0.80 },
            evidence: format!(
                "Queda líquida de ~{:.1} peões de material na sequência forçada.",
                worst_mat_drop as f64 / 100.0
            ),
        });
    }

    // 5. Garfo, Cravada, Espeto e Ataque Descoberto — verificados na refutação do adversário (permitido)
    //    e na alternativa principal do jogador (tática perdida).
    let mut found_fork = false;
    let mut found_pin = false;
    let mut found_skewer = false;
    let mut found_discovered = false;

    // A) Verifica diretamente o 1º lance de refutação adversária (ou posição imediata `board_after`).
    if let Some(ref_first) = refutation_pv_uci
        .first()
        .and_then(|uci| parse_uci_move(board_after, uci).ok())
        .filter(|mv| board_after.is_legal(*mv))
    {
        if let Some(ev) = detect_fork_on_move(board_after, ref_first, opponent) {
            found_fork = true;
            motifs.push(DetectedTacticalMotif {
                kind: TacticalMotifKind::Fork,
                confidence: 0.94,
                evidence: format!("Permitiu garfo adversário: {ev}"),
            });
        }
        if let Some(ev) = detect_discovered_attack_on_move(board_after, ref_first, opponent) {
            found_discovered = true;
            motifs.push(DetectedTacticalMotif {
                kind: TacticalMotifKind::DiscoveredAttack,
                confidence: 0.92,
                evidence: format!("Permitiu ataque descoberto: {ev}"),
            });
        }
        let mut after_ref = board_after.clone();
        after_ref.play_unchecked(ref_first);
        if let Some(ev) = detect_pin_against(&after_ref, mover) {
            found_pin = true;
            motifs.push(DetectedTacticalMotif {
                kind: TacticalMotifKind::Pin,
                confidence: 0.91,
                evidence: format!("Permitiu cravada decisiva: {ev}"),
            });
        }
        if let Some(ev) = detect_skewer_against(&after_ref, mover) {
            found_skewer = true;
            motifs.push(DetectedTacticalMotif {
                kind: TacticalMotifKind::Skewer,
                confidence: 0.91,
                evidence: format!("Permitiu espeto decisivo: {ev}"),
            });
        }
    }

    // B) Verifica também se já existe garfo/cravada/espeto estático na posição após o lance.
    if !found_pin {
        if let Some(ev) = detect_pin_against(board_after, mover) {
            if detect_pin_against(board_before, mover).is_none() {
                found_pin = true;
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::Pin,
                    confidence: 0.85,
                    evidence: format!("Peça entrou em cravada: {ev}"),
                });
            }
        }
    }
    if !found_skewer {
        if let Some(ev) = detect_skewer_against(board_after, mover) {
            if detect_skewer_against(board_before, mover).is_none() {
                found_skewer = true;
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::Skewer,
                    confidence: 0.85,
                    evidence: format!("Posição exposta a espeto: {ev}"),
                });
            }
        }
    }

    // C) Verifica tática perdida na melhor alternativa do próprio jogador (`best_alt_pv_uci[0]`).
    if let Some(alt_first) = best_alt_pv_uci
        .first()
        .and_then(|uci| parse_uci_move(board_before, uci).ok())
        .filter(|mv| board_before.is_legal(*mv))
    {
        if !found_fork {
            if let Some(ev) = detect_fork_on_move(board_before, alt_first, mover) {
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::Fork,
                    confidence: 0.90,
                    evidence: format!("Deixou escapar garfo vencedor: {ev}"),
                });
            }
        }
        if !found_discovered {
            if let Some(ev) = detect_discovered_attack_on_move(board_before, alt_first, mover) {
                motifs.push(DetectedTacticalMotif {
                    kind: TacticalMotifKind::DiscoveredAttack,
                    confidence: 0.89,
                    evidence: format!("Deixou escapar ataque descoberto: {ev}"),
                });
            }
        }
        let mut after_alt = board_before.clone();
        after_alt.play_unchecked(alt_first);
        if !found_pin {
            if let Some(ev) = detect_pin_against(&after_alt, opponent) {
                if detect_pin_against(board_before, opponent).is_none() {
                    motifs.push(DetectedTacticalMotif {
                        kind: TacticalMotifKind::Pin,
                        confidence: 0.86,
                        evidence: format!("Deixou escapar cravada forte: {ev}"),
                    });
                }
            }
        }
        if !found_skewer {
            if let Some(ev) = detect_skewer_against(&after_alt, opponent) {
                if detect_skewer_against(board_before, opponent).is_none() {
                    motifs.push(DetectedTacticalMotif {
                        kind: TacticalMotifKind::Skewer,
                        confidence: 0.86,
                        evidence: format!("Deixou escapar espeto forte: {ev}"),
                    });
                }
            }
        }
    }

    motifs
}

/// Verifica se executar `mv` pela cor `attacker` cria um garfo real sobre ≥ 2 alvos valiosos de `!attacker`.
pub fn detect_fork_on_move(board_before: &Board, mv: Move, attacker: Color) -> Option<String> {
    if !board_before.is_legal(mv) {
        return None;
    }
    let moving_piece = board_before.piece_on(mv.from)?;
    let mut after = board_before.clone();
    after.play_unchecked(mv);
    let landed_piece = after.piece_on(mv.to).unwrap_or(moving_piece);
    let landed_val = piece_value_cp(landed_piece);
    let victim = !attacker;

    // Verifica se a peça que aplica o garfo não pode ser capturada de graça por peça mais barata sem xeque.
    let victim_king = after.king(victim);
    let attacks = piece_attacks(&after, mv.to, landed_piece, attacker);
    let gives_check = !(attacks & victim_king.bitboard()).is_empty();

    let mut targets: Vec<(Square, Piece)> = Vec::new();
    for sq in attacks & after.colors(victim) {
        let Some(target_piece) = after.piece_on(sq) else {
            continue;
        };
        if target_piece == Piece::Pawn {
            continue;
        }
        let target_val = piece_value_cp(target_piece);
        let defenders = attackers_to(&after, sq, victim).len();
        // Alvo legítimo de garfo: Rei, peça de valor superior, ou peça indefesa (valor >= 300).
        if target_piece == Piece::King || target_val > landed_val || defenders == 0 {
            targets.push((sq, target_piece));
        }
    }

    if targets.len() >= 2 {
        // Evita falso positivo se a peça que chegou na casa está totalmente indefesa e atacada sem xeque (salvo se um dos alvos for o Rei).
        let attacker_defenders = attackers_to(&after, mv.to, attacker).len();
        let enemy_cheapest = lowest_attacker_value(&after, mv.to, victim);
        let safe_enough = gives_check
            || enemy_cheapest.is_none()
            || (attacker_defenders > 0 && enemy_cheapest.is_some_and(|c| c >= landed_val));
        if !safe_enough {
            return None;
        }
        let desc = targets
            .iter()
            .take(3)
            .map(|(sq, p)| format!("{} em {sq}", piece_name_pt(*p)))
            .collect::<Vec<_>>()
            .join(" e ");
        return Some(format!(
            "{} em {} ataca simultaneamente {desc}.",
            piece_name_pt(landed_piece),
            mv.to
        ));
    }
    None
}

/// Detecta cravada ativa contra uma peça de `victim`: um deslizante inimigo alinha-se em raio com
/// uma peça de `victim` na frente e uma peça estritamente mais valiosa (ou Rei) atrás, sem bloqueios entre elas.
pub fn detect_pin_against(board: &Board, victim: Color) -> Option<String> {
    let attacker = !victim;
    let occ = board.occupied();
    let victim_bb = board.colors(victim);
    let attacker_bb = board.colors(attacker);

    for slider_piece in [Piece::Bishop, Piece::Rook, Piece::Queen] {
        for slider_sq in attacker_bb & board.pieces(slider_piece) {
            let direct_attacks = slider_rays(slider_piece, slider_sq, occ);
            for front_sq in direct_attacks & victim_bb {
                let Some(front_piece) = board.piece_on(front_sq) else {
                    continue;
                };
                if front_piece == Piece::King || front_piece == Piece::Pawn {
                    continue;
                }
                // Remove a peça da frente para descobrir o que existe imediatamente atrás no mesmo raio.
                let occ_without_front = occ ^ front_sq.bitboard();
                let xray_attacks = slider_rays(slider_piece, slider_sq, occ_without_front)
                    & get_line_rays(slider_sq, front_sq)
                    & !direct_attacks
                    & !front_sq.bitboard();
                for back_sq in xray_attacks & victim_bb {
                    // Garante que `front_sq` está estritamente entre `slider_sq` e `back_sq`.
                    if (get_between_rays(slider_sq, back_sq) & front_sq.bitboard()).is_empty() {
                        continue;
                    }
                    let Some(back_piece) = board.piece_on(back_sq) else {
                        continue;
                    };
                    let front_val = piece_value_cp(front_piece);
                    let back_val = piece_value_cp(back_piece);
                    if back_piece == Piece::King || back_val > front_val + 150 {
                        let pin_type = if back_piece == Piece::King {
                            "cravada absoluta"
                        } else {
                            "cravada relativa"
                        };
                        return Some(format!(
                            "{} em {} aplica {pin_type} sobre {} em {} diante de {} em {}.",
                            piece_name_pt(slider_piece),
                            slider_sq,
                            piece_name_pt(front_piece),
                            front_sq,
                            piece_name_pt(back_piece),
                            back_sq
                        ));
                    }
                }
            }
        }
    }
    None
}

/// Detecta espeto ativo contra `victim`: deslizante inimigo ataca peça de alto valor (Rei/Dama/Torre)
/// alinhada com outra peça valiosa (valor >= 300) diretamente atrás no mesmo raio.
pub fn detect_skewer_against(board: &Board, victim: Color) -> Option<String> {
    let attacker = !victim;
    let occ = board.occupied();
    let victim_bb = board.colors(victim);
    let attacker_bb = board.colors(attacker);

    for slider_piece in [Piece::Bishop, Piece::Rook, Piece::Queen] {
        for slider_sq in attacker_bb & board.pieces(slider_piece) {
            let direct_attacks = slider_rays(slider_piece, slider_sq, occ);
            for front_sq in direct_attacks & victim_bb {
                let Some(front_piece) = board.piece_on(front_sq) else {
                    continue;
                };
                if !matches!(front_piece, Piece::King | Piece::Queen | Piece::Rook) {
                    continue;
                }
                let occ_without_front = occ ^ front_sq.bitboard();
                let xray_attacks = slider_rays(slider_piece, slider_sq, occ_without_front)
                    & get_line_rays(slider_sq, front_sq)
                    & !direct_attacks
                    & !front_sq.bitboard();
                for back_sq in xray_attacks & victim_bb {
                    if (get_between_rays(slider_sq, back_sq) & front_sq.bitboard()).is_empty() {
                        continue;
                    }
                    let Some(back_piece) = board.piece_on(back_sq) else {
                        continue;
                    };
                    let front_val = piece_value_cp(front_piece);
                    let back_val = piece_value_cp(back_piece);
                    if front_val > back_val && back_val >= 300 {
                        let slider_val = piece_value_cp(slider_piece);
                        // O espeto exige que a peça da frente seja forçada a sair (Rei ou peça mais valiosa que o atacante ou indefesa).
                        let front_forced = front_piece == Piece::King
                            || front_val > slider_val
                            || attackers_to(board, front_sq, victim).is_empty();
                        if front_forced {
                            return Some(format!(
                                "{} em {} espeta {} em {} expondo {} em {}.",
                                piece_name_pt(slider_piece),
                                slider_sq,
                                piece_name_pt(front_piece),
                                front_sq,
                                piece_name_pt(back_piece),
                                back_sq
                            ));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Detecta ataque descoberto gerado ao mover uma peça de `mv.from` para `mv.to`:
/// um deslizante aliado (diferente da peça movida) passa a atacar o Rei ou peça inimiga valiosa
/// através da casa `mv.from` que acabou de ser desocupada.
pub fn detect_discovered_attack_on_move(
    board_before: &Board,
    mv: Move,
    attacker: Color,
) -> Option<String> {
    if !board_before.is_legal(mv) {
        return None;
    }
    let mut after = board_before.clone();
    after.play_unchecked(mv);
    let victim = !attacker;
    let victim_bb = after.colors(victim);
    let attacker_bb = after.colors(attacker);

    for slider_piece in [Piece::Bishop, Piece::Rook, Piece::Queen] {
        for slider_sq in attacker_bb & after.pieces(slider_piece) {
            if slider_sq == mv.to {
                continue;
            }
            let attacks_before = slider_rays(slider_piece, slider_sq, board_before.occupied());
            let attacks_after = slider_rays(slider_piece, slider_sq, after.occupied());
            let newly_exposed = (attacks_after & !attacks_before) & victim_bb;
            for target_sq in newly_exposed {
                // Confirma geometricamente que `mv.from` estava no segmento entre o deslizante e o alvo.
                if (get_between_rays(slider_sq, target_sq) & mv.from.bitboard()).is_empty() {
                    continue;
                }
                let Some(target_piece) = after.piece_on(target_sq) else {
                    continue;
                };
                if target_piece == Piece::King
                    || piece_value_cp(target_piece) >= 320
                    || attackers_to(&after, target_sq, victim).is_empty()
                {
                    let kind_label = if target_piece == Piece::King {
                        "xeque descoberto"
                    } else {
                        "ataque descoberto"
                    };
                    return Some(format!(
                        "Saída de {} libera {kind_label} de {} em {} contra {} em {}.",
                        mv.from,
                        piece_name_pt(slider_piece),
                        slider_sq,
                        piece_name_pt(target_piece),
                        target_sq
                    ));
                }
            }
        }
    }
    None
}

fn slider_rays(piece: Piece, sq: Square, occ: BitBoard) -> BitBoard {
    match piece {
        Piece::Bishop => get_bishop_moves(sq, occ),
        Piece::Rook => get_rook_moves(sq, occ),
        Piece::Queen => get_bishop_moves(sq, occ) | get_rook_moves(sq, occ),
        _ => BitBoard::EMPTY,
    }
}

fn replay_prefix(board: &Board, pv_uci: &[String], max_plies: usize) -> Option<Board> {
    let mut cur = board.clone();
    for uci in pv_uci.iter().take(max_plies) {
        let mv = parse_uci_move(&cur, uci).ok()?;
        if !cur.is_legal(mv) {
            break;
        }
        cur.play_unchecked(mv);
    }
    Some(cur)
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
