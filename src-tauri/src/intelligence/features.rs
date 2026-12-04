use cozy_chess::{
    get_bishop_moves, get_king_moves, get_knight_moves, get_pawn_attacks, get_rook_moves, BitBoard,
    Board, Color, File, Piece, Rank, Square,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GamePhase {
    Opening,
    Middlegame,
    Endgame,
}

impl GamePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Middlegame => "middlegame",
            Self::Endgame => "endgame",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "opening" => Self::Opening,
            "endgame" => Self::Endgame,
            _ => Self::Middlegame,
        }
    }
}

pub fn piece_value_cp(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 320,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 10_000,
    }
}

pub fn piece_name_pt(piece: Piece) -> &'static str {
    match piece {
        Piece::Pawn => "peão",
        Piece::Knight => "cavalo",
        Piece::Bishop => "bispo",
        Piece::Rook => "torre",
        Piece::Queen => "dama",
        Piece::King => "rei",
    }
}

/// Retorna todas as casas atacadas por uma peça específica na posição `board`.
pub fn piece_attacks(board: &Board, sq: Square, piece: Piece, color: Color) -> BitBoard {
    let occ = board.occupied();
    match piece {
        Piece::Pawn => get_pawn_attacks(sq, color),
        Piece::Knight => get_knight_moves(sq),
        Piece::Bishop => get_bishop_moves(sq, occ),
        Piece::Rook => get_rook_moves(sq, occ),
        Piece::Queen => get_bishop_moves(sq, occ) | get_rook_moves(sq, occ),
        Piece::King => get_king_moves(sq),
    }
}

/// Retorna o bitboard de peças da cor `attacker` que atacam a casa `target`.
pub fn attackers_to(board: &Board, target: Square, attacker: Color) -> BitBoard {
    let occ = board.occupied();
    let own = board.colors(attacker);
    let pawns = get_pawn_attacks(target, !attacker) & board.pieces(Piece::Pawn) & own;
    let knights = get_knight_moves(target) & board.pieces(Piece::Knight) & own;
    let kings = get_king_moves(target) & board.pieces(Piece::King) & own;
    let bishops_queens = get_bishop_moves(target, occ)
        & (board.pieces(Piece::Bishop) | board.pieces(Piece::Queen))
        & own;
    let rooks_queens = get_rook_moves(target, occ)
        & (board.pieces(Piece::Rook) | board.pieces(Piece::Queen))
        & own;
    pawns | knights | kings | bishops_queens | rooks_queens
}

/// Menor valor (em centipeões) entre as peças de `attacker` que atacam `target`.
pub fn lowest_attacker_value(board: &Board, target: Square, attacker: Color) -> Option<i32> {
    let att = attackers_to(board, target, attacker);
    let mut best: Option<i32> = None;
    for sq in att {
        if let Some(piece) = board.piece_on(sq) {
            let val = piece_value_cp(piece);
            best = Some(best.map_or(val, |cur| cur.min(val)));
        }
    }
    best
}

/// Retorna o material total sem peões e sem reis de um lado (em cp).
pub fn non_pawn_material(board: &Board, color: Color) -> i32 {
    let own = board.colors(color);
    let mut sum = 0;
    for piece in [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen] {
        sum += (own & board.pieces(piece)).len() as i32 * piece_value_cp(piece);
    }
    sum
}

/// Retorna o material total (com peões, sem reis) de um lado (em cp).
pub fn total_material(board: &Board, color: Color) -> i32 {
    let own = board.colors(color);
    let pawns = (own & board.pieces(Piece::Pawn)).len() as i32 * 100;
    pawns + non_pawn_material(board, color)
}

#[derive(Clone, Debug)]
pub struct ThreatenedPiece {
    pub square: Square,
    pub piece: Piece,
    pub value_cp: i32,
    pub attackers: u32,
    pub defenders: u32,
    pub lowest_attacker_cp: i32,
    /// Verdadeiro se a peça está totalmente indefesa ou atacada por peça de valor estritamente menor.
    pub is_hanging: bool,
}

#[derive(Clone, Debug)]
pub struct KingSafetyFeatures {
    pub king_square: Square,
    pub is_castled_wing: bool,
    pub pawn_shield_count: u32,
    pub open_files_near_king: u32,
    pub king_ring_attackers: u32,
    pub in_check: bool,
}

#[derive(Clone, Debug)]
pub struct PawnStructureFeatures {
    pub pawn_count: u32,
    pub doubled_pawns: u32,
    pub isolated_pawns: u32,
    pub passed_pawns: Vec<Square>,
}

#[derive(Clone, Debug)]
pub struct ActivityFeatures {
    pub pseudo_mobility: u32,
    pub undeveloped_minors: u32,
    pub centralized_minors: u32,
}

#[derive(Clone, Debug)]
pub struct ClockFeatures {
    pub has_clock: bool,
    pub clock_sec: Option<f64>,
    pub time_spent_sec: Option<f64>,
    pub initial_time_sec: Option<i64>,
    pub increment_sec: Option<i64>,
    pub under_time_pressure: bool,
    pub rushed_move: bool,
    pub long_think: bool,
}

#[derive(Clone, Debug)]
pub struct SideFeatures {
    pub total_material_cp: i32,
    pub non_pawn_material_cp: i32,
    pub threatened_pieces: Vec<ThreatenedPiece>,
    pub hanging_pieces: Vec<ThreatenedPiece>,
    pub king_safety: KingSafetyFeatures,
    pub pawn_structure: PawnStructureFeatures,
    pub activity: ActivityFeatures,
}

#[derive(Clone, Debug)]
pub struct PositionFeatures {
    pub phase: GamePhase,
    pub ply: usize,
    pub white: SideFeatures,
    pub black: SideFeatures,
}

impl PositionFeatures {
    pub fn side(&self, color: Color) -> &SideFeatures {
        match color {
            Color::White => &self.white,
            Color::Black => &self.black,
        }
    }
}

pub fn extract_position_features(board: &Board, ply: usize) -> PositionFeatures {
    let white = extract_side_features(board, Color::White);
    let black = extract_side_features(board, Color::Black);
    let phase = detect_phase(ply, &white, &black, board);
    PositionFeatures {
        phase,
        ply,
        white,
        black,
    }
}

/// Classificação verificável de fase da partida (abertura, meio-jogo ou final):
/// - Final: material sem peões de ambos os lados <= 1300 cp, OU sem damas e total <= 2600 cp.
/// - Abertura: ply <= 20, não é final, e pelo menos 2 peças menores ainda estão na 1ª/8ª fileira ou algum rei não rocou.
/// - Meio-jogo: demais posições.
pub fn detect_phase(
    ply: usize,
    white: &SideFeatures,
    black: &SideFeatures,
    board: &Board,
) -> GamePhase {
    let queens = board.pieces(Piece::Queen).len();
    let total_np = white.non_pawn_material_cp + black.non_pawn_material_cp;
    if (white.non_pawn_material_cp <= 1300 && black.non_pawn_material_cp <= 1300)
        || (queens == 0 && total_np <= 2600)
        || total_np <= 2000
    {
        return GamePhase::Endgame;
    }
    let total_undeveloped = white.activity.undeveloped_minors + black.activity.undeveloped_minors;
    if ply <= 20
        && (total_undeveloped >= 2
            || (!white.king_safety.is_castled_wing || !black.king_safety.is_castled_wing))
    {
        return GamePhase::Opening;
    }
    GamePhase::Middlegame
}

pub fn extract_side_features(board: &Board, color: Color) -> SideFeatures {
    let total_material_cp = total_material(board, color);
    let non_pawn_material_cp = non_pawn_material(board, color);
    let threatened_pieces = extract_threatened_pieces(board, color);
    let hanging_pieces = threatened_pieces
        .iter()
        .filter(|p| p.is_hanging)
        .cloned()
        .collect();
    let king_safety = extract_king_safety(board, color);
    let pawn_structure = extract_pawn_structure(board, color);
    let activity = extract_activity(board, color);

    SideFeatures {
        total_material_cp,
        non_pawn_material_cp,
        threatened_pieces,
        hanging_pieces,
        king_safety,
        pawn_structure,
        activity,
    }
}

fn extract_threatened_pieces(board: &Board, color: Color) -> Vec<ThreatenedPiece> {
    let own = board.colors(color);
    let mut out = Vec::new();
    for piece in [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen] {
        let val = piece_value_cp(piece);
        for sq in own & board.pieces(piece) {
            let att_bb = attackers_to(board, sq, !color);
            let attackers = att_bb.len();
            if attackers == 0 {
                continue;
            }
            let defenders = attackers_to(board, sq, color).len();
            let lowest_attacker_cp = lowest_attacker_value(board, sq, !color).unwrap_or(10_000);
            let is_hanging = defenders == 0 || lowest_attacker_cp + 100 <= val;
            if is_hanging || attackers > defenders {
                out.push(ThreatenedPiece {
                    square: sq,
                    piece,
                    value_cp: val,
                    attackers,
                    defenders,
                    lowest_attacker_cp,
                    is_hanging,
                });
            }
        }
    }
    out
}

fn extract_king_safety(board: &Board, color: Color) -> KingSafetyFeatures {
    let king_sq = board.king(color);
    let back_rank = if color == Color::White {
        Rank::First
    } else {
        Rank::Eighth
    };
    let is_castled_wing = king_sq.rank() == back_rank
        && matches!(
            king_sq.file(),
            File::G | File::H | File::A | File::B | File::C
        );

    let own_pawns = board.colors(color) & board.pieces(Piece::Pawn);
    let all_pawns = board.pieces(Piece::Pawn);
    let k_file = king_sq.file() as usize;
    let file_min = k_file.saturating_sub(1);
    let file_max = (k_file + 1).min(7);

    let shield_ranks: &[Rank] = if color == Color::White {
        &[Rank::Second, Rank::Third]
    } else {
        &[Rank::Seventh, Rank::Sixth]
    };

    let mut pawn_shield_count = 0u32;
    let mut open_files_near_king = 0u32;

    for f_idx in file_min..=file_max {
        let file = File::index(f_idx);
        let file_bb = file.bitboard();
        if (own_pawns & file_bb).is_empty() {
            open_files_near_king += 1;
        } else {
            let has_shield = shield_ranks
                .iter()
                .any(|&r| !(own_pawns & file_bb & r.bitboard()).is_empty());
            if has_shield {
                pawn_shield_count += 1;
            }
        }
        // Silencia warning de unused caso all_pawns seja refinado futuramente.
        let _ = all_pawns;
    }

    let king_ring = get_king_moves(king_sq) | king_sq.bitboard();
    let mut enemy_attackers_bb = BitBoard::EMPTY;
    for ring_sq in king_ring {
        enemy_attackers_bb |= attackers_to(board, ring_sq, !color);
    }
    let in_check = !attackers_to(board, king_sq, !color).is_empty();

    KingSafetyFeatures {
        king_square: king_sq,
        is_castled_wing,
        pawn_shield_count,
        open_files_near_king,
        king_ring_attackers: enemy_attackers_bb.len(),
        in_check,
    }
}

fn extract_pawn_structure(board: &Board, color: Color) -> PawnStructureFeatures {
    let own_pawns = board.colors(color) & board.pieces(Piece::Pawn);
    let enemy_pawns = board.colors(!color) & board.pieces(Piece::Pawn);
    let pawn_count = own_pawns.len();

    let mut doubled_pawns = 0u32;
    let mut isolated_pawns = 0u32;
    let mut passed_pawns = Vec::new();

    for f_idx in 0..8 {
        let file_bb = File::index(f_idx).bitboard();
        let on_file = (own_pawns & file_bb).len();
        if on_file > 1 {
            doubled_pawns += on_file - 1;
        }
        if on_file > 0 {
            let adj_left = if f_idx > 0 {
                File::index(f_idx - 1).bitboard()
            } else {
                BitBoard::EMPTY
            };
            let adj_right = if f_idx < 7 {
                File::index(f_idx + 1).bitboard()
            } else {
                BitBoard::EMPTY
            };
            if (own_pawns & (adj_left | adj_right)).is_empty() {
                isolated_pawns += on_file;
            }
        }
    }

    for sq in own_pawns {
        if is_passed_pawn(sq, color, enemy_pawns) {
            passed_pawns.push(sq);
        }
    }

    PawnStructureFeatures {
        pawn_count,
        doubled_pawns,
        isolated_pawns,
        passed_pawns,
    }
}

fn is_passed_pawn(sq: Square, color: Color, enemy_pawns: BitBoard) -> bool {
    let f = sq.file() as usize;
    let r = sq.rank() as usize;
    let mut span_files = File::index(f).bitboard();
    if f > 0 {
        span_files |= File::index(f - 1).bitboard();
    }
    if f < 7 {
        span_files |= File::index(f + 1).bitboard();
    }
    let mut ahead_ranks = BitBoard::EMPTY;
    if color == Color::White {
        for next_r in (r + 1)..8 {
            ahead_ranks |= Rank::index(next_r).bitboard();
        }
    } else {
        for next_r in 0..r {
            ahead_ranks |= Rank::index(next_r).bitboard();
        }
    }
    (enemy_pawns & span_files & ahead_ranks).is_empty()
}

fn extract_activity(board: &Board, color: Color) -> ActivityFeatures {
    let own = board.colors(color);
    let back_rank = if color == Color::White {
        Rank::First
    } else {
        Rank::Eighth
    };
    let center_squares: BitBoard = [
        Square::D4,
        Square::E4,
        Square::D5,
        Square::E5,
        Square::C3,
        Square::F3,
        Square::C6,
        Square::F6,
    ]
    .into_iter()
    .fold(BitBoard::EMPTY, |acc, s| acc | s.bitboard());

    let mut pseudo_mobility = 0u32;
    let mut undeveloped_minors = 0u32;
    let mut centralized_minors = 0u32;

    for piece in [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen] {
        for sq in own & board.pieces(piece) {
            let attacks = piece_attacks(board, sq, piece, color) & !own;
            pseudo_mobility += attacks.len();
            if matches!(piece, Piece::Knight | Piece::Bishop) {
                if sq.rank() == back_rank {
                    undeveloped_minors += 1;
                }
                if !(sq.bitboard() & center_squares).is_empty() {
                    centralized_minors += 1;
                }
            }
        }
    }

    ActivityFeatures {
        pseudo_mobility,
        undeveloped_minors,
        centralized_minors,
    }
}

/// Extrai indicadores objetivos de relógio e pressão de tempo sem inferir fatores psicológicos.
pub fn extract_clock_features(
    clock_sec: Option<f64>,
    time_spent_sec: Option<f64>,
    initial_time_sec: Option<i64>,
    increment_sec: Option<i64>,
) -> ClockFeatures {
    let has_clock = clock_sec.is_some();
    let pressure_threshold = initial_time_sec
        .filter(|&v| v > 0)
        .map(|init| (init as f64 * 0.10).clamp(15.0, 120.0))
        .unwrap_or(30.0);

    let under_time_pressure = clock_sec.is_some_and(|rem| rem <= pressure_threshold);

    let ample_clock = match (clock_sec, initial_time_sec) {
        (Some(rem), Some(init)) if init > 0 => rem > (init as f64) * 0.25,
        (Some(rem), _) => rem > 60.0,
        _ => false,
    };
    let rushed_move = ample_clock && time_spent_sec.is_some_and(|spent| spent <= 2.0);

    let long_threshold = initial_time_sec
        .filter(|&v| v > 0)
        .map(|init| (init as f64 * 0.12).clamp(25.0, 300.0))
        .unwrap_or(45.0);
    let long_think = time_spent_sec.is_some_and(|spent| spent >= long_threshold);

    ClockFeatures {
        has_clock,
        clock_sec,
        time_spent_sec,
        initial_time_sec,
        increment_sec,
        under_time_pressure,
        rushed_move,
        long_think,
    }
}
