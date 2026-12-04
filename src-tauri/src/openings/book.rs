use cozy_chess::{util::parse_san_move, Board, Color, Piece, Rank, Square};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::OnceLock};

use crate::{
    analysis::pgn_parser::{move_to_standard_uci, STANDARD_START_FEN},
    engine::validate_fen,
    AppResult,
};

pub const OPENINGS_DATASET_SOURCE: &str = "https://github.com/lichess-org/chess-openings";
pub const OPENINGS_DATASET_COMMIT: &str = "48a8c0e733facfdc9a3723fe882e51ec28014074";
pub const OPENINGS_DATASET_LICENSE: &str = "CC0-1.0";
pub const OPENINGS_INDEX_VERSION: &str = "lichess-eco-48a8c0e-v1";

const TSV_A: &str = include_str!("../../data/lichess-openings/a.tsv");
const TSV_B: &str = include_str!("../../data/lichess-openings/b.tsv");
const TSV_C: &str = include_str!("../../data/lichess-openings/c.tsv");
const TSV_D: &str = include_str!("../../data/lichess-openings/d.tsv");
const TSV_E: &str = include_str!("../../data/lichess-openings/e.tsv");

/// Chave canônica de equivalência posicional para **repertórios e transposições de abertura**.
///
/// Regra documentada:
/// - Considera exclusivamente os 4 campos posicionais normalizados pelo `cozy-chess`:
///   1) disposição das peças, 2) lado a jogar, 3) direitos de roque, 4) casa de *en passant*
///      (mantida apenas quando existe captura *en passant* legal, conforme normalização do `cozy-chess`).
/// - Ignora `halfmove_clock`, `fullmove_number` e a ordem anterior dos lances para permitir
///   reconhecimento exato de transposições em árvores de repertório e no explorador de aberturas.
/// - **IMPORTANTE:** esta chave NÃO é usada no cache de análise da engine Stockfish
///   (`position_eval_cache`), que exige `halfmove_clock` exato e `history_fingerprint` do
///   segmento irreversível para preservar regra dos 50 lances e repetição tripla.
pub fn repertoire_pos_key(board: &Board) -> String {
    let fen = board.to_string();
    let mut parts = fen.split_whitespace();
    let pieces = parts.next().unwrap_or_default();
    let side = parts.next().unwrap_or_default();
    let castling = parts.next().unwrap_or("-");

    let mut ep_field = "-".to_owned();
    if let Some(ep_file) = board.en_passant() {
        let ep_rank = match board.side_to_move() {
            Color::White => Rank::Sixth,
            Color::Black => Rank::Third,
        };
        let ep_sq = Square::new(ep_file, ep_rank);
        let pawns = board.pieces(Piece::Pawn) & board.colors(board.side_to_move());
        let mut has_legal_ep = false;
        board.generate_moves_for(pawns, |moves| {
            if moves.to.has(ep_sq) {
                has_legal_ep = true;
                return true;
            }
            false
        });
        if has_legal_ep {
            ep_field = ep_sq.to_string();
        }
    }

    format!("{pieces} {side} {castling} {ep_field}")
}

/// Calcula a `repertoire_pos_key` canônica a partir de uma string FEN validada.
pub fn repertoire_pos_key_from_fen(fen: &str) -> AppResult<String> {
    let board = validate_fen(fen)?;
    Ok(repertoire_pos_key(&board))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningEntry {
    pub eco: String,
    pub full_name: String,
    pub opening_name: String,
    pub variation: String,
    pub subvariation: String,
    pub pos_key: String,
    pub pgn: String,
    pub uci_moves: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningMatch {
    pub eco: String,
    pub full_name: String,
    pub opening_name: String,
    pub variation: String,
    pub subvariation: String,
    pub book_ply: usize,
    pub matched_by_transposition: bool,
    pub pos_key: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningDatasetMetadata {
    pub source: String,
    pub commit: String,
    pub license: String,
    pub version: String,
    pub entry_count: usize,
    pub unique_positions: usize,
}

pub struct OpeningBook {
    by_pos_key: HashMap<String, OpeningEntry>,
    by_moves: HashMap<Vec<String>, OpeningEntry>,
    entry_count: usize,
}

static BOOK: OnceLock<OpeningBook> = OnceLock::new();

pub fn opening_book() -> &'static OpeningBook {
    BOOK.get_or_init(OpeningBook::load_embedded)
}

impl OpeningBook {
    fn load_embedded() -> Self {
        let mut by_pos_key: HashMap<String, OpeningEntry> = HashMap::with_capacity(4200);
        let mut by_moves: HashMap<Vec<String>, OpeningEntry> = HashMap::with_capacity(4200);
        let mut entry_count = 0usize;

        for tsv in [TSV_A, TSV_B, TSV_C, TSV_D, TSV_E] {
            for (idx, line) in tsv.lines().enumerate() {
                if idx == 0 || line.trim().is_empty() {
                    continue;
                }
                let mut cols = line.split('\t');
                let Some(eco) = cols.next().map(str::trim) else {
                    continue;
                };
                let Some(full_name) = cols.next().map(str::trim) else {
                    continue;
                };
                let Some(pgn) = cols.next().map(str::trim) else {
                    continue;
                };
                if eco.is_empty() || full_name.is_empty() || pgn.is_empty() {
                    continue;
                }
                let Ok((pos_key, uci_moves)) = replay_tsv_pgn(pgn) else {
                    continue;
                };
                let (opening_name, variation, subvariation) = split_opening_name(full_name);
                let entry = OpeningEntry {
                    eco: eco.to_owned(),
                    full_name: full_name.to_owned(),
                    opening_name,
                    variation,
                    subvariation,
                    pos_key: pos_key.clone(),
                    pgn: pgn.to_owned(),
                    uci_moves: uci_moves.clone(),
                };
                entry_count += 1;
                by_moves.entry(uci_moves).or_insert_with(|| entry.clone());
                // Em colisões de transposição dentro da própria base ECO, preserva o registro
                // canônico mais curto ou primeiro listado em ordem ECO.
                by_pos_key.entry(pos_key).or_insert(entry);
            }
        }

        Self {
            by_pos_key,
            by_moves,
            entry_count,
        }
    }

    pub fn metadata(&self) -> OpeningDatasetMetadata {
        OpeningDatasetMetadata {
            source: OPENINGS_DATASET_SOURCE.to_owned(),
            commit: OPENINGS_DATASET_COMMIT.to_owned(),
            license: OPENINGS_DATASET_LICENSE.to_owned(),
            version: OPENINGS_INDEX_VERSION.to_owned(),
            entry_count: self.entry_count,
            unique_positions: self.by_pos_key.len(),
        }
    }

    pub fn lookup_by_pos_key(&self, pos_key: &str) -> Option<&OpeningEntry> {
        self.by_pos_key.get(pos_key)
    }

    pub fn entry_count(&self) -> usize {
        self.entry_count
    }

    pub fn count_matching_keywords(&self, keywords: &[&str]) -> usize {
        self.by_moves
            .values()
            .filter(|e| {
                let low = e.full_name.to_ascii_lowercase();
                keywords
                    .iter()
                    .any(|k| low.contains(&k.to_ascii_lowercase()))
            })
            .count()
    }

    pub fn lookup_by_fen(&self, fen: &str) -> Option<&OpeningEntry> {
        let pos_key = repertoire_pos_key_from_fen(fen).ok()?;
        self.lookup_by_pos_key(&pos_key)
    }

    /// Identifica a abertura mais específica atingida em uma sequência de lances UCI,
    /// reconhecendo tanto ordem exata quanto transposições posicionais.
    pub fn identify_from_uci(&self, root_fen: &str, uci_moves: &[String]) -> Option<OpeningMatch> {
        let start_fen = if root_fen.trim().is_empty() {
            STANDARD_START_FEN
        } else {
            root_fen.trim()
        };
        let mut board = validate_fen(start_fen).ok()?;
        let is_standard_root = repertoire_pos_key(&board) == repertoire_pos_key(&Board::default());

        let mut best: Option<OpeningMatch> = None;
        let mut prefix: Vec<String> = Vec::with_capacity(uci_moves.len().min(40));

        for (idx, uci) in uci_moves.iter().take(40).enumerate() {
            let Ok(mv) = cozy_chess::util::parse_uci_move(&board, uci) else {
                break;
            };
            if !board.is_legal(mv) {
                break;
            }
            let canonical_uci = move_to_standard_uci(&board, mv);
            board.play_unchecked(mv);
            prefix.push(canonical_uci);

            let pos_key = repertoire_pos_key(&board);
            if is_standard_root {
                if let Some(exact) = self.by_moves.get(&prefix) {
                    best = Some(OpeningMatch {
                        eco: exact.eco.clone(),
                        full_name: exact.full_name.clone(),
                        opening_name: exact.opening_name.clone(),
                        variation: exact.variation.clone(),
                        subvariation: exact.subvariation.clone(),
                        book_ply: idx + 1,
                        matched_by_transposition: false,
                        pos_key,
                    });
                    continue;
                }
            }
            if let Some(transposed) = self.by_pos_key.get(&pos_key) {
                best = Some(OpeningMatch {
                    eco: transposed.eco.clone(),
                    full_name: transposed.full_name.clone(),
                    opening_name: transposed.opening_name.clone(),
                    variation: transposed.variation.clone(),
                    subvariation: transposed.subvariation.clone(),
                    book_ply: idx + 1,
                    matched_by_transposition: true,
                    pos_key,
                });
            }
        }
        best
    }
}

/// Divide o nome oficial do `lichess-org/chess-openings` em `(abertura, variante, subvariante)`.
/// Exemplo: `"Sicilian Defense: Najdorf Variation, English Attack"` ->
/// `("Sicilian Defense", "Najdorf Variation", "English Attack")`.
pub fn split_opening_name(full_name: &str) -> (String, String, String) {
    let trimmed = full_name.trim();
    let Some((opening, rest)) = trimmed.split_once(':') else {
        return (trimmed.to_owned(), String::new(), String::new());
    };
    let rest = rest.trim();
    if let Some((variation, subvariation)) = rest.split_once(',') {
        (
            opening.trim().to_owned(),
            variation.trim().to_owned(),
            subvariation.trim().to_owned(),
        )
    } else {
        (opening.trim().to_owned(), rest.to_owned(), String::new())
    }
}

fn replay_tsv_pgn(pgn: &str) -> AppResult<(String, Vec<String>)> {
    let mut board = Board::default();
    let mut uci_moves = Vec::new();
    for raw in pgn.split_whitespace() {
        let token = raw.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        if token.is_empty() {
            continue;
        }
        let mv = parse_san_move(&board, token)
            .map_err(|_| format!("Lance inválido na base ECO: {token}"))?;
        let uci = move_to_standard_uci(&board, mv);
        board
            .try_play(mv)
            .map_err(|_| format!("Lance ilegal na base ECO: {token}"))?;
        uci_moves.push(uci);
    }
    Ok((repertoire_pos_key(&board), uci_moves))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_full_official_lichess_openings_and_detects_transposition() {
        let book = opening_book();
        let meta = book.metadata();
        assert!(
            meta.entry_count >= 3500,
            "esperadas >= 3500 aberturas oficiais, obtidas {}",
            meta.entry_count
        );
        assert_eq!(meta.license, "CC0-1.0");

        // Ordem padrão da Nimzo-Índia: 1. d4 Nf6 2. c4 e6 3. Nc3 Bb4
        let standard = book
            .identify_from_uci(
                STANDARD_START_FEN,
                &[
                    "d2d4".into(),
                    "g8f6".into(),
                    "c2c4".into(),
                    "e7e6".into(),
                    "b1c3".into(),
                    "f8b4".into(),
                ],
            )
            .unwrap();
        assert_eq!(standard.eco, "E20");
        assert!(!standard.matched_by_transposition);

        // Transposição via Inglesa: 1. c4 e6 2. Nc3 Nf6 3. d4 Bb4 -> mesma posição E20!
        let transposed = book
            .identify_from_uci(
                STANDARD_START_FEN,
                &[
                    "c2c4".into(),
                    "e7e6".into(),
                    "b1c3".into(),
                    "g8f6".into(),
                    "d2d4".into(),
                    "f8b4".into(),
                ],
            )
            .unwrap();
        assert_eq!(transposed.eco, "E20");
        assert_eq!(transposed.pos_key, standard.pos_key);
        assert!(transposed.matched_by_transposition);
        assert_eq!(transposed.opening_name, "Nimzo-Indian Defense");
    }

    #[test]
    fn splits_opening_variation_and_subvariation() {
        assert_eq!(
            split_opening_name("Sicilian Defense: Najdorf Variation, English Attack"),
            (
                "Sicilian Defense".to_owned(),
                "Najdorf Variation".to_owned(),
                "English Attack".to_owned()
            )
        );
        assert_eq!(
            split_opening_name("French Defense: Winawer Variation"),
            (
                "French Defense".to_owned(),
                "Winawer Variation".to_owned(),
                String::new()
            )
        );
    }

    #[test]
    fn normalizes_pseudo_en_passant_but_preserves_legal_en_passant() {
        let book = opening_book();
        // 1. e4 e6 2. d4 d5 (d6 é pseudo-en-passant sem captura legal)
        // vs 1. d4 d5 2. e4 e6 (sem en passant) -> MESMA chave de transposição!
        let m1 = book
            .identify_from_uci(
                STANDARD_START_FEN,
                &["e2e4".into(), "e7e6".into(), "d2d4".into(), "d7d5".into()],
            )
            .unwrap();
        let m2 = book
            .identify_from_uci(
                STANDARD_START_FEN,
                &["d2d4".into(), "d7d5".into(), "e2e4".into(), "e7e6".into()],
            )
            .unwrap();
        assert_eq!(m1.pos_key, m2.pos_key);
        assert!(m1.pos_key.ends_with(" -"));

        // 1. e4 c5 2. e5 d5 -> captura en passant exd6 É legal, logo preserva d6!
        let mut board = Board::default();
        for san in ["e4", "c5", "e5", "d5"] {
            let mv = parse_san_move(&board, san).unwrap();
            board.play_unchecked(mv);
        }
        assert!(repertoire_pos_key(&board).ends_with(" d6"));
    }
}
