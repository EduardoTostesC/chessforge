use cozy_chess::{util::parse_uci_move, Board, Color, Move, Piece, Square};
use rusqlite::{params, types::Value, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    str::FromStr,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use crate::{
    analysis::pgn_parser::parse_pgn_mainline,
    openings::book::{opening_book, repertoire_pos_key},
    persistence::{connect, db_error, fold_search_text},
    AppResult,
};

pub const PRO_INDEX_VERSION: i64 = 1;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Calcula hash estável de 64 bits (SHA-256 truncado para índice B-tree SQLite).
/// Toda consulta SEMPRE verifica também a chave canônica completa (`pos_key` / `pawn_key`)
/// para garantir tratamento rigoroso contra colisões de hash (0 falsos positivos).
pub fn stable_hash_i64(key: &str) -> i64 {
    let digest = Sha256::digest(key.as_bytes());
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&digest[..8]);
    i64::from_le_bytes(buf)
}

/// Extrai a chave canônica exata da estrutura de peões (casas ordenadas das brancas | pretas),
/// preservando identidade completa de todos os peões no tabuleiro.
pub fn canonical_pawn_key(board: &Board) -> String {
    let mut white_sq = Vec::with_capacity(8);
    let mut black_sq = Vec::with_capacity(8);
    let pawns = board.pieces(Piece::Pawn);
    for sq in pawns & board.colors(Color::White) {
        white_sq.push(sq.to_string());
    }
    for sq in pawns & board.colors(Color::Black) {
        black_sq.push(sq.to_string());
    }
    white_sq.sort();
    black_sq.sort();
    format!("W:{}|B:{}", white_sq.join(","), black_sq.join(","))
}

/// Converte uma sequência informada em SAN (`1. e4 c5 2. Nf3`) ou UCI (`e2e4 c7c5 g1f3`)
/// em sequência UCI canônica validada por `cozy-chess`.
/// Quando `allow_subsequence_uci == true`, aceita trechos UCI arbitrários de meio-jogo/final
/// (ex.: `d2d4 c5d4 f3d4`) validando a sintaxe UCI de cada lance.
pub fn parse_move_sequence_to_uci(
    raw: &str,
    allow_subsequence_uci: bool,
) -> AppResult<Vec<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();

    // Tenta primeiro interpretar como lista direta de lances UCI a partir da posição inicial.
    let mut board = Board::default();
    let mut all_legal_from_start = true;
    let mut uci_out = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        if let Ok(mv) = parse_uci_move(&board, tok) {
            if board.is_legal(mv) {
                board.play_unchecked(mv);
                uci_out.push((*tok).to_owned());
                continue;
            }
        }
        all_legal_from_start = false;
        break;
    }
    if all_legal_from_start && !uci_out.is_empty() {
        return Ok(uci_out);
    }

    // Em busca por subsequência no meio/final da partida, aceita lances UCI sintaticamente válidos.
    if allow_subsequence_uci {
        let mut sub_uci = Vec::with_capacity(tokens.len());
        let mut all_uci_syntax = true;
        for tok in &tokens {
            if let Ok(mv) = Move::from_str(tok) {
                sub_uci.push(mv.to_string());
            } else {
                all_uci_syntax = false;
                break;
            }
        }
        if all_uci_syntax && !sub_uci.is_empty() {
            return Ok(sub_uci);
        }
    }

    // Caso contrário, usa o parser PGN/SAN nativo com validação legal via `cozy-chess`.
    let parsed = parse_pgn_mainline(trimmed)
        .map_err(|e| format!("Sequência de lances inválida (informe SAN ou UCI válido): {e}"))?;
    if parsed.uci_moves.is_empty() {
        return Err("Nenhum lance legal encontrado na sequência informada.".into());
    }
    Ok(parsed.uci_moves)
}

/// Sanitiza uma string livre de busca para consulta segura no SQLite FTS5 (`MATCH`),
/// evitando erros de sintaxe por aspas, parênteses ou operadores reservados.
pub fn build_safe_fts5_query(raw: &str) -> Option<String> {
    let folded = fold_search_text(raw);
    let tokens: Vec<String> = folded
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .take(12)
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProIndexStatus {
    pub total_games: i64,
    pub indexed_games: i64,
    pub pending_games: i64,
    pub total_positions_indexed: i64,
    pub fts5_enabled: bool,
    pub fts5_rows: i64,
    pub index_version: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProIndexReport {
    pub newly_indexed_games: usize,
    pub newly_indexed_positions: usize,
    pub skipped_invalid_games: usize,
    pub remaining_games: i64,
    pub elapsed_ms: u64,
    pub fts5_enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProSearchQuery {
    #[serde(default)]
    pub exact_fen: Option<String>,
    #[serde(default)]
    pub pawn_structure_fen: Option<String>,
    #[serde(default)]
    pub move_sequence: Option<String>,
    /// `"prefix"` (padrão) ou `"subsequence"`
    #[serde(default)]
    pub move_sequence_mode: Option<String>,
    #[serde(default)]
    pub opening_query: Option<String>,
    #[serde(default)]
    pub text_query: Option<String>,
    #[serde(default)]
    pub player: Option<String>,
    /// `"white"`, `"black"` ou `"any"`
    #[serde(default)]
    pub player_color: Option<String>,
    #[serde(default)]
    pub modality: Option<String>,
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
    #[serde(default)]
    pub min_rating: Option<i64>,
    #[serde(default)]
    pub max_rating: Option<i64>,
    /// `"all"`, `"personal"`, `"opponent"`, `"reference"`
    #[serde(default)]
    pub ownership: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub cursor_game_id: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProSearchHit {
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<i64>,
    pub black_elo: Option<i64>,
    pub result: String,
    pub played_on: String,
    pub event: String,
    pub modality: String,
    pub time_control: String,
    pub eco: String,
    pub opening_name: String,
    pub ownership: String,
    pub ply_count: i64,
    pub matched_ply: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProSearchResult {
    pub items: Vec<ProSearchHit>,
    pub total_matches: i64,
    pub has_more: bool,
    pub next_cursor: Option<i64>,
    pub elapsed_ms: u64,
    pub used_fts5: bool,
    pub used_position_hash: bool,
    pub used_pawn_hash: bool,
    pub used_move_sequence: bool,
    pub collision_verified: bool,
}

/// Verifica empiricamente se o SQLite embarcado possui o módulo FTS5 ativo.
pub fn is_fts5_available(conn: &rusqlite::Connection) -> bool {
    conn.query_row(
        "SELECT 1 FROM pragma_compile_options WHERE compile_options LIKE 'ENABLE_FTS5%'",
        [],
        |_| Ok(true),
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_else(|| {
        conn.query_row("SELECT COUNT(*) FROM games_fts", [], |_| Ok(true))
            .unwrap_or(false)
    })
}

pub fn get_pro_index_status(db_path: &Path) -> AppResult<ProIndexStatus> {
    let conn = connect(db_path)?;
    let total_games: i64 = conn
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .map_err(db_error)?;
    let indexed_games: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM game_move_sequences WHERE indexed_version = ?1",
            [PRO_INDEX_VERSION],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let total_positions_indexed: i64 = conn
        .query_row("SELECT COUNT(*) FROM game_position_hashes", [], |r| {
            r.get(0)
        })
        .map_err(db_error)?;
    let fts5_enabled = is_fts5_available(&conn);
    let fts5_rows: i64 = if fts5_enabled {
        conn.query_row("SELECT COUNT(*) FROM games_fts", [], |r| r.get(0))
            .unwrap_or(0)
    } else {
        0
    };

    Ok(ProIndexStatus {
        total_games,
        indexed_games,
        pending_games: (total_games - indexed_games).max(0),
        total_positions_indexed,
        fts5_enabled,
        fts5_rows,
        index_version: PRO_INDEX_VERSION,
    })
}

/// Indexa incrementalmente até `batch_limit` partidas ainda não indexadas (posições exatas,
/// estruturas de peões, sequência UCI, classificação de abertura CC0 e índice textual FTS5).
pub fn index_pro_database(db_path: &Path, batch_limit: usize) -> AppResult<ProIndexReport> {
    let started = Instant::now();
    let limit = batch_limit.clamp(1, 10_000) as i64;
    let mut conn = connect(db_path)?;
    let fts5_enabled = is_fts5_available(&conn);

    struct PendingGame {
        id: i64,
        pgn: String,
        white: String,
        black: String,
        event: String,
        site: String,
        eco: String,
        opening_name: String,
        time_control: String,
    }

    let pending: Vec<PendingGame> = {
        let mut st = conn
            .prepare(
                "SELECT g.id, g.pgn, g.white, g.black, g.event, g.site, g.eco, g.opening_name, g.time_control
                 FROM games g
                 LEFT JOIN game_move_sequences s ON s.game_id = g.id AND s.indexed_version = ?1
                 WHERE s.game_id IS NULL
                 ORDER BY g.id ASC
                 LIMIT ?2",
            )
            .map_err(db_error)?;
        let iter = st
            .query_map(params![PRO_INDEX_VERSION, limit], |r| {
                Ok(PendingGame {
                    id: r.get(0)?,
                    pgn: r.get(1)?,
                    white: r.get(2)?,
                    black: r.get(3)?,
                    event: r.get(4)?,
                    site: r.get(5)?,
                    eco: r.get(6)?,
                    opening_name: r.get(7)?,
                    time_control: r.get(8)?,
                })
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut newly_indexed_games = 0usize;
    let mut newly_indexed_positions = 0usize;
    let mut skipped_invalid_games = 0usize;
    let ts = now_ms();

    if !pending.is_empty() {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        {
            let mut del_pos = tx
                .prepare_cached("DELETE FROM game_position_hashes WHERE game_id = ?1")
                .map_err(db_error)?;
            let mut ins_pos = tx
                .prepare_cached(
                    "INSERT INTO game_position_hashes (game_id, ply, pos_hash, pos_key, pawn_hash, pawn_key)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .map_err(db_error)?;
            let mut ins_seq = tx
                .prepare_cached(
                    "INSERT INTO game_move_sequences
                        (game_id, moves_uci, opening_pos_key, opening_eco, opening_name, indexed_version, indexed_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(game_id) DO UPDATE SET
                        moves_uci = excluded.moves_uci,
                        opening_pos_key = excluded.opening_pos_key,
                        opening_eco = excluded.opening_eco,
                        opening_name = excluded.opening_name,
                        indexed_version = excluded.indexed_version,
                        indexed_at_ms = excluded.indexed_at_ms",
                )
                .map_err(db_error)?;
            let mut del_fts = if fts5_enabled {
                Some(
                    tx.prepare_cached("DELETE FROM games_fts WHERE game_id = ?1")
                        .map_err(db_error)?,
                )
            } else {
                None
            };
            let mut ins_fts = if fts5_enabled {
                Some(
                    tx.prepare_cached(
                        "INSERT INTO games_fts (game_id, white, black, event, site, eco, opening_name, time_control)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    )
                    .map_err(db_error)?,
                )
            } else {
                None
            };

            for g in &pending {
                let parsed = match parse_pgn_mainline(&g.pgn) {
                    Ok(p) => p,
                    Err(_) => {
                        skipped_invalid_games += 1;
                        // Marca como indexada com sequência vazia para não travar a fila incremental
                        ins_seq
                            .execute(params![
                                g.id,
                                "",
                                "",
                                g.eco,
                                g.opening_name,
                                PRO_INDEX_VERSION,
                                ts
                            ])
                            .map_err(db_error)?;
                        continue;
                    }
                };

                let mut board = match Board::from_str(&parsed.root_fen) {
                    Ok(b) => b,
                    Err(_) => {
                        skipped_invalid_games += 1;
                        continue;
                    }
                };

                del_pos.execute(params![g.id]).map_err(db_error)?;

                // Ply 0 (posição inicial)
                let root_pos_key = repertoire_pos_key(&board);
                let root_pawn_key = canonical_pawn_key(&board);
                ins_pos
                    .execute(params![
                        g.id,
                        0i64,
                        stable_hash_i64(&root_pos_key),
                        root_pos_key,
                        stable_hash_i64(&root_pawn_key),
                        root_pawn_key,
                    ])
                    .map_err(db_error)?;
                newly_indexed_positions += 1;

                let mut valid_uci = Vec::with_capacity(parsed.uci_moves.len());
                for (idx, uci) in parsed.uci_moves.iter().enumerate() {
                    let Ok(mv) = parse_uci_move(&board, uci) else {
                        break;
                    };
                    if !board.is_legal(mv) {
                        break;
                    }
                    board.play_unchecked(mv);
                    valid_uci.push(uci.clone());
                    let pk = repertoire_pos_key(&board);
                    let pwk = canonical_pawn_key(&board);
                    ins_pos
                        .execute(params![
                            g.id,
                            (idx + 1) as i64,
                            stable_hash_i64(&pk),
                            pk,
                            stable_hash_i64(&pwk),
                            pwk,
                        ])
                        .map_err(db_error)?;
                    newly_indexed_positions += 1;
                }

                // Classifica abertura por sequência/transposição (base CC0) sem depender só do cabeçalho ECO
                let identified = opening_book().identify_from_uci(&parsed.root_fen, &valid_uci);
                let (open_pos_key, open_eco, open_name) = if let Some(m) = identified {
                    (m.pos_key, m.eco, m.full_name)
                } else {
                    (String::new(), g.eco.clone(), g.opening_name.clone())
                };

                ins_seq
                    .execute(params![
                        g.id,
                        valid_uci.join(" "),
                        open_pos_key,
                        open_eco,
                        open_name,
                        PRO_INDEX_VERSION,
                        ts,
                    ])
                    .map_err(db_error)?;

                if let (Some(ref mut df), Some(ref mut inf)) = (&mut del_fts, &mut ins_fts) {
                    df.execute(params![g.id]).map_err(db_error)?;
                    inf.execute(params![
                        g.id,
                        g.white,
                        g.black,
                        g.event,
                        g.site,
                        if open_eco.is_empty() {
                            &g.eco
                        } else {
                            &open_eco
                        },
                        if open_name.is_empty() {
                            &g.opening_name
                        } else {
                            &open_name
                        },
                        g.time_control,
                    ])
                    .map_err(db_error)?;
                }

                newly_indexed_games += 1;
            }
        }
        tx.commit().map_err(db_error)?;
    }

    let remaining_games: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM games g
             LEFT JOIN game_move_sequences s ON s.game_id = g.id AND s.indexed_version = ?1
             WHERE s.game_id IS NULL",
            [PRO_INDEX_VERSION],
            |r| r.get(0),
        )
        .map_err(db_error)?;

    Ok(ProIndexReport {
        newly_indexed_games,
        newly_indexed_positions,
        skipped_invalid_games,
        remaining_games,
        elapsed_ms: started.elapsed().as_millis() as u64,
        fts5_enabled,
    })
}

/// Remove uma partida removida também do índice FTS5.
pub(crate) fn remove_game_from_fts(tx: &rusqlite::Transaction<'_>, game_id: i64) {
    let _ = tx.execute("DELETE FROM games_fts WHERE game_id = ?1", params![game_id]);
}

/// Executa busca profissional multi-critério com verificação exata de colisões de hash,
/// SQLite FTS5 e paginação por cursor estável (`cursor_game_id`).
pub fn search_pro_database(db_path: &Path, query: ProSearchQuery) -> AppResult<ProSearchResult> {
    let started = Instant::now();
    let conn = connect(db_path)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200) as i64;

    let mut joins = String::new();
    let mut wheres: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut matched_ply_expr = "NULL".to_owned();

    let mut used_fts5 = false;
    let mut used_position_hash = false;
    let mut used_pawn_hash = false;
    let mut used_move_sequence = false;

    // 1. Busca por posição exata (hash 64-bit + verificação canônica completa contra colisão)
    if let Some(ref fen) = query.exact_fen {
        let trimmed = fen.trim();
        if !trimmed.is_empty() {
            let board = Board::from_str(trimmed)
                .map_err(|_| "FEN inválida para busca por posição exata.".to_owned())?;
            let pos_key = repertoire_pos_key(&board);
            let pos_hash = stable_hash_i64(&pos_key);
            joins.push_str(
                " INNER JOIN (
                    SELECT game_id, MIN(ply) AS matched_ply
                    FROM game_position_hashes
                    WHERE pos_hash = ? AND pos_key = ?
                    GROUP BY game_id
                  ) pos_m ON pos_m.game_id = g.id",
            );
            values.push(Value::Integer(pos_hash));
            values.push(Value::Text(pos_key));
            matched_ply_expr = "pos_m.matched_ply".to_owned();
            used_position_hash = true;
        }
    }

    // 2. Busca por estrutura de peões (hash 64-bit + verificação exata de casas dos peões)
    if let Some(ref pfen) = query.pawn_structure_fen {
        let trimmed = pfen.trim();
        if !trimmed.is_empty() {
            let board = Board::from_str(trimmed)
                .map_err(|_| "FEN inválida para busca por estrutura de peões.".to_owned())?;
            let pawn_key = canonical_pawn_key(&board);
            let pawn_hash = stable_hash_i64(&pawn_key);
            joins.push_str(
                " INNER JOIN (
                    SELECT game_id, MIN(ply) AS matched_ply
                    FROM game_position_hashes
                    WHERE pawn_hash = ? AND pawn_key = ?
                    GROUP BY game_id
                  ) pawn_m ON pawn_m.game_id = g.id",
            );
            values.push(Value::Integer(pawn_hash));
            values.push(Value::Text(pawn_key));
            if matched_ply_expr == "NULL" {
                matched_ply_expr = "pawn_m.matched_ply".to_owned();
            }
            used_pawn_hash = true;
        }
    }

    // 3. Busca por sequência de lances (SAN ou UCI)
    let mut joined_gms = false;
    if let Some(ref seq_raw) = query.move_sequence {
        let trimmed = seq_raw.trim();
        if !trimmed.is_empty() {
            let mode = query
                .move_sequence_mode
                .as_deref()
                .unwrap_or("prefix")
                .to_lowercase();
            let is_subsequence = mode == "subsequence";
            let uci_moves = parse_move_sequence_to_uci(trimmed, is_subsequence)?;
            let needle = uci_moves.join(" ");
            joins.push_str(" INNER JOIN game_move_sequences gms ON gms.game_id = g.id");
            joined_gms = true;
            if is_subsequence {
                wheres.push("(' ' || gms.moves_uci || ' ') LIKE ?".into());
                values.push(Value::Text(format!("% {needle} %")));
            } else {
                // Prefixo exato: casa sequência completa ou seguida por espaço (evita prefixo parcial de lance)
                wheres.push("(gms.moves_uci = ? OR gms.moves_uci LIKE ?)".into());
                values.push(Value::Text(needle.clone()));
                values.push(Value::Text(format!("{needle} %")));
            }
            used_move_sequence = true;
        }
    }

    // 4. Busca por abertura (ECO ou nome na base CC0 ou cabeçalho)
    if let Some(ref opening_raw) = query.opening_query {
        let trimmed = opening_raw.trim();
        if !trimmed.is_empty() {
            if !joined_gms {
                joins.push_str(" LEFT JOIN game_move_sequences gms ON gms.game_id = g.id");
            }
            let pattern = format!("%{}%", trimmed.to_lowercase());
            wheres.push(
                "(LOWER(g.eco) LIKE ? OR LOWER(g.opening_name) LIKE ? OR LOWER(COALESCE(gms.opening_eco, '')) LIKE ? OR LOWER(COALESCE(gms.opening_name, '')) LIKE ?)".into(),
            );
            for _ in 0..4 {
                values.push(Value::Text(pattern.clone()));
            }
        }
    }

    // 5. Busca textual indexada (SQLite FTS5)
    if let Some(ref text_raw) = query.text_query {
        if let Some(fts_q) = build_safe_fts5_query(text_raw) {
            if is_fts5_available(&conn) {
                joins.push_str(
                    " INNER JOIN (SELECT game_id FROM games_fts WHERE games_fts MATCH ?) fts_m ON fts_m.game_id = g.id",
                );
                values.push(Value::Text(fts_q));
                used_fts5 = true;
            } else {
                let folded = format!("%{}%", fold_search_text(text_raw));
                wheres.push("g.search_folded LIKE ?".into());
                values.push(Value::Text(folded));
            }
        }
    }

    // 6. Filtros por jogador, cor, modalidade, data, rating e propriedade
    if let Some(ref player_raw) = query.player {
        let trimmed = player_raw.trim();
        if !trimmed.is_empty() {
            let pat = format!("%{}%", trimmed.to_lowercase());
            match query
                .player_color
                .as_deref()
                .unwrap_or("any")
                .to_lowercase()
                .as_str()
            {
                "white" => {
                    wheres.push("LOWER(g.white) LIKE ?".into());
                    values.push(Value::Text(pat));
                }
                "black" => {
                    wheres.push("LOWER(g.black) LIKE ?".into());
                    values.push(Value::Text(pat));
                }
                _ => {
                    wheres.push("(LOWER(g.white) LIKE ? OR LOWER(g.black) LIKE ?)".into());
                    values.push(Value::Text(pat.clone()));
                    values.push(Value::Text(pat));
                }
            }
        }
    } else if let Some(ref color_raw) = query.player_color {
        match color_raw.to_lowercase().as_str() {
            "white" => wheres.push("g.player_color = 'white'".into()),
            "black" => wheres.push("g.player_color = 'black'".into()),
            _ => {}
        }
    }

    if let Some(ref modality) = query.modality {
        let m = modality.trim();
        if !m.is_empty() && !m.eq_ignore_ascii_case("all") {
            wheres.push("LOWER(g.normalized_modality) = ?".into());
            values.push(Value::Text(m.to_lowercase()));
        }
    }

    if let Some(ref d_from) = query.date_from {
        let d = d_from.trim().replace('-', ".");
        if !d.is_empty() {
            wheres.push("g.played_on >= ?".into());
            values.push(Value::Text(d));
        }
    }
    if let Some(ref d_to) = query.date_to {
        let d = d_to.trim().replace('-', ".");
        if !d.is_empty() {
            wheres.push("g.played_on <= ?".into());
            values.push(Value::Text(d));
        }
    }

    if let Some(min_r) = query.min_rating {
        wheres.push("(COALESCE(g.white_elo, 0) >= ? OR COALESCE(g.black_elo, 0) >= ?)".into());
        values.push(Value::Integer(min_r));
        values.push(Value::Integer(min_r));
    }
    if let Some(max_r) = query.max_rating {
        wheres.push(
            "((g.white_elo IS NOT NULL AND g.white_elo <= ?) OR (g.black_elo IS NOT NULL AND g.black_elo <= ?))".into(),
        );
        values.push(Value::Integer(max_r));
        values.push(Value::Integer(max_r));
    }

    if let Some(ref own) = query.ownership {
        let o = own.trim().to_lowercase();
        if matches!(o.as_str(), "personal" | "opponent" | "reference") {
            wheres.push("g.ownership = ?".into());
            values.push(Value::Text(o));
        }
    }

    let where_base = if wheres.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", wheres.join(" AND "))
    };

    // Contagem total exata antes do cursor
    let count_sql = format!("SELECT COUNT(*) FROM games g{joins}{where_base}");
    let total_matches: i64 = conn
        .query_row(&count_sql, rusqlite::params_from_iter(&values), |r| {
            r.get(0)
        })
        .map_err(db_error)?;

    // Paginação eficiente por cursor (keyset por g.id DESC)
    let mut page_values = values;
    let mut page_wheres = wheres;
    if let Some(cursor_id) = query.cursor_game_id {
        page_wheres.push("g.id < ?".into());
        page_values.push(Value::Integer(cursor_id));
    }
    let page_where_sql = if page_wheres.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", page_wheres.join(" AND "))
    };
    page_values.push(Value::Integer(limit + 1));

    let select_sql = format!(
        "SELECT g.id, g.white, g.black, g.white_elo, g.black_elo, g.result, g.played_on,
                g.event, g.normalized_modality, g.time_control, g.eco, g.opening_name,
                g.ownership, g.ply_count, {matched_ply_expr} AS matched_ply
         FROM games g{joins}{page_where_sql}
         ORDER BY g.id DESC
         LIMIT ?"
    );

    let mut st = conn.prepare(&select_sql).map_err(db_error)?;
    let mut items: Vec<ProSearchHit> = st
        .query_map(rusqlite::params_from_iter(&page_values), |r| {
            Ok(ProSearchHit {
                game_id: r.get(0)?,
                white: r.get(1)?,
                black: r.get(2)?,
                white_elo: r.get(3)?,
                black_elo: r.get(4)?,
                result: r.get(5)?,
                played_on: r.get(6)?,
                event: r.get(7)?,
                modality: r.get(8)?,
                time_control: r.get(9)?,
                eco: r.get(10)?,
                opening_name: r.get(11)?,
                ownership: r.get(12)?,
                ply_count: r.get(13)?,
                matched_ply: r.get(14)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let has_more = items.len() as i64 > limit;
    if has_more {
        items.truncate(limit as usize);
    }
    let next_cursor = if has_more {
        items.last().map(|i| i.game_id)
    } else {
        None
    };

    Ok(ProSearchResult {
        items,
        total_matches,
        has_more,
        next_cursor,
        elapsed_ms: started.elapsed().as_millis() as u64,
        used_fts5,
        used_position_hash,
        used_pawn_hash,
        used_move_sequence,
        collision_verified: used_position_hash || used_pawn_hash,
    })
}

/// Garante que `Square` é usado se necessário em futuros filtros de casas específicas.
#[allow(dead_code)]
fn _square_touch(_sq: Square) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pawn_key_and_hash_are_canonical_and_collision_safe() {
        let start = Board::default();
        let pk = canonical_pawn_key(&start);
        assert_eq!(pk, "W:a2,b2,c2,d2,e2,f2,g2,h2|B:a7,b7,c7,d7,e7,f7,g7,h7");
        // Mesmo após mexer cavalos, a estrutura de peões permanece idêntica!
        let mut knights_moved = start.clone();
        knights_moved.play_unchecked(Move::from_str("g1f3").unwrap());
        knights_moved.play_unchecked(Move::from_str("g8f6").unwrap());
        assert_eq!(canonical_pawn_key(&knights_moved), pk);
        assert_eq!(
            stable_hash_i64(&canonical_pawn_key(&knights_moved)),
            stable_hash_i64(&pk)
        );
        // Após e2e4, a estrutura de peões muda!
        knights_moved.play_unchecked(Move::from_str("e2e4").unwrap());
        assert_ne!(canonical_pawn_key(&knights_moved), pk);
    }

    #[test]
    fn parses_both_san_and_uci_move_sequences_and_sanitizes_fts5() {
        let from_san = parse_move_sequence_to_uci("1. e4 c5 2. Nf3 d6", false).unwrap();
        let from_uci = parse_move_sequence_to_uci("e2e4 c7c5 g1f3 d7d6", false).unwrap();
        assert_eq!(from_san, vec!["e2e4", "c7c5", "g1f3", "d7d6"]);
        assert_eq!(from_san, from_uci);

        let fts = build_safe_fts5_query("Sicília (Najdorf) \"C90\" -- OR NOT").unwrap();
        assert!(fts.contains("\"sicilia\"*"));
        assert!(fts.contains("\"najdorf\"*"));
        assert!(fts.contains("\"c90\"*"));
    }
}
