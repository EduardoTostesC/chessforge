use cozy_chess::{util::parse_san_move, Board, Color, File, Move, Piece, Rank, Square};
use sha2::{Digest, Sha256};

use crate::{
    normalization::{extract_pgn_clocks, parse_time_control},
    persistence::pgn_tag_value,
    AppResult,
};

pub const STANDARD_START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MAX_ANALYZED_PLIES: usize = 600;

#[derive(Clone, Debug)]
pub struct ParsedGamePly {
    pub ply: usize,
    pub side: &'static str,
    pub move_uci: String,
    pub move_san: String,
    pub fen_before: String,
    pub fen_after: String,
    pub halfmove_before: u32,
    pub halfmove_after: u32,
    pub history_fingerprint_before: String,
    pub history_fingerprint_after: String,
    pub clock_sec: Option<f64>,
    pub time_spent_sec: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct ParsedGame {
    pub root_fen: String,
    pub plies: Vec<ParsedGamePly>,
    pub uci_moves: Vec<String>,
    pub increment_sec: Option<i64>,
}

/// Extrai os 4 primeiros campos de uma FEN (posição, lado a jogar, roque, en passant).
pub fn positional_fen_key(fen: &str) -> String {
    fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

/// Extrai o relógio de meio-lances (5º campo da FEN) para preservação da regra dos 50 lances.
pub fn fen_halfmove_clock(fen: &str) -> u32 {
    fen.split_whitespace()
        .nth(4)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Calcula uma impressão digital determinística do segmento irreversível atual (desde o último
/// lance de peão ou captura), preservando repetição tripla e contagens de ocorrência de posições.
pub fn compute_history_fingerprint(irreversible_positions: &[String]) -> String {
    let mut counts: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    for pos in irreversible_positions {
        *counts.entry(pos.as_str()).or_insert(0) += 1;
    }
    let mut hasher = Sha256::new();
    for (pos, count) in counts {
        hasher.update(pos.as_bytes());
        hasher.update(b":");
        hasher.update(count.to_string().as_bytes());
        hasher.update(b"\n");
    }
    hex_bytes(&hasher.finalize())
}

/// Calcula a impressão digital de histórico para uma posição arbitrária a partir de `root_fen` e lances UCI.
pub fn fingerprint_from_uci_history(
    fen: &str,
    root_fen: Option<&str>,
    moves: &[String],
) -> AppResult<(String, u32, String)> {
    let target_pos = positional_fen_key(fen);
    let target_halfmove = fen_halfmove_clock(fen);
    let Some(root) = root_fen.filter(|_| !moves.is_empty()) else {
        let seg = vec![target_pos.clone()];
        return Ok((
            target_pos,
            target_halfmove,
            compute_history_fingerprint(&seg),
        ));
    };

    let mut board = crate::engine::validate_fen(root)?;
    let mut segment = vec![positional_fen_key(root)];
    for uci in moves {
        let mv = cozy_chess::util::parse_uci_move(&board, uci)
            .map_err(|_| "Lance UCI inválido no histórico para geração de chave de cache.")?;
        let irreversible = is_irreversible_move(&board, mv);
        board
            .try_play(mv)
            .map_err(|_| "Lance ilegal no histórico para geração de chave de cache.")?;
        let key = positional_fen_key(&board.to_string());
        if irreversible {
            segment.clear();
        }
        segment.push(key);
    }
    Ok((
        target_pos,
        target_halfmove,
        compute_history_fingerprint(&segment),
    ))
}

fn is_irreversible_move(board: &Board, mv: Move) -> bool {
    let piece = board.piece_on(mv.from);
    if piece == Some(Piece::Pawn) {
        return true;
    }
    if board.piece_on(mv.to).is_some() {
        return true;
    }
    false
}

/// Converte um lance UCI válido (ou lance `cozy_chess::Move`) em notação UCI padrão (ex: `e1g1` para roque).
pub fn move_to_standard_uci(board: &Board, mv: Move) -> String {
    let mut to = mv.to;
    // Em cozy-chess, roques são codificados como rei -> torre (Chess960). Convertemos para UCI clássico.
    if board.piece_on(mv.from) == Some(Piece::King)
        && board.color_on(mv.to) == Some(board.side_to_move())
        && board.piece_on(mv.to) == Some(Piece::Rook)
    {
        let rank = mv.from.rank();
        to = if mv.to.file() > mv.from.file() {
            Square::new(File::G, rank)
        } else {
            Square::new(File::C, rank)
        };
    }
    let promo = match mv.promotion {
        Some(Piece::Queen) => "q",
        Some(Piece::Rook) => "r",
        Some(Piece::Bishop) => "b",
        Some(Piece::Knight) => "n",
        _ => "",
    };
    format!("{}{}{}", mv.from, to, promo)
}

/// Converte um lance UCI na posição informada para SAN legível em português/padrão internacional (K/Q/R/B/N).
pub fn uci_to_san(board: &Board, uci: &str) -> Option<String> {
    let mv = cozy_chess::util::parse_uci_move(board, uci).ok()?;
    if !board.is_legal(mv) {
        return None;
    }
    Some(move_to_san(board, mv))
}

pub fn move_to_san(board: &Board, mv: Move) -> String {
    if !board.is_legal(mv) {
        return mv.to_string();
    }
    let side = board.side_to_move();
    let piece = board.piece_on(mv.from).unwrap_or(Piece::Pawn);

    // Roque
    if piece == Piece::King
        && board.color_on(mv.to) == Some(side)
        && board.piece_on(mv.to) == Some(Piece::Rook)
    {
        let base = if mv.to.file() > mv.from.file() {
            "O-O"
        } else {
            "O-O-O"
        };
        let mut next = board.clone();
        next.play_unchecked(mv);
        return format!("{base}{}", check_suffix(&next));
    }

    let is_ep =
        piece == Piece::Pawn && mv.from.file() != mv.to.file() && board.piece_on(mv.to).is_none();
    let is_capture = is_ep || board.color_on(mv.to) == Some(!side);

    let mut san = String::new();
    if piece == Piece::Pawn {
        if is_capture {
            san.push(file_char(mv.from.file()));
            san.push('x');
        }
        san.push_str(&mv.to.to_string());
        if let Some(promo) = mv.promotion {
            san.push('=');
            san.push(piece_letter(promo));
        }
    } else {
        san.push(piece_letter(piece));
        // Desambiguação entre peças legais iguais que chegam à mesma casa.
        let mut ambiguous_from = Vec::new();
        board.generate_moves(|moves| {
            for candidate in moves {
                if candidate.from != mv.from
                    && candidate.to == mv.to
                    && board.piece_on(candidate.from) == Some(piece)
                {
                    ambiguous_from.push(candidate.from);
                }
            }
            false
        });
        if !ambiguous_from.is_empty() {
            let same_file = ambiguous_from.iter().any(|sq| sq.file() == mv.from.file());
            let same_rank = ambiguous_from.iter().any(|sq| sq.rank() == mv.from.rank());
            if !same_file {
                san.push(file_char(mv.from.file()));
            } else if !same_rank {
                san.push(rank_char(mv.from.rank()));
            } else {
                san.push(file_char(mv.from.file()));
                san.push(rank_char(mv.from.rank()));
            }
        }
        if is_capture {
            san.push('x');
        }
        san.push_str(&mv.to.to_string());
    }

    let mut next = board.clone();
    next.play_unchecked(mv);
    san.push_str(check_suffix(&next));
    san
}

fn check_suffix(board: &Board) -> &'static str {
    if board.checkers().is_empty() {
        return "";
    }
    if board.status() == cozy_chess::GameStatus::Won {
        "#"
    } else {
        "+"
    }
}

fn piece_letter(piece: Piece) -> char {
    match piece {
        Piece::King => 'K',
        Piece::Queen => 'Q',
        Piece::Rook => 'R',
        Piece::Bishop => 'B',
        Piece::Knight => 'N',
        Piece::Pawn => 'P',
    }
}

fn file_char(file: File) -> char {
    (b'a' + file as u8) as char
}

fn rank_char(rank: Rank) -> char {
    (b'1' + rank as u8) as char
}

/// Formata uma sequência de lances UCI (PV) em SAN legível a partir de uma FEN.
pub fn format_pv_san(fen: &str, pv: &[String], max_moves: usize) -> String {
    let Ok(mut board) = crate::engine::validate_fen(fen) else {
        return String::new();
    };
    let mut fullmove = fen
        .split_whitespace()
        .nth(5)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);
    let mut parts = Vec::new();
    for (idx, uci) in pv.iter().take(max_moves).enumerate() {
        let Ok(mv) = cozy_chess::util::parse_uci_move(&board, uci) else {
            break;
        };
        if !board.is_legal(mv) {
            break;
        }
        let san = move_to_san(&board, mv);
        if board.side_to_move() == Color::White {
            parts.push(format!("{fullmove}. {san}"));
        } else {
            if idx == 0 {
                parts.push(format!("{fullmove}... {san}"));
            } else {
                parts.push(san);
            }
            fullmove += 1;
        }
        if board.try_play(mv).is_err() {
            break;
        }
    }
    parts.join(" ")
}

/// Analisa um PGN completo da linha principal usando `cozy-chess`, mantendo validação defensiva
/// de posições, contadores de 50 lances, segmento de repetição e relógios `[%clk ...]`.
pub fn parse_pgn_mainline(pgn: &str) -> AppResult<ParsedGame> {
    if let Some(variant) = pgn_tag_value(pgn, "Variant") {
        let lower = variant.trim().to_ascii_lowercase();
        if !matches!(lower.as_str(), "" | "standard" | "chess" | "normal") {
            return Err("Apenas partidas de xadrez clássico podem ser analisadas.".into());
        }
    }

    let root_fen = match pgn_tag_value(pgn, "FEN") {
        Some(fen) if !fen.trim().is_empty() => {
            crate::engine::validate_fen(fen.trim())?;
            fen.trim().to_owned()
        }
        _ => STANDARD_START_FEN.to_owned(),
    };

    let tc_raw = pgn_tag_value(pgn, "TimeControl").unwrap_or_default();
    let parsed_tc = parse_time_control(&tc_raw, "pgn");
    let increment_sec = parsed_tc.increment_sec.map(i64::from);

    let (_, clocks_json) = extract_pgn_clocks(pgn);
    let clock_strings: Vec<String> = if clocks_json.is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(&clocks_json).unwrap_or_default()
    };
    let clocks: Vec<Option<f64>> = clock_strings
        .iter()
        .map(|raw| parse_clock_to_seconds(raw))
        .collect();

    let san_tokens = extract_mainline_san_tokens(pgn);
    if san_tokens.len() > MAX_ANALYZED_PLIES {
        return Err("A partida excede o limite máximo de 600 meios-lances para análise.".into());
    }

    let mut board = crate::engine::validate_fen(&root_fen)?;
    let mut halfmove = fen_halfmove_clock(&root_fen);
    let mut fullmove = root_fen
        .split_whitespace()
        .nth(5)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);

    let mut current_fen = root_fen.clone();
    let mut segment = vec![positional_fen_key(&current_fen)];
    let mut current_fp = compute_history_fingerprint(&segment);

    let mut plies = Vec::with_capacity(san_tokens.len());
    let mut uci_moves = Vec::with_capacity(san_tokens.len());

    let mut last_white_clock: Option<f64> = None;
    let mut last_black_clock: Option<f64> = None;

    for (idx, raw_san) in san_tokens.iter().enumerate() {
        let cleaned = raw_san.trim_end_matches(['!', '?']);
        let mv = parse_san_move(&board, cleaned).map_err(|_| {
            format!(
                "Lance SAN inválido na linha principal (meio-lance {}): {raw_san}",
                idx + 1
            )
        })?;
        let side_color = board.side_to_move();
        let side = if side_color == Color::White {
            "white"
        } else {
            "black"
        };
        let uci = move_to_standard_uci(&board, mv);
        let canonical_san = move_to_san(&board, mv);
        let irreversible = is_irreversible_move(&board, mv);

        let fen_before = current_fen.clone();
        let halfmove_before = halfmove;
        let fp_before = current_fp.clone();

        board.try_play(mv).map_err(|_| {
            format!(
                "Lance ilegal na posição do meio-lance {}: {raw_san}",
                idx + 1
            )
        })?;

        if irreversible {
            halfmove = 0;
            segment.clear();
        } else {
            halfmove = halfmove.saturating_add(1);
        }
        if side_color == Color::Black {
            fullmove = fullmove.saturating_add(1);
        }

        let pos_after = positional_fen_key(&board.to_string());
        let fen_after = format!("{pos_after} {halfmove} {fullmove}");
        segment.push(pos_after);
        let fp_after = compute_history_fingerprint(&segment);

        let clock_sec = clocks.get(idx).copied().flatten();
        let time_spent_sec = match (side_color, clock_sec) {
            (Color::White, Some(cur)) => {
                let spent = last_white_clock
                    .map(|prev| (prev + increment_sec.unwrap_or(0) as f64 - cur).max(0.0));
                last_white_clock = Some(cur);
                spent
            }
            (Color::Black, Some(cur)) => {
                let spent = last_black_clock
                    .map(|prev| (prev + increment_sec.unwrap_or(0) as f64 - cur).max(0.0));
                last_black_clock = Some(cur);
                spent
            }
            _ => None,
        };

        uci_moves.push(uci.clone());
        plies.push(ParsedGamePly {
            ply: idx + 1,
            side,
            move_uci: uci,
            move_san: canonical_san,
            fen_before,
            fen_after: fen_after.clone(),
            halfmove_before,
            halfmove_after: halfmove,
            history_fingerprint_before: fp_before,
            history_fingerprint_after: fp_after.clone(),
            clock_sec,
            time_spent_sec,
        });

        current_fen = fen_after;
        current_fp = fp_after;
    }

    Ok(ParsedGame {
        root_fen,
        plies,
        uci_moves,
        increment_sec,
    })
}

fn parse_clock_to_seconds(raw: &str) -> Option<f64> {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    match parts.as_slice() {
        [h, m, s] => {
            let hours: f64 = h.parse().ok()?;
            let mins: f64 = m.parse().ok()?;
            let secs: f64 = s.parse().ok()?;
            Some(hours * 3600.0 + mins * 60.0 + secs)
        }
        [m, s] => {
            let mins: f64 = m.parse().ok()?;
            let secs: f64 = s.parse().ok()?;
            Some(mins * 60.0 + secs)
        }
        [s] => s.parse().ok(),
        _ => None,
    }
}

/// Extrai os tokens SAN da linha principal ignorando cabeçalhos `[...]`, comentários `{...}` e `;...`,
/// variantes recursivas `(...)`, NAGs `$N`, números de lance (`1.`, `1...`) e marcadores de resultado.
fn extract_mainline_san_tokens(pgn: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let bytes = pgn.as_bytes();
    let mut i = 0;
    let mut depth_parens = 0usize;
    let mut in_brace = false;
    let mut in_tag = false;
    let mut in_tag_quote = false;
    let mut in_line_comment = false;
    let mut line_start = true;
    let mut current = String::new();

    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if cur.is_empty() {
            return;
        }
        let tok = std::mem::take(cur);
        // Ignora marcadores de resultado, NAGs e números de lance.
        if matches!(tok.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*")
            || tok.starts_with('$')
            || tok.ends_with('.')
            || tok.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            return;
        }
        // Lida com casos colados como `1.e4` ou `12...Nf6`
        let stripped = tok.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        if !stripped.is_empty() && !matches!(stripped, "1-0" | "0-1" | "1/2-1/2" | "*") {
            out.push(stripped.to_owned());
        }
    };

    while i < bytes.len() {
        let ch = pgn[i..].chars().next().unwrap_or('\0');
        let step = ch.len_utf8();
        let is_nl = ch == '\n' || ch == '\r';

        if in_tag {
            if is_nl {
                in_tag = false;
                in_tag_quote = false;
                line_start = true;
            } else if ch == '\\' && in_tag_quote {
                i += step;
                if i < bytes.len() {
                    let next_ch = pgn[i..].chars().next().unwrap_or('\0');
                    i += next_ch.len_utf8();
                }
                continue;
            } else if ch == '"' {
                in_tag_quote = !in_tag_quote;
            } else if ch == ']' && !in_tag_quote {
                in_tag = false;
            }
            i += step;
            continue;
        }
        if in_brace {
            if ch == '}' {
                in_brace = false;
            }
            line_start = is_nl;
            i += step;
            continue;
        }
        if in_line_comment {
            if is_nl {
                in_line_comment = false;
                line_start = true;
            }
            i += step;
            continue;
        }

        if is_nl {
            flush(&mut current, &mut tokens);
            line_start = true;
            i += step;
            continue;
        }
        if line_start && ch == '%' {
            flush(&mut current, &mut tokens);
            in_line_comment = true;
            line_start = false;
            i += step;
            continue;
        }
        if ch == ';' {
            flush(&mut current, &mut tokens);
            in_line_comment = true;
            line_start = false;
            i += step;
            continue;
        }
        if ch == '{' {
            flush(&mut current, &mut tokens);
            in_brace = true;
            line_start = false;
            i += step;
            continue;
        }
        if ch == '[' && depth_parens == 0 {
            flush(&mut current, &mut tokens);
            in_tag = true;
            in_tag_quote = false;
            line_start = false;
            i += step;
            continue;
        }
        if ch == '(' {
            flush(&mut current, &mut tokens);
            depth_parens += 1;
            line_start = false;
            i += step;
            continue;
        }
        if ch == ')' {
            flush(&mut current, &mut tokens);
            depth_parens = depth_parens.saturating_sub(1);
            line_start = false;
            i += step;
            continue;
        }

        if depth_parens > 0 {
            line_start = false;
            i += step;
            continue;
        }

        if ch.is_ascii_whitespace() {
            flush(&mut current, &mut tokens);
        } else {
            current.push(ch);
        }
        line_start = false;
        i += step;
    }
    flush(&mut current, &mut tokens);
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pgn_with_clocks_variations_and_castling() {
        let pgn = r#"[Event "Teste"]
[TimeControl "600+5"]
[Result "*"]

1. e4 {[%clk 0:09:58]} e5 {[%clk 0:09:55]} 2. Nf3 {[%clk 0:09:50]} (2. d4 exd4) Nc6 {[%clk 0:09:40]} 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 *"#;
        let parsed = parse_pgn_mainline(pgn).unwrap();
        assert_eq!(parsed.plies.len(), 10);
        assert_eq!(parsed.plies[0].move_uci, "e2e4");
        assert_eq!(parsed.plies[8].move_uci, "e1g1");
        assert_eq!(parsed.plies[8].move_san, "O-O");
        assert_eq!(parsed.plies[0].clock_sec, Some(598.0));
        assert_eq!(parsed.plies[2].clock_sec, Some(590.0));
        // 598 + 5 - 590 = 13s gastos pelas brancas no lance 2.
        assert_eq!(parsed.plies[2].time_spent_sec, Some(13.0));
    }

    #[test]
    fn distinguishes_repetition_and_fifty_move_history_fingerprints() {
        let pgn_once = "1. Nf3 Nf6 2. Ng1 Ng8 *";
        let parsed = parse_pgn_mainline(pgn_once).unwrap();
        let initial_fp = parsed.plies[0].history_fingerprint_before.clone();
        let repeated_fp = parsed.plies[3].history_fingerprint_after.clone();
        assert_eq!(
            positional_fen_key(&parsed.plies[0].fen_before),
            positional_fen_key(&parsed.plies[3].fen_after)
        );
        // Mesmo 4-field FEN, mas halfmove (0 vs 4) e histórico de repetição diferem!
        assert_ne!(
            parsed.plies[0].halfmove_before,
            parsed.plies[3].halfmove_after
        );
        assert_ne!(initial_fp, repeated_fp);
    }
}
