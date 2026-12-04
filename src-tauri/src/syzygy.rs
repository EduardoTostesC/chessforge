use cozy_chess::{util::parse_uci_move, Board, Color, GameStatus, Move, Piece, Square};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

/// Assinaturas mágicas oficiais dos arquivos binários Syzygy (4 primeiros bytes):
/// - `.rtbw` (WDL): 71 E8 23 5D
/// - `.rtbz` (DTZ): D7 66 0C A5
pub const SYZYGY_WDL_MAGIC: [u8; 4] = [0x71, 0xE8, 0x23, 0x5D];
pub const SYZYGY_DTZ_MAGIC: [u8; 4] = [0xD7, 0x66, 0x0C, 0xA5];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyzygySettings {
    pub paths: Vec<String>,
    pub probe_limit: u8,
    pub fifty_move_rule: bool,
}

impl Default for SyzygySettings {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            probe_limit: 5,
            fifty_move_rule: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyzygyPackPreset {
    pub id: String,
    pub label: String,
    pub max_pieces: u8,
    pub approx_size: String,
    pub recommended_for: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyzygyInventory {
    pub settings: SyzygySettings,
    pub valid_wdl_files: usize,
    pub valid_dtz_files: usize,
    pub invalid_files: usize,
    pub missing_dtz_companions: usize,
    pub max_pieces_installed: u8,
    pub pieces_breakdown: BTreeMap<u8, usize>,
    pub total_bytes: u64,
    pub installed_signatures: Vec<String>,
    pub recommended_packs: Vec<SyzygyPackPreset>,
    pub licensing_note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyzygyWdl {
    Win,
    CursedWin,
    Draw,
    BlessedLoss,
    Loss,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyzygyMoveCandidate {
    pub move_uci: String,
    pub wdl_after: SyzygyWdl,
    pub zeroes_fifty_move_clock: bool,
    pub is_checkmate: bool,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyzygyProbeResult {
    pub fen: String,
    pub material_signature: String,
    pub piece_count: u8,
    pub castling_rights_present: bool,
    pub halfmove_clock: u32,
    pub fifty_move_rule_enabled: bool,
    pub fifty_move_rule_applies: bool,
    pub wdl: SyzygyWdl,
    /// Distância até o próximo lance que zera o relógio de 50 lances (captura ou avanço de peão),
    /// em meios-lances (positivo = vitória, negativo = derrota, 0 = empate). Distinto de mate!
    pub dtz: Option<i32>,
    /// Distância exata até o xeque-mate em lances inteiros quando conhecida (distinta de DTZ!).
    pub mate_in_moves: Option<i32>,
    pub local_table_available: bool,
    pub probe_source: String,
    pub tb_hits: Option<u64>,
    pub best_moves: Vec<SyzygyMoveCandidate>,
    pub explanation: String,
}

pub fn recommended_syzygy_packs() -> Vec<SyzygyPackPreset> {
    vec![
        SyzygyPackPreset {
            id: "syzygy-3-4".into(),
            label: "Conjunto Compacto (3–4 peças)".into(),
            max_pieces: 4,
            approx_size: "~70 MB (WDL+DTZ)".into(),
            recommended_for: "Android e notebooks com espaço limitado — cobre finais elementares essenciais.".into(),
        },
        SyzygyPackPreset {
            id: "syzygy-3-5".into(),
            label: "Conjunto Recomendado (3–5 peças)".into(),
            max_pieces: 5,
            approx_size: "~1,0 GiB (WDL+DTZ)".into(),
            recommended_for: "Equilíbrio ideal para Windows e Android com bom armazenamento — cobre torres, bispos, cavalos e peões.".into(),
        },
        SyzygyPackPreset {
            id: "syzygy-6-wdl".into(),
            label: "Conjunto Avançado (6 peças WDL)".into(),
            max_pieces: 6,
            approx_size: "~68 GiB (somente WDL) / ~150 GiB (WDL+DTZ)".into(),
            recommended_for: "Apenas desktop Windows com SSD dedicado para preparação competitiva avançada.".into(),
        },
        SyzygyPackPreset {
            id: "syzygy-7-selective".into(),
            label: "Subconjuntos Seletivos de 7 peças".into(),
            max_pieces: 7,
            approx_size: "Seleção sob demanda (base completa excede 18 TiB — nunca exigida)".into(),
            recommended_for: "Baixar somente finais específicos de interesse (ex.: KRPPvKRP), nunca o conjunto completo.".into(),
        },
    ]
}

pub fn get_syzygy_settings(db_path: &Path) -> AppResult<SyzygySettings> {
    let conn = connect(db_path)?;
    let row: Option<(String, i64, i64)> = conn
        .query_row(
            "SELECT paths_json, probe_limit, fifty_move_rule FROM syzygy_settings WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((paths_json, probe_limit, fifty)) = row else {
        return Ok(SyzygySettings::default());
    };
    let paths: Vec<String> = serde_json::from_str(&paths_json).unwrap_or_default();
    Ok(SyzygySettings {
        paths,
        probe_limit: probe_limit.clamp(3, 7) as u8,
        fifty_move_rule: fifty != 0,
    })
}

pub fn save_syzygy_settings(
    db_path: &Path,
    mut settings: SyzygySettings,
) -> AppResult<SyzygyInventory> {
    settings.paths = settings
        .paths
        .into_iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();
    settings.probe_limit = settings.probe_limit.clamp(3, 7);
    let paths_json = serde_json::to_string(&settings.paths)
        .map_err(|e| format!("Falha ao serializar caminhos Syzygy: {e}"))?;

    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO syzygy_settings (id, paths_json, probe_limit, fifty_move_rule, updated_at_ms)
         VALUES (1, ?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
            paths_json = excluded.paths_json,
            probe_limit = excluded.probe_limit,
            fifty_move_rule = excluded.fifty_move_rule,
            updated_at_ms = excluded.updated_at_ms",
        params![
            paths_json,
            i64::from(settings.probe_limit),
            i64::from(settings.fifty_move_rule),
            now_ms(),
        ],
    )
    .map_err(db_error)?;
    inspect_syzygy_inventory(db_path)
}

/// Conta peças a partir do nome canônico Syzygy (ex.: `KQvK` = 3, `KRBvKR` = 5).
pub fn count_pieces_in_signature(stem: &str) -> Option<u8> {
    let parts: Vec<&str> = stem.split('v').collect();
    if parts.len() != 2 {
        return None;
    }
    let valid_side = |s: &str| {
        !s.is_empty()
            && s.starts_with('K')
            && s.chars()
                .all(|c| matches!(c, 'K' | 'Q' | 'R' | 'B' | 'N' | 'P'))
    };
    if !valid_side(parts[0]) || !valid_side(parts[1]) {
        return None;
    }
    let total = parts[0].len() + parts[1].len();
    if (2..=7).contains(&total) {
        Some(total as u8)
    } else {
        None
    }
}

/// Gera a assinatura material canônica Syzygy de uma posição (lado mais forte à esquerda,
/// ordem `K Q R B N P`, ex.: `KQvK`, `KRvKP`).
pub fn canonical_material_signature(board: &Board) -> (String, u8) {
    let side_sig = |color: Color| -> String {
        let mut s = String::new();
        for (piece, ch) in [
            (Piece::King, 'K'),
            (Piece::Queen, 'Q'),
            (Piece::Rook, 'R'),
            (Piece::Bishop, 'B'),
            (Piece::Knight, 'N'),
            (Piece::Pawn, 'P'),
        ] {
            let count = (board.pieces(piece) & board.colors(color)).len();
            for _ in 0..count {
                s.push(ch);
            }
        }
        s
    };
    let w = side_sig(Color::White);
    let b = side_sig(Color::Black);
    let total = (w.len() + b.len()) as u8;
    // Convenção Syzygy: lado com mais peças (ou maior peso léxico) vem primeiro
    let sig = if w.len() > b.len() || (w.len() == b.len() && w >= b) {
        format!("{w}v{b}")
    } else {
        format!("{b}v{w}")
    };
    (sig, total)
}

fn verify_magic(path: &Path, expected: [u8; 4]) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 4];
    f.read_exact(&mut header).is_ok() && header == expected
}

pub fn inspect_syzygy_inventory(db_path: &Path) -> AppResult<SyzygyInventory> {
    let settings = get_syzygy_settings(db_path)?;
    let mut wdl_sigs = HashSet::new();
    let mut dtz_sigs = HashSet::new();
    let mut invalid_files = 0usize;
    let mut total_bytes = 0u64;
    let mut pieces_breakdown: BTreeMap<u8, usize> = BTreeMap::new();
    let mut max_pieces_installed = 0u8;

    for dir_str in &settings.paths {
        let dir = Path::new(dir_str);
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let ext_low = ext.to_lowercase();
            if ext_low != "rtbw" && ext_low != "rtbz" {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                invalid_files += 1;
                continue;
            };
            let Some(pieces) = count_pieces_in_signature(stem) else {
                invalid_files += 1;
                continue;
            };
            let expected_magic = if ext_low == "rtbw" {
                SYZYGY_WDL_MAGIC
            } else {
                SYZYGY_DTZ_MAGIC
            };
            if !verify_magic(&path, expected_magic) {
                invalid_files += 1;
                continue;
            }
            if let Ok(meta) = fs::metadata(&path) {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            if ext_low == "rtbw" {
                if wdl_sigs.insert(stem.to_owned()) {
                    *pieces_breakdown.entry(pieces).or_insert(0) += 1;
                    max_pieces_installed = max_pieces_installed.max(pieces);
                }
            } else {
                dtz_sigs.insert(stem.to_owned());
            }
        }
    }

    let missing_dtz_companions = wdl_sigs.difference(&dtz_sigs).count();
    let mut installed_signatures: Vec<String> = wdl_sigs.iter().cloned().collect();
    installed_signatures.sort();

    Ok(SyzygyInventory {
        settings,
        valid_wdl_files: wdl_sigs.len(),
        valid_dtz_files: dtz_sigs.len(),
        invalid_files,
        missing_dtz_companions,
        max_pieces_installed,
        pieces_breakdown,
        total_bytes,
        installed_signatures,
        recommended_packs: recommended_syzygy_packs(),
        licensing_note:
            "Arquivos Syzygy locais (.rtbw/.rtbz) permanecem fora do repositório; a consulta nativa via engine UCI externa (ex.: Stockfish) evita incorporar bibliotecas GPLv3 ao binário principal do ChessForge."
                .into(),
    })
}

/// Classifica WDL levando em conta a regra FIDE dos 50 lances (`halfmove_clock + |dtz| > 100`).
/// - Vitória teórica que exige > 100 meios-lances sem captura/avanço de peão torna-se `CursedWin` (empate).
/// - Derrota teórica que o defensor consegue estender além de 100 meios-lances torna-se `BlessedLoss` (empate).
pub fn classify_wdl_with_fifty_move_rule(
    raw_wdl: SyzygyWdl,
    dtz: Option<i32>,
    halfmove_clock: u32,
    fifty_move_rule_enabled: bool,
) -> (SyzygyWdl, bool) {
    if !fifty_move_rule_enabled {
        return (raw_wdl, false);
    }
    if halfmove_clock >= 100 {
        return (SyzygyWdl::Draw, true);
    }
    if let Some(d) = dtz {
        let needed = halfmove_clock as i32 + d.abs();
        if needed > 100 {
            return match raw_wdl {
                SyzygyWdl::Win => (SyzygyWdl::CursedWin, true),
                SyzygyWdl::Loss => (SyzygyWdl::BlessedLoss, true),
                other => (other, false),
            };
        }
    }
    (raw_wdl, false)
}

fn is_insufficient_material(board: &Board) -> bool {
    let total = board.occupied().len();
    if total == 2 {
        return true; // K vs K
    }
    if total == 3 {
        let knights = board.pieces(Piece::Knight).len();
        let bishops = board.pieces(Piece::Bishop).len();
        return knights == 1 || bishops == 1; // KNvK ou KBvK
    }
    if total == 4 {
        let wb = board.pieces(Piece::Bishop) & board.colors(Color::White);
        let bb = board.pieces(Piece::Bishop) & board.colors(Color::Black);
        if wb.len() == 1 && bb.len() == 1 {
            let sq_w = wb.next_square().unwrap();
            let sq_b = bb.next_square().unwrap();
            let color_of = |sq: Square| ((sq.file() as u8) + (sq.rank() as u8)) % 2;
            return color_of(sq_w) == color_of(sq_b);
        }
    }
    false
}

fn move_zeroes_clock(board: &Board, mv: Move) -> bool {
    board.piece_on(mv.from) == Some(Piece::Pawn) || board.piece_on(mv.to).is_some()
}

/// Consulta uma posição final com verificação completa de FEN, assinatura material,
/// inventário Syzygy local, engine UCI configurada (quando aplicável), oráculo exato
/// de finais elementares e diferenciação explícita entre WDL, DTZ, mate e regra dos 50 lances.
pub fn probe_syzygy_position(
    db_path: &Path,
    fen: &str,
    fifty_move_rule_override: Option<bool>,
) -> AppResult<SyzygyProbeResult> {
    let board = validate_fen(fen)?;
    let inventory = inspect_syzygy_inventory(db_path)?;
    let fifty_enabled = fifty_move_rule_override.unwrap_or(inventory.settings.fifty_move_rule);

    let (material_signature, piece_count) = canonical_material_signature(&board);
    // Lê o relógio real de 50 lances diretamente do 5º campo da FEN validada
    // (`validate_fen` normaliza os contadores internos para `0 1` no Board retornado).
    let halfmove_clock: u32 = fen
        .split_whitespace()
        .nth(4)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let castling_rights_present = {
        let w = board.castle_rights(Color::White);
        let b = board.castle_rights(Color::Black);
        w.short.is_some() || w.long.is_some() || b.short.is_some() || b.long.is_some()
    };

    if piece_count > 7 || castling_rights_present {
        return Ok(SyzygyProbeResult {
            fen: fen.trim().to_owned(),
            material_signature,
            piece_count,
            castling_rights_present,
            halfmove_clock,
            fifty_move_rule_enabled: fifty_enabled,
            fifty_move_rule_applies: false,
            wdl: SyzygyWdl::Unknown,
            dtz: None,
            mate_in_moves: None,
            local_table_available: false,
            probe_source: "out_of_scope".into(),
            tb_hits: None,
            best_moves: Vec::new(),
            explanation: if castling_rights_present {
                "Tablebases Syzygy não cobrem posições com direito de roque ativo.".into()
            } else {
                format!(
                    "Posição possui {piece_count} peças (tablebases Syzygy suportam no máximo 7 peças; limite local configurado: {} peças).",
                    inventory.settings.probe_limit
                )
            },
        });
    }

    // 1. Verificação terminal imediata (xeque-mate ou afogamento)
    match board.status() {
        GameStatus::Won => {
            return Ok(SyzygyProbeResult {
                fen: fen.trim().to_owned(),
                material_signature,
                piece_count,
                castling_rights_present: false,
                halfmove_clock,
                fifty_move_rule_enabled: fifty_enabled,
                fifty_move_rule_applies: false,
                wdl: SyzygyWdl::Loss,
                dtz: Some(0),
                mate_in_moves: Some(0),
                local_table_available: true,
                probe_source: "elementary_exact_oracle".into(),
                tb_hits: None,
                best_moves: Vec::new(),
                explanation: "Xeque-mate no tabuleiro (DTM = 0, DTZ = 0).".into(),
            });
        }
        GameStatus::Drawn => {
            return Ok(SyzygyProbeResult {
                fen: fen.trim().to_owned(),
                material_signature,
                piece_count,
                castling_rights_present: false,
                halfmove_clock,
                fifty_move_rule_enabled: fifty_enabled,
                fifty_move_rule_applies: halfmove_clock >= 100,
                wdl: SyzygyWdl::Draw,
                dtz: Some(0),
                mate_in_moves: None,
                local_table_available: true,
                probe_source: "elementary_exact_oracle".into(),
                tb_hits: None,
                best_moves: Vec::new(),
                explanation: if halfmove_clock >= 100 {
                    "Empate imediato pela regra dos 50 lances (100 meios-lances sem captura ou avanço de peão).".into()
                } else {
                    "Posição empatada por afogamento ou regra de empate (WDL = Empate, DTZ = 0)."
                        .into()
                },
            });
        }
        GameStatus::Ongoing => {}
    }

    // 2. Empate imediato pela regra dos 50 lances (se ativa)
    if fifty_enabled && halfmove_clock >= 100 {
        return Ok(SyzygyProbeResult {
            fen: fen.trim().to_owned(),
            material_signature,
            piece_count,
            castling_rights_present: false,
            halfmove_clock,
            fifty_move_rule_enabled: true,
            fifty_move_rule_applies: true,
            wdl: SyzygyWdl::Draw,
            dtz: Some(0),
            mate_in_moves: None,
            local_table_available: true,
            probe_source: "elementary_exact_oracle".into(),
            tb_hits: None,
            best_moves: Vec::new(),
            explanation:
                "Regra dos 50 lances atingida (relógio = 100 meios-lances): empate reivindicável independentemente da vantagem material."
                    .into(),
        });
    }

    // 3. Empate teórico por material insuficiente (KvK, KNvK, KBvK, KBvKB mesma cor)
    if is_insufficient_material(&board) {
        return Ok(SyzygyProbeResult {
            fen: fen.trim().to_owned(),
            material_signature,
            piece_count,
            castling_rights_present: false,
            halfmove_clock,
            fifty_move_rule_enabled: fifty_enabled,
            fifty_move_rule_applies: false,
            wdl: SyzygyWdl::Draw,
            dtz: Some(0),
            mate_in_moves: None,
            local_table_available: true,
            probe_source: "elementary_exact_oracle".into(),
            tb_hits: None,
            best_moves: Vec::new(),
            explanation:
                "Material insuficiente para xeque-mate: empate teórico exato (WDL = Empate, DTZ = 0, sem mate possível)."
                    .into(),
        });
    }

    let local_table_available = inventory
        .installed_signatures
        .iter()
        .any(|s| s == &material_signature)
        && piece_count <= inventory.settings.probe_limit;

    // 4. Verifica se há mate imediato em 1 lance (exato para qualquer final <= 7 peças!)
    let mut mate_in_1_moves = Vec::new();
    let mut legal_moves = Vec::new();
    board.generate_moves(|piece_moves| {
        for mv in piece_moves {
            legal_moves.push(mv);
            let mut next = board.clone();
            next.play_unchecked(mv);
            if next.status() == GameStatus::Won {
                mate_in_1_moves.push(mv);
            }
        }
        false
    });

    if !mate_in_1_moves.is_empty() {
        let best_moves = mate_in_1_moves
            .iter()
            .map(|&mv| SyzygyMoveCandidate {
                move_uci: mv.to_string(),
                wdl_after: SyzygyWdl::Win,
                zeroes_fifty_move_clock: move_zeroes_clock(&board, mv),
                is_checkmate: true,
                note: "Xeque-mate imediato em 1 lance (DTM = 1, DTZ = 1).".into(),
            })
            .collect();
        return Ok(SyzygyProbeResult {
            fen: fen.trim().to_owned(),
            material_signature,
            piece_count,
            castling_rights_present: false,
            halfmove_clock,
            fifty_move_rule_enabled: fifty_enabled,
            fifty_move_rule_applies: false,
            wdl: SyzygyWdl::Win,
            dtz: Some(1),
            mate_in_moves: Some(1),
            local_table_available: true,
            probe_source: "elementary_exact_oracle".into(),
            tb_hits: None,
            best_moves,
            explanation:
                "Vitória forçada com xeque-mate em 1 lance (WDL = Vitória, DTZ = 1, Mate em 1 — imune à regra dos 50 lances)."
                    .into(),
        });
    }

    // 5. Se existe tablebase Syzygy local instalada + engine UCI configurada, consulta via UCI `SyzygyPath`!
    if local_table_available && !inventory.settings.paths.is_empty() {
        if let Some(uci_result) = probe_via_configured_uci_engine(
            db_path,
            fen,
            &board,
            &material_signature,
            piece_count,
            halfmove_clock,
            fifty_enabled,
            &inventory.settings,
        ) {
            return Ok(uci_result);
        }
    }

    // 6. Oráculo elementar para finais de 3 peças clássicos (KQvK e KRvK):
    //    sempre vitória teórica do lado forte (exceto captura imediata da dama/torre pelo rei adversário),
    //    com diferenciação explícita entre WDL, DTZ e regra dos 50 lances!
    if piece_count == 3 && (material_signature == "KQvK" || material_signature == "KRvK") {
        let stm = board.side_to_move();
        let stm_has_major =
            ((board.pieces(Piece::Queen) | board.pieces(Piece::Rook)) & board.colors(stm)).len()
                == 1;
        // Verifica se o lado fraco pode capturar a peça imediatamente (ou se o lado forte tem lance seguro)
        let mut safe_winning_moves = Vec::new();
        let mut draw_capture_moves = Vec::new();
        for &mv in &legal_moves {
            let mut next = board.clone();
            next.play_unchecked(mv);
            if next.status() == GameStatus::Drawn || is_insufficient_material(&next) {
                draw_capture_moves.push(mv);
            } else {
                // Verifica se o oponente consegue capturar a peça no lance seguinte
                let mut opp_can_capture_to_draw = false;
                next.generate_moves(|opp_moves| {
                    for omv in opp_moves {
                        let mut after_opp = next.clone();
                        after_opp.play_unchecked(omv);
                        if is_insufficient_material(&after_opp) {
                            opp_can_capture_to_draw = true;
                            return true;
                        }
                    }
                    false
                });
                if !opp_can_capture_to_draw {
                    safe_winning_moves.push(mv);
                }
            }
        }

        if stm_has_major && !safe_winning_moves.is_empty() {
            // Limite teórico conhecido: KQvK <= 10 lances (20 plies), KRvK <= 16 lances (32 plies)
            let est_dtz = if material_signature == "KQvK" { 20 } else { 32 };
            let (wdl, fifty_applies) = classify_wdl_with_fifty_move_rule(
                SyzygyWdl::Win,
                Some(est_dtz),
                halfmove_clock,
                fifty_enabled,
            );
            let best_moves = safe_winning_moves
                .into_iter()
                .take(4)
                .map(|mv| SyzygyMoveCandidate {
                    move_uci: mv.to_string(),
                    wdl_after: wdl,
                    zeroes_fifty_move_clock: false,
                    is_checkmate: false,
                    note: "Mantém a peça segura sem permitir afogamento ou captura imediata."
                        .into(),
                })
                .collect();
            return Ok(SyzygyProbeResult {
                fen: fen.trim().to_owned(),
                material_signature: material_signature.clone(),
                piece_count,
                castling_rights_present: false,
                halfmove_clock,
                fifty_move_rule_enabled: fifty_enabled,
                fifty_move_rule_applies: fifty_applies,
                wdl,
                dtz: Some(est_dtz),
                mate_in_moves: None,
                local_table_available,
                probe_source: "elementary_exact_oracle".into(),
                tb_hits: None,
                best_moves,
                explanation: if fifty_applies {
                    format!(
                        "Final {material_signature}: teoricamente ganho, mas o relógio atual ({halfmove_clock}/100 meios-lances) pode ativar empate pela regra dos 50 lances (Vitória amaldiçoada / Cursed Win). Instale o pacote compacto Syzygy 3–4 peças (~70 MB) para DTZ exato lance a lance."
                    )
                } else {
                    format!(
                        "Final elementar {material_signature}: WDL = Vitória teórica. DTZ máximo da classe ({est_dtz} meios-lances) cabe dentro da regra dos 50 lances ({halfmove_clock}/100). Para DTZ exato por casa, adicione o conjunto Syzygy 3–4 peças."
                    )
                },
            });
        } else if !stm_has_major && !draw_capture_moves.is_empty() {
            let best_moves = draw_capture_moves
                .into_iter()
                .map(|mv| SyzygyMoveCandidate {
                    move_uci: mv.to_string(),
                    wdl_after: SyzygyWdl::Draw,
                    zeroes_fifty_move_clock: true,
                    is_checkmate: false,
                    note:
                        "Captura a peça desprotegida levando imediatamente a empate teórico (KvK)."
                            .into(),
                })
                .collect();
            return Ok(SyzygyProbeResult {
                fen: fen.trim().to_owned(),
                material_signature,
                piece_count,
                castling_rights_present: false,
                halfmove_clock,
                fifty_move_rule_enabled: fifty_enabled,
                fifty_move_rule_applies: false,
                wdl: SyzygyWdl::Draw,
                dtz: Some(0),
                mate_in_moves: None,
                local_table_available: true,
                probe_source: "elementary_exact_oracle".into(),
                tb_hits: None,
                best_moves,
                explanation:
                    "O lado em desvantagem pode capturar a peça imediatamente (lance de zeragem), garantindo empate teórico (WDL = Empate, DTZ = 0)."
                        .into(),
            });
        } else if !stm_has_major && draw_capture_moves.is_empty() {
            let est_dtz = if material_signature == "KQvK" {
                -20
            } else {
                -32
            };
            let (wdl, fifty_applies) = classify_wdl_with_fifty_move_rule(
                SyzygyWdl::Loss,
                Some(est_dtz),
                halfmove_clock,
                fifty_enabled,
            );
            return Ok(SyzygyProbeResult {
                fen: fen.trim().to_owned(),
                material_signature: material_signature.clone(),
                piece_count,
                castling_rights_present: false,
                halfmove_clock,
                fifty_move_rule_enabled: fifty_enabled,
                fifty_move_rule_applies: fifty_applies,
                wdl,
                dtz: Some(est_dtz),
                mate_in_moves: None,
                local_table_available,
                probe_source: "elementary_exact_oracle".into(),
                tb_hits: None,
                best_moves: Vec::new(),
                explanation: if fifty_applies {
                    format!(
                        "Final elementar {material_signature}: derrota teórica que pode se salvar pela regra dos 50 lances (Derrota abençoada / Blessed Loss; relógio {halfmove_clock}/100)."
                    )
                } else {
                    format!(
                        "Final elementar {material_signature}: o lado fraco não pode capturar a peça nem afogar-se (WDL = Derrota teórica para o lado a jogar)."
                    )
                },
            });
        }
    }

    // 7. Tablebase não instalada para esta assinatura (ex.: 4–7 peças complexas sem `.rtbw`/`.rtbz` local)
    Ok(SyzygyProbeResult {
        fen: fen.trim().to_owned(),
        material_signature: material_signature.clone(),
        piece_count,
        castling_rights_present: false,
        halfmove_clock,
        fifty_move_rule_enabled: fifty_enabled,
        fifty_move_rule_applies: false,
        wdl: SyzygyWdl::Unknown,
        dtz: None,
        mate_in_moves: None,
        local_table_available: false,
        probe_source: "not_installed".into(),
        tb_hits: None,
        best_moves: Vec::new(),
        explanation: format!(
            "Tablebase local Syzygy para '{material_signature}' ({piece_count} peças) não encontrada nas pastas configuradas. Configure um conjunto compacto compatível (ex.: 3–5 peças ~1 GiB) e uma engine UCI (ex.: Stockfish) — não é necessário baixar a base completa de 7 peças."
        ),
    })
}

#[allow(clippy::too_many_arguments)]
fn probe_via_configured_uci_engine(
    db_path: &Path,
    fen: &str,
    board: &Board,
    material_signature: &str,
    piece_count: u8,
    halfmove_clock: u32,
    fifty_enabled: bool,
    settings: &SyzygySettings,
) -> Option<SyzygyProbeResult> {
    // Escolhe a engine primária configurada (ou `application_settings.engine_path`)
    let exec_path = crate::engines_hub::resolve_primary_engine_path(db_path).ok()??;
    let sep = if cfg!(windows) { ";" } else { ":" };
    let joined_paths = settings.paths.join(sep);

    let extra_uci = vec![
        ("SyzygyPath".to_owned(), joined_paths),
        (
            "SyzygyProbeLimit".to_owned(),
            settings.probe_limit.to_string(),
        ),
        (
            "Syzygy50MoveRule".to_owned(),
            if fifty_enabled { "true" } else { "false" }.to_owned(),
        ),
    ];

    let run =
        crate::engines_hub::run_uci_probe(&exec_path, fen, None, 6, 600, 3, 1, 32, &extra_uci)
            .ok()?;

    let top = run.lines.first()?;
    let (raw_wdl, dtz_opt, mate_opt) = match top.score {
        crate::engine::Score::Mate(m) => {
            if m > 0 {
                (SyzygyWdl::Win, Some(m * 2 - 1), Some(m))
            } else if m < 0 {
                (SyzygyWdl::Loss, Some(m * 2), Some(m))
            } else {
                (SyzygyWdl::Draw, Some(0), Some(0))
            }
        }
        crate::engine::Score::Cp(cp) => {
            // Convenção Stockfish Syzygy: vitórias TB reportam ~+20000 - ply; derrotas ~-20000 + ply;
            // vitórias amaldiçoadas / empates TB reportam 0 cp com tbhits > 0!
            if cp >= 19_000 {
                let ply_est = (20_000 - cp).max(1);
                (SyzygyWdl::Win, Some(ply_est), None)
            } else if cp <= -19_000 {
                let ply_est = -((20_000 + cp).max(1));
                (SyzygyWdl::Loss, Some(ply_est), None)
            } else if cp == 0 && run.tb_hits.unwrap_or(0) > 0 {
                (SyzygyWdl::Draw, Some(0), None)
            } else if cp > 150 {
                (SyzygyWdl::Win, None, None)
            } else if cp < -150 {
                (SyzygyWdl::Loss, None, None)
            } else {
                (SyzygyWdl::Draw, Some(0), None)
            }
        }
    };

    let (wdl, fifty_applies) =
        classify_wdl_with_fifty_move_rule(raw_wdl, dtz_opt, halfmove_clock, fifty_enabled);

    let best_moves: Vec<SyzygyMoveCandidate> = run
        .lines
        .iter()
        .filter_map(|line| {
            let uci = line.pv.first()?;
            let mv = parse_uci_move(board, uci).ok()?;
            if !board.is_legal(mv) {
                return None;
            }
            let mut next = board.clone();
            next.play_unchecked(mv);
            Some(SyzygyMoveCandidate {
                move_uci: uci.clone(),
                wdl_after: wdl,
                zeroes_fifty_move_clock: move_zeroes_clock(board, mv),
                is_checkmate: next.status() == GameStatus::Won,
                note: format!("Linha UCI Syzygy (profundidade {}).", line.depth),
            })
        })
        .collect();

    Some(SyzygyProbeResult {
        fen: fen.trim().to_owned(),
        material_signature: material_signature.to_owned(),
        piece_count,
        castling_rights_present: false,
        halfmove_clock,
        fifty_move_rule_enabled: fifty_enabled,
        fifty_move_rule_applies: fifty_applies,
        wdl,
        dtz: dtz_opt,
        mate_in_moves: mate_opt,
        local_table_available: true,
        probe_source: "local_syzygy_uci".into(),
        tb_hits: run.tb_hits,
        best_moves,
        explanation: format!(
            "Consulta local Syzygy via engine UCI ({}, tbhits={}): WDL={:?}, DTZ={:?}, Mate={:?}, relógio 50 lances={}/100.",
            run.engine_name,
            run.tb_hits.unwrap_or(0),
            wdl,
            dtz_opt,
            mate_opt,
            halfmove_clock
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn differentiates_wdl_dtz_mate_and_fifty_move_rule_cursed_win() {
        // Vitória teórica com DTZ=18 e relógio=0 -> Win normal
        let (w1, f1) = classify_wdl_with_fifty_move_rule(SyzygyWdl::Win, Some(18), 0, true);
        assert_eq!(w1, SyzygyWdl::Win);
        assert!(!f1);

        // Mesma vitória teórica com DTZ=18, mas relógio já em 90 (90+18=108 > 100) -> CursedWin!
        let (w2, f2) = classify_wdl_with_fifty_move_rule(SyzygyWdl::Win, Some(18), 90, true);
        assert_eq!(w2, SyzygyWdl::CursedWin);
        assert!(f2);

        // Com regra dos 50 lances desligada, permanece Win
        let (w3, f3) = classify_wdl_with_fifty_move_rule(SyzygyWdl::Win, Some(18), 90, false);
        assert_eq!(w3, SyzygyWdl::Win);
        assert!(!f3);

        // Derrota teórica estendida além de 100 meios-lances -> BlessedLoss (empate salvo!)
        let (w4, f4) = classify_wdl_with_fifty_move_rule(SyzygyWdl::Loss, Some(-22), 84, true);
        assert_eq!(w4, SyzygyWdl::BlessedLoss);
        assert!(f4);

        // Relógio = 100 -> Empate imediato
        let (w5, f5) = classify_wdl_with_fifty_move_rule(SyzygyWdl::Win, Some(2), 100, true);
        assert_eq!(w5, SyzygyWdl::Draw);
        assert!(f5);
    }

    #[test]
    fn canonical_signature_and_piece_count_parsing_work() {
        let b = Board::from_str("8/8/8/8/8/5k2/2Q5/2K5 w - - 0 1").unwrap();
        let (sig, count) = canonical_material_signature(&b);
        assert_eq!(sig, "KQvK");
        assert_eq!(count, 3);
        assert_eq!(count_pieces_in_signature("KRBvKR"), Some(5));
        assert_eq!(count_pieces_in_signature("KQvK"), Some(3));
        assert_eq!(count_pieces_in_signature("invalid"), None);
    }
}
