pub mod curriculum;
pub mod evaluator;
pub mod generator;
pub mod lichess_import;

use cozy_chess::{Board, Color, Piece};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LICHESS_PUZZLES_SOURCE_URL: &str = "https://database.lichess.org/#puzzles";
pub const LICHESS_PUZZLES_DOWNLOAD_URL: &str =
    "https://database.lichess.org/lichess_db_puzzle.csv.zst";
pub const LICHESS_PUZZLES_LICENSE: &str = "CC0-1.0";
pub const LICHESS_PUZZLES_FORMAT: &str = "CSV / Zstandard (.csv, .csv.zst)";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EquivalentMove {
    pub move_uci: String,
    pub move_san: String,
    pub win_pct_diff: f64,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcademyExercise {
    pub id: i64,
    pub external_key: String,
    pub source_kind: String,
    pub source_attribution: String,
    pub source_license: String,
    pub source_url: String,
    pub source_game_id: Option<i64>,
    pub source_ply: Option<i64>,
    pub title: String,
    pub prompt_fen: String,
    pub setup_fen: String,
    pub setup_move_uci: String,
    pub setup_move_san: String,
    pub pos_key: String,
    pub player_color: String,
    pub solution_uci: Vec<String>,
    pub solution_san: Vec<String>,
    pub equivalent_first_moves: Vec<EquivalentMove>,
    pub category: String,
    pub phase: String,
    pub themes: Vec<String>,
    pub error_pattern: String,
    pub endgame_type: String,
    pub opening_eco: String,
    pub opening_tags: String,
    pub difficulty_rating: i32,
    pub popularity: i32,
    pub pedagogical_score: f64,
    pub priority_score: f64,
    pub objective: String,
    pub explanation: String,
    pub hint_text: String,
    pub srs_state: String,
    pub srs_stability: f64,
    pub srs_difficulty: f64,
    pub srs_reps: u32,
    pub srs_lapses: u32,
    pub srs_due_at_ms: i64,
    pub srs_scheduled_days: f64,
    pub is_due: bool,
    pub srs_algo_version: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LichessDatasetMetadata {
    pub source_url: String,
    pub download_url: String,
    pub license: String,
    pub format: String,
    pub notes: String,
    pub local_lichess_count: usize,
    pub local_own_game_count: usize,
    pub local_curriculum_count: usize,
    pub due_reviews_count: usize,
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Classifica o tipo de final com base no material restante no tabuleiro (`cozy-chess`).
pub fn classify_endgame_type(board: &Board) -> String {
    let queens = board.pieces(Piece::Queen).len();
    let rooks = board.pieces(Piece::Rook).len();
    let bishops = board.pieces(Piece::Bishop).len();
    let knights = board.pieces(Piece::Knight).len();
    let minors = bishops + knights;
    let total_non_pawn = queens * 9 + rooks * 5 + minors * 3;

    if total_non_pawn > 14 {
        return String::new();
    }

    if queens == 0 && rooks == 0 && minors == 0 {
        return "pawn".to_owned();
    }
    if queens == 0 && minors == 0 && rooks > 0 {
        return "rook".to_owned();
    }
    if queens == 0 && rooks == 0 && minors > 0 {
        // Verifica bispos de cores opostas (1 bispo para cada lado em casas de cores distintas).
        if knights == 0 && bishops == 2 {
            let wb = board.pieces(Piece::Bishop) & board.colors(Color::White);
            let bb = board.pieces(Piece::Bishop) & board.colors(Color::Black);
            if let (Some(ws), Some(bs)) = (wb.next_square(), bb.next_square()) {
                let w_dark = ((ws.file() as u8) + (ws.rank() as u8)).is_multiple_of(2);
                let b_dark = ((bs.file() as u8) + (bs.rank() as u8)).is_multiple_of(2);
                if w_dark != b_dark {
                    return "opposite_bishops".to_owned();
                }
            }
        }
        return "minor_piece".to_owned();
    }
    if rooks == 0 && minors == 0 && queens > 0 {
        return "queen".to_owned();
    }
    if minors == 0 && queens > 0 && rooks > 0 {
        return "heavy_piece".to_owned();
    }
    "mixed_endgame".to_owned()
}

/// Infere a fase da partida a partir do material restante e dos temas/lances disponíveis.
pub fn infer_phase(board: &Board, themes: &[String], fullmove_hint: u32) -> &'static str {
    if themes.iter().any(|t| {
        let lower = t.to_ascii_lowercase();
        lower == "endgame" || lower.ends_with("endgame")
    }) {
        return "Endgame";
    }
    let queens = board.pieces(Piece::Queen).len();
    let rooks = board.pieces(Piece::Rook).len();
    let minors = (board.pieces(Piece::Bishop) | board.pieces(Piece::Knight)).len();
    let non_pawn_material = queens * 9 + rooks * 5 + minors * 3;
    if non_pawn_material <= 13 || (queens == 0 && non_pawn_material <= 16) {
        return "Endgame";
    }
    if themes.iter().any(|t| t.eq_ignore_ascii_case("opening")) || fullmove_hint <= 10 {
        return "Opening";
    }
    "Middlegame"
}
