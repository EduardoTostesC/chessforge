use std::path::Path;

use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board, Color, File, Move, Piece, Rank,
};
use rusqlite::{params, OptionalExtension};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    persistence::{connect, db_error},
    AppResult,
};

use super::schema::{ConvertChessNotationRequest, NotationConversionView};

pub const PGN_PREFERENCE_NOTICE: &str = "Prefira arquivos PGN fornecidos pelo usuário quando disponíveis, pois são mais confiáveis do que conversão ou extração automática de texto/PDF. Todo resultado convertido requer revisão humana antes de publicação.";

fn normalize_figurines_and_pt_san(tok: &str) -> String {
    let mut s = tok
        .replace('♔', "K")
        .replace('♕', "Q")
        .replace('♖', "R")
        .replace('♗', "B")
        .replace('♘', "N")
        .replace('♚', "K")
        .replace('♛', "Q")
        .replace('♜', "R")
        .replace('♝', "B")
        .replace('♞', "N")
        .replace('×', "x")
        .replace(['–', '—', '−'], "-")
        .replace("0-0-0", "O-O-O")
        .replace("0-0", "O-O");

    // Se a primeira letra for peça em português (D, T, C, R), converte para SAN em inglês
    // (evitando confundir coluna d com Dama: 'D' maiúsculo é Dama, 'd' minúsculo é coluna d)
    if let Some(first) = s.chars().next() {
        let repl = match first {
            'D' => Some("Q"),
            'T' => Some("R"),
            'C' => Some("N"),
            'R' if s.len() >= 2 && s.chars().nth(1).is_some_and(|c| c != '-') => Some("K"),
            _ => None,
        };
        if let Some(en) = repl {
            let mut rest = s.chars();
            rest.next();
            s = format!("{en}{}", rest.as_str());
        }
    }
    s
}

fn desc_file_candidates_en(code: &str) -> Vec<File> {
    match code {
        "QR" => vec![File::A],
        "QN" | "QKT" => vec![File::B],
        "QB" => vec![File::C],
        "Q" => vec![File::D],
        "K" => vec![File::E],
        "KB" => vec![File::F],
        "KN" | "KKT" => vec![File::G],
        "KR" => vec![File::H],
        "R" => vec![File::A, File::H],
        "N" | "KT" => vec![File::B, File::G],
        "B" => vec![File::C, File::F],
        _ => vec![],
    }
}

fn desc_file_candidates_pt(code: &str) -> Vec<File> {
    match code {
        "TD" => vec![File::A],
        "CD" => vec![File::B],
        "BD" => vec![File::C],
        "D" => vec![File::D],
        "R" => vec![File::E],
        "BR" => vec![File::F],
        "CR" => vec![File::G],
        "TR" => vec![File::H],
        "T" => vec![File::A, File::H],
        "C" => vec![File::B, File::G],
        "B" => vec![File::C, File::F],
        _ => vec![],
    }
}

fn desc_piece_en(code: &str) -> Option<(Piece, Option<bool>)> {
    // Option<bool>: Some(true) = kingside piece, Some(false) = queenside piece
    match code {
        "P" => Some((Piece::Pawn, None)),
        "N" | "KT" => Some((Piece::Knight, None)),
        "KN" | "KKT" => Some((Piece::Knight, Some(true))),
        "QN" | "QKT" => Some((Piece::Knight, Some(false))),
        "B" => Some((Piece::Bishop, None)),
        "KB" => Some((Piece::Bishop, Some(true))),
        "QB" => Some((Piece::Bishop, Some(false))),
        "R" => Some((Piece::Rook, None)),
        "KR" => Some((Piece::Rook, Some(true))),
        "QR" => Some((Piece::Rook, Some(false))),
        "Q" => Some((Piece::Queen, None)),
        "K" => Some((Piece::King, None)),
        _ => None,
    }
}

fn desc_piece_pt(code: &str) -> Option<(Piece, Option<bool>)> {
    match code {
        "P" => Some((Piece::Pawn, None)),
        "C" => Some((Piece::Knight, None)),
        "CR" => Some((Piece::Knight, Some(true))),
        "CD" => Some((Piece::Knight, Some(false))),
        "B" => Some((Piece::Bishop, None)),
        "BR" => Some((Piece::Bishop, Some(true))),
        "BD" => Some((Piece::Bishop, Some(false))),
        "T" => Some((Piece::Rook, None)),
        "TR" => Some((Piece::Rook, Some(true))),
        "TD" => Some((Piece::Rook, Some(false))),
        "D" => Some((Piece::Queen, None)),
        "R" => Some((Piece::King, None)),
        _ => None,
    }
}

fn relative_rank(side: Color, n: u8) -> Option<Rank> {
    if !(1..=8).contains(&n) {
        return None;
    }
    let idx = if side == Color::White { n - 1 } else { 8 - n };
    Rank::try_index(idx as usize)
}

fn collect_legal_moves(board: &Board) -> Vec<Move> {
    let mut out = Vec::new();
    board.generate_moves(|piece_moves| {
        for mv in piece_moves {
            out.push(mv);
        }
        false
    });
    out
}

/// Resolve um lance em notação descritiva histórica (Inglês: `P-K4`, `Kt-KB3`, `B-B4`, `PxP`,
/// `BxKt`, `Castles`; Português: `P-4R`, `C-3BR`, `B-4BD`, `PxP`, `O-O`) usando a lista exata
/// de lances legais de `cozy-chess`. Retorna `(Option<Move>, Option<aviso_ambiguidade>)`.
fn resolve_descriptive_move(
    board: &Board,
    raw_tok: &str,
    portuguese: bool,
) -> (Option<Move>, Option<String>) {
    let cleaned = raw_tok
        .replace(['–', '—', '−'], "-")
        .replace('×', "x")
        .trim_end_matches(['!', '?', '+', '#'])
        .to_owned();
    let up = cleaned
        .trim_end_matches("ch")
        .trim_end_matches("CH")
        .trim_end_matches("e.p.")
        .trim_end_matches("ep")
        .to_ascii_uppercase();

    // Roque descritivo
    if matches!(up.as_str(), "O-O" | "0-0" | "CASTLES" | "CASTLES(K)") {
        if let Ok(mv) = parse_san_move(board, "O-O") {
            return (Some(mv), None);
        }
    }
    if matches!(
        up.as_str(),
        "O-O-O" | "0-0-0" | "CASTLES(Q)" | "CASTLES(QR)"
    ) {
        if let Ok(mv) = parse_san_move(board, "O-O-O") {
            return (Some(mv), None);
        }
    }

    let legal = collect_legal_moves(board);
    let side = board.side_to_move();

    // 1. Movimento sem captura com hífen: ex. "P-K4", "Kt-KB3", "P-4R", "C-3BR"
    if let Some((lhs, rhs)) = up.split_once('-') {
        let piece_opt = if portuguese {
            desc_piece_pt(lhs).or_else(|| desc_piece_en(lhs))
        } else {
            desc_piece_en(lhs).or_else(|| desc_piece_pt(lhs))
        };
        let Some((piece, _wing)) = piece_opt else {
            return (None, None);
        };

        // Extrai dígito da fileira (pode estar no fim como "K4" ou no início em PT como "4R")
        let (rank_digit, file_code) = if let Some(last) = rhs.chars().last() {
            if last.is_ascii_digit() {
                (last.to_digit(10).unwrap_or(0) as u8, &rhs[..rhs.len() - 1])
            } else if let Some(first) = rhs.chars().next() {
                if first.is_ascii_digit() {
                    (first.to_digit(10).unwrap_or(0) as u8, &rhs[1..])
                } else {
                    (0, "")
                }
            } else {
                (0, "")
            }
        } else {
            (0, "")
        };

        let Some(target_rank) = relative_rank(side, rank_digit) else {
            return (None, None);
        };
        let mut target_files = if portuguese {
            desc_file_candidates_pt(file_code)
        } else {
            desc_file_candidates_en(file_code)
        };
        if target_files.is_empty() {
            target_files = if portuguese {
                desc_file_candidates_en(file_code)
            } else {
                desc_file_candidates_pt(file_code)
            };
        }
        if target_files.is_empty() {
            return (None, None);
        }

        let matches: Vec<Move> = legal
            .into_iter()
            .filter(|mv| {
                board.piece_on(mv.from) == Some(piece)
                    && mv.to.rank() == target_rank
                    && target_files.contains(&mv.to.file())
                    && board.piece_on(mv.to).is_none()
            })
            .collect();

        return match matches.len() {
            1 => (Some(matches[0]), None),
            n if n > 1 => (
                Some(matches[0]),
                Some(format!(
                    "Token descritivo ambíguo '{raw_tok}' ({n} lances legais compatíveis); escolhido {} — revisão humana obrigatória.",
                    move_to_san(board, matches[0])
                )),
            ),
            _ => (None, None),
        };
    }

    // 2. Captura descritiva com 'X': ex. "PxP", "KtxP", "BxKt", "QxB", "CxP"
    if let Some((lhs, rhs)) = up.split_once('X') {
        let atk = if portuguese {
            desc_piece_pt(lhs).or_else(|| desc_piece_en(lhs))
        } else {
            desc_piece_en(lhs).or_else(|| desc_piece_pt(lhs))
        };
        let tgt = if portuguese {
            desc_piece_pt(rhs).or_else(|| desc_piece_en(rhs))
        } else {
            desc_piece_en(rhs).or_else(|| desc_piece_pt(rhs))
        };
        let (Some((atk_piece, _)), Some((tgt_piece, _))) = (atk, tgt) else {
            return (None, None);
        };

        let matches: Vec<Move> = legal
            .into_iter()
            .filter(|mv| {
                if board.piece_on(mv.from) != Some(atk_piece) {
                    return false;
                }
                if board.piece_on(mv.to) == Some(tgt_piece) {
                    return true;
                }
                // Captura en passant (peão x peão em casa vazia)
                atk_piece == Piece::Pawn
                    && tgt_piece == Piece::Pawn
                    && mv.from.file() != mv.to.file()
                    && board.piece_on(mv.to).is_none()
            })
            .collect();

        return match matches.len() {
            1 => (Some(matches[0]), None),
            n if n > 1 => (
                Some(matches[0]),
                Some(format!(
                    "Captura descritiva ambígua '{raw_tok}' ({n} capturas legais possíveis); escolhido {} — revisão humana obrigatória.",
                    move_to_san(board, matches[0])
                )),
            ),
            _ => (None, None),
        };
    }

    (None, None)
}

fn extract_embedded_fens(raw: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in raw.lines() {
        let trimmed = line
            .trim()
            .trim_start_matches("[FEN \"")
            .trim_start_matches("FEN:")
            .trim()
            .trim_end_matches("\"]")
            .trim();
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() == 6
            && parts[0].matches('/').count() == 7
            && trimmed.parse::<Board>().is_ok()
            && !found.contains(&trimmed.to_owned())
        {
            found.push(trimmed.to_owned());
        }
    }
    found
}

/// Converte notação enxadrística (algébrica SAN/PT/figurinha ou descritiva histórica EN/PT,
/// preservando comentários `{...}`, símbolos e diagramas FEN embutidos) em PGN validado via
/// `cozy-chess`, sinalizando ambiguidades e exigindo revisão humana antes de qualquer uso editorial.
pub fn convert_chess_notation(
    db_path: &Path,
    req: ConvertChessNotationRequest,
) -> AppResult<NotationConversionView> {
    let kind = req.source_notation_kind.trim().to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "algebraic_pgn" | "descriptive_english" | "descriptive_portuguese" | "mixed_text_extract"
    ) {
        return Err(
            "Tipo de notação inválido (use algebraic_pgn, descriptive_english, descriptive_portuguese ou mixed_text_extract)."
                .into(),
        );
    }

    let extracted_fens = extract_embedded_fens(&req.raw_input);
    let initial_fen_str = req
        .start_fen
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| extracted_fens.first().map(String::as_str))
        .unwrap_or("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");

    let mut board: Board = initial_fen_str
        .parse()
        .map_err(|_| format!("FEN inicial inválido para conversão: '{initial_fen_str}'."))?;

    let mut warnings: Vec<String> = Vec::new();
    let mut moves_san: Vec<String> = Vec::new();
    let mut moves_uci: Vec<String> = Vec::new();
    let mut pgn_tokens: Vec<String> = Vec::new();

    // Remove cabeçalhos PGN [...] para tokenizar corpo preservando comentários {...}
    let body_lines: Vec<&str> = req
        .raw_input
        .lines()
        .filter(|l| {
            let t = l.trim();
            !(t.starts_with('[') && t.ends_with(']'))
        })
        .collect();
    let body = body_lines.join(" ");

    let mut idx = 0usize;
    let bytes = body.as_bytes();
    let mut ply_num = 0usize;
    let prefer_pt_desc = kind == "descriptive_portuguese";

    while idx < bytes.len() {
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() {
            break;
        }
        // Comentário entre chaves { ... }
        if bytes[idx] == b'{' {
            let start = idx;
            idx += 1;
            while idx < bytes.len() && bytes[idx] != b'}' {
                idx += 1;
            }
            if idx < bytes.len() {
                idx += 1;
            }
            let comment = body[start..idx].trim();
            if !comment.is_empty() {
                pgn_tokens.push(comment.to_owned());
            }
            continue;
        }
        // Variante entre parênteses ( ... ) — preservada como nota para revisão humana
        if bytes[idx] == b'(' {
            let start = idx;
            let mut depth = 0usize;
            while idx < bytes.len() {
                if bytes[idx] == b'(' {
                    depth += 1;
                } else if bytes[idx] == b')' {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        idx += 1;
                        break;
                    }
                }
                idx += 1;
            }
            let var_raw = body[start..idx].trim();
            pgn_tokens.push(format!("{{Variante detectada (revisar): {var_raw}}}"));
            warnings.push(format!(
                "Variante entre parênteses preservada como nota para conferência humana: {var_raw}"
            ));
            continue;
        }

        let start = idx;
        while idx < bytes.len()
            && !bytes[idx].is_ascii_whitespace()
            && bytes[idx] != b'{'
            && bytes[idx] != b'('
        {
            idx += 1;
        }
        let raw_tok = body[start..idx].trim();
        if raw_tok.is_empty() || matches!(raw_tok, "1-0" | "0-1" | "1/2-1/2" | "*") {
            continue;
        }
        // Símbolos de avaliação isolados (ex.: ±, ∓, +-, $1)
        if matches!(raw_tok, "±" | "∓" | "+-" | "-+" | "+=" | "=+" | "=")
            || raw_tok.starts_with('$')
        {
            pgn_tokens.push(format!("{{Avaliação: {raw_tok}}}"));
            continue;
        }

        let stripped = raw_tok
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
            .trim_end_matches([';', ',']);
        if stripped.is_empty() {
            continue;
        }

        // Captura sufixo de anotação (!, ?, !!, !?)
        let clean_move_part = stripped.trim_end_matches(['!', '?']);
        let nag_suffix = &stripped[clean_move_part.len()..];

        let norm_san = normalize_figurines_and_pt_san(clean_move_part);
        let resolved_move: Option<Move> = if matches!(
            kind.as_str(),
            "descriptive_english" | "descriptive_portuguese"
        ) {
            let (dmv, dwarn) = resolve_descriptive_move(&board, clean_move_part, prefer_pt_desc);
            if let Some(w) = dwarn {
                warnings.push(w);
            }
            dmv.or_else(|| parse_san_move(&board, &norm_san).ok())
                .or_else(|| parse_uci_move(&board, &norm_san.to_ascii_lowercase()).ok())
        } else {
            parse_san_move(&board, &norm_san)
                .ok()
                .or_else(|| parse_uci_move(&board, &norm_san.to_ascii_lowercase()).ok())
                .or_else(|| {
                    let (dmv, dwarn) = resolve_descriptive_move(&board, clean_move_part, false);
                    if let Some(w) = dwarn {
                        warnings.push(w);
                    }
                    dmv
                })
        };

        if let Some(mv) = resolved_move {
            if board.is_legal(mv) {
                let san = move_to_san(&board, mv);
                let uci = move_to_standard_uci(&board, mv);
                if ply_num.is_multiple_of(2) {
                    pgn_tokens.push(format!("{}.", (ply_num / 2) + 1));
                }
                pgn_tokens.push(format!("{san}{nag_suffix}"));
                moves_san.push(san);
                moves_uci.push(uci);
                board.play_unchecked(mv);
                ply_num += 1;
            } else {
                warnings.push(format!(
                    "Token '{raw_tok}' resultou em lance ilegal na posição atual (ply {}) — interrompido para revisão humana.",
                    ply_num + 1
                ));
                break;
            }
        } else {
            warnings.push(format!(
                "Token não reconhecido ou ilegal '{raw_tok}' no ply {} — requer revisão humana.",
                ply_num + 1
            ));
        }
    }

    let converted_pgn =
        if initial_fen_str != "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1" {
            format!(
                "[SetUp \"1\"]\n[FEN \"{initial_fen_str}\"]\n\n{}",
                pgn_tokens.join(" ")
            )
        } else {
            pgn_tokens.join(" ")
        };

    let resulting_fen = board.to_string();
    let mut persisted_id: Option<i64> = None;

    if req.persist {
        let conn = connect(db_path)?;
        let now = now_ms();
        let fens_json = serde_json::to_string(&extracted_fens).unwrap_or_else(|_| "[]".into());
        let warns_json = serde_json::to_string(&warnings).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO library_notation_conversions (
                pdf_id, page_number, source_notation_kind, raw_input, converted_pgn,
                extracted_fens_json, warnings_json, human_reviewed, reviewer_notes,
                created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, '', ?8, ?8)",
            params![
                req.pdf_id,
                req.page_number,
                kind,
                req.raw_input,
                converted_pgn,
                fens_json,
                warns_json,
                now
            ],
        )
        .map_err(db_error)?;
        persisted_id = Some(conn.last_insert_rowid());
    }

    Ok(NotationConversionView {
        id: persisted_id,
        pdf_id: req.pdf_id,
        page_number: req.page_number,
        source_notation_kind: kind,
        raw_input: req.raw_input,
        converted_pgn,
        moves_san,
        moves_uci,
        resulting_fen,
        extracted_fens,
        warnings,
        requires_human_review: true,
        human_reviewed: false,
        reviewer_notes: String::new(),
        pgn_preference_notice: PGN_PREFERENCE_NOTICE.to_owned(),
    })
}

pub fn approve_notation_conversion(
    db_path: &Path,
    conversion_id: i64,
    edited_pgn: &str,
    reviewer_notes: &str,
) -> AppResult<NotationConversionView> {
    let conn = connect(db_path)?;
    #[allow(clippy::type_complexity)]
    let row: Option<(Option<String>, Option<i64>, String, String, String, String)> = conn
        .query_row(
            "SELECT pdf_id, page_number, source_notation_kind, raw_input, extracted_fens_json, warnings_json
             FROM library_notation_conversions WHERE id = ?1",
            params![conversion_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (pdf_id, page_number, kind, raw_input, fens_json, warns_json) =
        row.ok_or_else(|| format!("Conversão de notação #{conversion_id} não encontrada."))?;

    // Revalida o PGN revisado pelo humano via cozy-chess!
    let (_root, ucis, sans, fens) = super::catalog_seed::verify_and_replay_game_pgn(edited_pgn)?;
    let resulting_fen = fens
        .last()
        .cloned()
        .unwrap_or_else(|| "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into());
    let now = now_ms();

    conn.execute(
        "UPDATE library_notation_conversions
         SET converted_pgn = ?1, human_reviewed = 1, reviewer_notes = ?2, updated_at_ms = ?3
         WHERE id = ?4",
        params![edited_pgn.trim(), reviewer_notes.trim(), now, conversion_id],
    )
    .map_err(db_error)?;

    Ok(NotationConversionView {
        id: Some(conversion_id),
        pdf_id,
        page_number,
        source_notation_kind: kind,
        raw_input,
        converted_pgn: edited_pgn.trim().to_owned(),
        moves_san: sans,
        moves_uci: ucis,
        resulting_fen,
        extracted_fens: serde_json::from_str(&fens_json).unwrap_or_default(),
        warnings: serde_json::from_str(&warns_json).unwrap_or_default(),
        requires_human_review: false,
        human_reviewed: true,
        reviewer_notes: reviewer_notes.trim().to_owned(),
        pgn_preference_notice: PGN_PREFERENCE_NOTICE.to_owned(),
    })
}
