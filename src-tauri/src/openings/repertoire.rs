use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board, Color,
};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::Path,
};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci, STANDARD_START_FEN},
    },
    engine::validate_fen,
    persistence::{connect, db_error, pgn_tag_value},
    AppResult,
};

use super::book::{opening_book, repertoire_pos_key};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMarking {
    pub kind: String, // "square" | "arrow"
    pub from: String,
    pub to: Option<String>,
    pub color: String,
}

fn default_modality_scope() -> String {
    "all".to_owned()
}

pub fn normalize_modality_scope(raw: Option<&str>) -> AppResult<String> {
    let val = raw.unwrap_or("all").trim().to_ascii_lowercase();
    if val.is_empty() {
        return Ok("all".to_owned());
    }
    match val.as_str() {
        "all" | "blitz" | "rapid" | "classical" => Ok(val),
        _ => Err(
            "Modalidade do repertório inválida (use 'all', 'blitz', 'rapid' ou 'classical')."
                .into(),
        ),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireSummary {
    pub id: i64,
    pub profile_id: Option<i64>,
    pub name: String,
    pub color: String,
    #[serde(default = "default_modality_scope")]
    pub modality_scope: String,
    pub description: String,
    pub root_fen: String,
    pub node_count: usize,
    pub edge_count: usize,
    pub reference_count: usize,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireInput {
    pub id: Option<i64>,
    pub profile_id: Option<i64>,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub modality_scope: Option<String>,
    #[serde(default)]
    pub description: String,
    pub root_fen: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireNode {
    pub pos_key: String,
    pub fen: String,
    pub comment: String,
    pub markings: Vec<BoardMarking>,
    pub eco: String,
    pub opening_name: String,
    pub in_degree: usize,
    pub is_transposition: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireEdge {
    pub id: i64,
    pub parent_pos_key: String,
    pub move_uci: String,
    pub move_san: String,
    pub child_pos_key: String,
    pub is_mainline: bool,
    pub is_preferred: bool,
    pub priority_order: i32,
    pub comment: String,
    pub nag: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireReferenceGame {
    pub pos_key: String,
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub result: String,
    pub played_on: String,
    pub eco: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireTree {
    pub repertoire: RepertoireSummary,
    pub root_pos_key: String,
    pub nodes: Vec<RepertoireNode>,
    pub edges: Vec<RepertoireEdge>,
    pub reference_games: Vec<RepertoireReferenceGame>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireImportReport {
    pub moves_added: usize,
    pub transpositions_merged: usize,
    pub comments_imported: usize,
}

pub fn list_repertoires(path: &Path) -> AppResult<Vec<RepertoireSummary>> {
    let conn = connect(path)?;
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.profile_id, r.name, r.color, r.modality_scope, r.description, r.root_fen,
                    (SELECT COUNT(*) FROM repertoire_nodes n WHERE n.repertoire_id = r.id),
                    (SELECT COUNT(*) FROM repertoire_edges e WHERE e.repertoire_id = r.id),
                    (SELECT COUNT(*) FROM repertoire_reference_games g WHERE g.repertoire_id = r.id),
                    r.created_at_ms, r.updated_at_ms
             FROM repertoires r
             ORDER BY r.updated_at_ms DESC, r.id DESC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(RepertoireSummary {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                name: row.get(2)?,
                color: row.get(3)?,
                modality_scope: row.get(4)?,
                description: row.get(5)?,
                root_fen: row.get(6)?,
                node_count: row.get::<_, i64>(7)? as usize,
                edge_count: row.get::<_, i64>(8)? as usize,
                reference_count: row.get::<_, i64>(9)? as usize,
                created_at_ms: row.get(10)?,
                updated_at_ms: row.get(11)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for entry in rows {
        out.push(entry.map_err(db_error)?);
    }
    Ok(out)
}

pub fn save_repertoire(path: &Path, input: RepertoireInput) -> AppResult<RepertoireSummary> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err("Informe um nome válido para o repertório (1 a 80 caracteres).".into());
    }
    if !matches!(input.color.as_str(), "white" | "black") {
        return Err("Cor do repertório inválida (use 'white' ou 'black').".into());
    }
    let modality_scope = normalize_modality_scope(input.modality_scope.as_deref())?;
    let root_fen = input
        .root_fen
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(STANDARD_START_FEN);
    let root_board = validate_fen(root_fen)?;
    let root_pos_key = repertoire_pos_key(&root_board);
    let now = now_ms();

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let rep_id = if let Some(id) = input.id {
        tx.execute(
            "UPDATE repertoires
             SET profile_id = ?1, name = ?2, color = ?3, modality_scope = ?4, description = ?5, updated_at_ms = ?6
             WHERE id = ?7",
            params![
                input.profile_id,
                name,
                input.color,
                modality_scope,
                input.description.trim(),
                now,
                id
            ],
        )
        .map_err(db_error)?;
        id
    } else {
        tx.execute(
            "INSERT INTO repertoires (profile_id, name, color, modality_scope, description, root_fen, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                input.profile_id,
                name,
                input.color,
                modality_scope,
                input.description.trim(),
                root_fen,
                now
            ],
        )
        .map_err(db_error)?;
        let new_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
             VALUES (?1, ?2, ?3, '', '[]', '', '', ?4)",
            params![new_id, root_pos_key, root_fen, now],
        )
        .map_err(db_error)?;
        new_id
    };

    tx.commit().map_err(db_error)?;
    list_repertoires(path)?
        .into_iter()
        .find(|r| r.id == rep_id)
        .ok_or_else(|| "Repertório não encontrado após gravação.".into())
}

pub fn delete_repertoire(path: &Path, id: i64) -> AppResult<()> {
    connect(path)?
        .execute("DELETE FROM repertoires WHERE id = ?1", params![id])
        .map_err(db_error)?;
    Ok(())
}

pub fn load_repertoire_tree(path: &Path, repertoire_id: i64) -> AppResult<RepertoireTree> {
    let summary = list_repertoires(path)?
        .into_iter()
        .find(|r| r.id == repertoire_id)
        .ok_or_else(|| "Repertório não encontrado.".to_string())?;
    let root_board = validate_fen(&summary.root_fen)?;
    let root_pos_key = repertoire_pos_key(&root_board);

    let conn = connect(path)?;
    let mut edges_stmt = conn
        .prepare(
            "SELECT id, parent_pos_key, move_uci, move_san, child_pos_key,
                    is_mainline, is_preferred, priority_order, comment, nag
             FROM repertoire_edges
             WHERE repertoire_id = ?1
             ORDER BY is_mainline DESC, priority_order ASC, id ASC",
        )
        .map_err(db_error)?;
    let edges: Vec<RepertoireEdge> = edges_stmt
        .query_map(params![repertoire_id], |row| {
            Ok(RepertoireEdge {
                id: row.get(0)?,
                parent_pos_key: row.get(1)?,
                move_uci: row.get(2)?,
                move_san: row.get(3)?,
                child_pos_key: row.get(4)?,
                is_mainline: row.get::<_, i64>(5)? != 0,
                is_preferred: row.get::<_, i64>(6)? != 0,
                priority_order: row.get(7)?,
                comment: row.get(8)?,
                nag: row.get(9)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut in_degrees: HashMap<&str, usize> = HashMap::new();
    for edge in &edges {
        *in_degrees.entry(edge.child_pos_key.as_str()).or_insert(0) += 1;
    }

    let mut nodes_stmt = conn
        .prepare(
            "SELECT pos_key, fen, comment, markings_json, eco, opening_name
             FROM repertoire_nodes
             WHERE repertoire_id = ?1",
        )
        .map_err(db_error)?;
    let nodes: Vec<RepertoireNode> = nodes_stmt
        .query_map(params![repertoire_id], |row| {
            let pos_key: String = row.get(0)?;
            let markings_json: String = row.get(3)?;
            let markings: Vec<BoardMarking> =
                serde_json::from_str(&markings_json).unwrap_or_default();
            let in_deg = in_degrees.get(pos_key.as_str()).copied().unwrap_or(0);
            Ok(RepertoireNode {
                pos_key,
                fen: row.get(1)?,
                comment: row.get(2)?,
                markings,
                eco: row.get(4)?,
                opening_name: row.get(5)?,
                in_degree: in_deg,
                is_transposition: in_deg > 1,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut ref_stmt = conn
        .prepare(
            "SELECT r.pos_key, r.game_id, g.white, g.black, g.result, g.played_on, g.eco, r.note
             FROM repertoire_reference_games r
             JOIN games g ON g.id = r.game_id
             WHERE r.repertoire_id = ?1
             ORDER BY r.created_at_ms DESC",
        )
        .map_err(db_error)?;
    let reference_games: Vec<RepertoireReferenceGame> = ref_stmt
        .query_map(params![repertoire_id], |row| {
            Ok(RepertoireReferenceGame {
                pos_key: row.get(0)?,
                game_id: row.get(1)?,
                white: row.get(2)?,
                black: row.get(3)?,
                result: row.get(4)?,
                played_on: row.get(5)?,
                eco: row.get(6)?,
                note: row.get(7)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    Ok(RepertoireTree {
        repertoire: summary,
        root_pos_key,
        nodes,
        edges,
        reference_games,
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddMoveRequest {
    pub repertoire_id: i64,
    pub parent_fen: String,
    pub move_uci: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub nag: String,
    pub is_preferred: Option<bool>,
}

/// Adiciona um lance (ou variante) ao repertório validando legalidade via `cozy-chess`
/// e convergindo automaticamente transposições para o mesmo nó `pos_key`.
pub fn add_repertoire_move(path: &Path, req: AddMoveRequest) -> AppResult<RepertoireEdge> {
    let mut board = validate_fen(&req.parent_fen)?;
    let parent_pos_key = repertoire_pos_key(&board);
    let mv = parse_uci_move(&board, req.move_uci.trim())
        .map_err(|_| "Lance UCI inválido para o repertório.")?;
    if !board.is_legal(mv) {
        return Err("O lance informado é ilegal nesta posição.".into());
    }
    let move_uci = move_to_standard_uci(&board, mv);
    let move_san = move_to_san(&board, mv);
    board.play_unchecked(mv);
    let child_fen = board.to_string();
    let child_pos_key = repertoire_pos_key(&board);

    let book_entry = opening_book().lookup_by_pos_key(&child_pos_key);
    let eco = book_entry.map(|e| e.eco.as_str()).unwrap_or("");
    let opening_name = book_entry.map(|e| e.full_name.as_str()).unwrap_or("");

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();

    // Garante nó pai e nó filho (sem sobrescrever comentários existentes em caso de transposição!).
    tx.execute(
        "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
         VALUES (?1, ?2, ?3, '', '[]', '', '', ?4)",
        params![req.repertoire_id, parent_pos_key, req.parent_fen.trim(), now],
    )
    .map_err(db_error)?;
    tx.execute(
        "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
         VALUES (?1, ?2, ?3, '', '[]', ?4, ?5, ?6)",
        params![req.repertoire_id, child_pos_key, child_fen, eco, opening_name, now],
    )
    .map_err(db_error)?;

    let existing_siblings: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM repertoire_edges WHERE repertoire_id = ?1 AND parent_pos_key = ?2",
            params![req.repertoire_id, parent_pos_key],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let is_mainline = i64::from(existing_siblings == 0);
    let is_preferred = i64::from(req.is_preferred.unwrap_or(existing_siblings == 0));

    tx.execute(
        "INSERT INTO repertoire_edges (
            repertoire_id, parent_pos_key, move_uci, move_san, child_pos_key,
            is_mainline, is_preferred, priority_order, comment, nag, created_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(repertoire_id, parent_pos_key, move_uci) DO UPDATE SET
            comment = CASE WHEN excluded.comment != '' THEN excluded.comment ELSE repertoire_edges.comment END,
            nag = CASE WHEN excluded.nag != '' THEN excluded.nag ELSE repertoire_edges.nag END,
            is_preferred = excluded.is_preferred",
        params![
            req.repertoire_id,
            parent_pos_key,
            move_uci,
            move_san,
            child_pos_key,
            is_mainline,
            is_preferred,
            existing_siblings as i32,
            req.comment.trim(),
            req.nag.trim(),
            now,
        ],
    )
    .map_err(db_error)?;

    tx.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now, req.repertoire_id],
    )
    .map_err(db_error)?;

    let edge = tx
        .query_row(
            "SELECT id, parent_pos_key, move_uci, move_san, child_pos_key,
                    is_mainline, is_preferred, priority_order, comment, nag
             FROM repertoire_edges
             WHERE repertoire_id = ?1 AND parent_pos_key = ?2 AND move_uci = ?3",
            params![req.repertoire_id, parent_pos_key, move_uci],
            |row| {
                Ok(RepertoireEdge {
                    id: row.get(0)?,
                    parent_pos_key: row.get(1)?,
                    move_uci: row.get(2)?,
                    move_san: row.get(3)?,
                    child_pos_key: row.get(4)?,
                    is_mainline: row.get::<_, i64>(5)? != 0,
                    is_preferred: row.get::<_, i64>(6)? != 0,
                    priority_order: row.get(7)?,
                    comment: row.get(8)?,
                    nag: row.get(9)?,
                })
            },
        )
        .map_err(db_error)?;

    tx.commit().map_err(db_error)?;
    Ok(edge)
}

/// Remove uma variante e poda nós órfãos inalcançáveis a partir da raiz,
/// preservando nós compartilhados por transposições ainda alcançáveis por outro caminho.
pub fn remove_repertoire_edge(path: &Path, repertoire_id: i64, edge_id: i64) -> AppResult<()> {
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let edge_info: Option<(String, bool)> = tx
        .query_row(
            "SELECT parent_pos_key, is_mainline FROM repertoire_edges WHERE id = ?1 AND repertoire_id = ?2",
            params![edge_id, repertoire_id],
            |row| Ok((row.get(0)?, row.get::<_, i64>(1)? != 0)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((parent_pos_key, was_mainline)) = edge_info else {
        return Ok(());
    };

    tx.execute(
        "DELETE FROM repertoire_edges WHERE id = ?1 AND repertoire_id = ?2",
        params![edge_id, repertoire_id],
    )
    .map_err(db_error)?;

    // Se era a linha principal, promove o próximo irmão automaticamente.
    if was_mainline {
        let next_sibling: Option<i64> = tx
            .query_row(
                "SELECT id FROM repertoire_edges
                 WHERE repertoire_id = ?1 AND parent_pos_key = ?2
                 ORDER BY priority_order ASC, id ASC LIMIT 1",
                params![repertoire_id, parent_pos_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(next_id) = next_sibling {
            tx.execute(
                "UPDATE repertoire_edges SET is_mainline = 1 WHERE id = ?1",
                params![next_id],
            )
            .map_err(db_error)?;
        }
    }

    // BFS a partir da raiz para identificar todos os nós ainda alcançáveis.
    let root_fen: String = tx
        .query_row(
            "SELECT root_fen FROM repertoires WHERE id = ?1",
            params![repertoire_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let root_key = repertoire_pos_key(&validate_fen(&root_fen)?);

    let all_edges: Vec<(i64, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT id, parent_pos_key, child_pos_key FROM repertoire_edges WHERE repertoire_id = ?1",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map(params![repertoire_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for (_, p, c) in &all_edges {
        adj.entry(p.as_str()).or_default().push(c.as_str());
    }
    let mut reachable: HashSet<String> = HashSet::new();
    let mut queue = VecDeque::new();
    reachable.insert(root_key.clone());
    queue.push_back(root_key);
    while let Some(cur) = queue.pop_front() {
        if let Some(children) = adj.get(cur.as_str()) {
            for &child in children {
                if reachable.insert(child.to_owned()) {
                    queue.push_back(child.to_owned());
                }
            }
        }
    }

    for (eid, p, _) in &all_edges {
        if !reachable.contains(p) {
            tx.execute("DELETE FROM repertoire_edges WHERE id = ?1", params![eid])
                .map_err(db_error)?;
        }
    }

    let all_nodes: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT pos_key FROM repertoire_nodes WHERE repertoire_id = ?1")
            .map_err(db_error)?;
        let iter = stmt
            .query_map(params![repertoire_id], |row| row.get(0))
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };
    for node_key in all_nodes {
        if !reachable.contains(&node_key) {
            tx.execute(
                "DELETE FROM repertoire_nodes WHERE repertoire_id = ?1 AND pos_key = ?2",
                params![repertoire_id, node_key],
            )
            .map_err(db_error)?;
        }
    }

    tx.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now_ms(), repertoire_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

/// Promove uma variante para ser a linha principal na posição pai.
pub fn promote_repertoire_edge(path: &Path, repertoire_id: i64, edge_id: i64) -> AppResult<()> {
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let parent: Option<String> = tx
        .query_row(
            "SELECT parent_pos_key FROM repertoire_edges WHERE id = ?1 AND repertoire_id = ?2",
            params![edge_id, repertoire_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let Some(parent_key) = parent else {
        return Err("Variante não encontrada no repertório.".into());
    };
    tx.execute(
        "UPDATE repertoire_edges SET is_mainline = 0 WHERE repertoire_id = ?1 AND parent_pos_key = ?2",
        params![repertoire_id, parent_key],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE repertoire_edges SET is_mainline = 1, priority_order = -1 WHERE id = ?1 AND repertoire_id = ?2",
        params![edge_id, repertoire_id],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now_ms(), repertoire_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

pub fn update_repertoire_edge(
    path: &Path,
    repertoire_id: i64,
    edge_id: i64,
    comment: &str,
    nag: &str,
    is_preferred: bool,
) -> AppResult<()> {
    let conn = connect(path)?;
    conn.execute(
        "UPDATE repertoire_edges
         SET comment = ?1, nag = ?2, is_preferred = ?3
         WHERE id = ?4 AND repertoire_id = ?5",
        params![
            comment.trim(),
            nag.trim(),
            i64::from(is_preferred),
            edge_id,
            repertoire_id
        ],
    )
    .map_err(db_error)?;
    conn.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now_ms(), repertoire_id],
    )
    .map_err(db_error)?;
    Ok(())
}

pub fn update_repertoire_node(
    path: &Path,
    repertoire_id: i64,
    pos_key: &str,
    comment: &str,
    markings: &[BoardMarking],
) -> AppResult<()> {
    let markings_json = serde_json::to_string(markings)
        .map_err(|e| format!("Falha ao serializar marcações: {e}"))?;
    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "UPDATE repertoire_nodes
         SET comment = ?1, markings_json = ?2, updated_at_ms = ?3
         WHERE repertoire_id = ?4 AND pos_key = ?5",
        params![comment.trim(), markings_json, now, repertoire_id, pos_key],
    )
    .map_err(db_error)?;
    conn.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now, repertoire_id],
    )
    .map_err(db_error)?;
    Ok(())
}

pub fn link_reference_game(
    path: &Path,
    repertoire_id: i64,
    pos_key: &str,
    game_id: i64,
    note: &str,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "INSERT INTO repertoire_reference_games (repertoire_id, pos_key, game_id, note, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(repertoire_id, pos_key, game_id) DO UPDATE SET note = excluded.note",
            params![repertoire_id, pos_key, game_id, note.trim(), now_ms()],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn unlink_reference_game(
    path: &Path,
    repertoire_id: i64,
    pos_key: &str,
    game_id: i64,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "DELETE FROM repertoire_reference_games
             WHERE repertoire_id = ?1 AND pos_key = ?2 AND game_id = ?3",
            params![repertoire_id, pos_key, game_id],
        )
        .map_err(db_error)?;
    Ok(())
}

// ============================================================================
// Importação e exportação de repertórios em PGN com variantes recursivas `(...)`
// ============================================================================

#[derive(Debug)]
enum PgnToken {
    San(String),
    Comment(String),
    Nag(String),
    LParen,
    RParen,
}

fn tokenize_pgn_tree(pgn: &str) -> Vec<PgnToken> {
    let mut out = Vec::new();
    let bytes = pgn.as_bytes();
    let mut i = 0;
    let mut in_tag = false;
    let mut in_tag_quote = false;
    let mut in_line_comment = false;
    let mut line_start = true;
    let mut word = String::new();

    let flush_word = |w: &mut String, tokens: &mut Vec<PgnToken>| {
        if w.is_empty() {
            return;
        }
        let tok = std::mem::take(w);
        if matches!(tok.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*")
            || tok.ends_with('.')
            || tok.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            return;
        }
        if tok.starts_with('$') {
            tokens.push(PgnToken::Nag(tok));
            return;
        }
        let stripped = tok.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        if !stripped.is_empty() && !matches!(stripped, "1-0" | "0-1" | "1/2-1/2" | "*") {
            tokens.push(PgnToken::San(stripped.to_owned()));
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
                    let next = pgn[i..].chars().next().unwrap_or('\0');
                    i += next.len_utf8();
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
        if in_line_comment {
            if is_nl {
                in_line_comment = false;
                line_start = true;
            }
            i += step;
            continue;
        }
        if is_nl {
            flush_word(&mut word, &mut out);
            line_start = true;
            i += step;
            continue;
        }
        if (line_start && ch == '%') || ch == ';' {
            flush_word(&mut word, &mut out);
            in_line_comment = true;
            line_start = false;
            i += step;
            continue;
        }
        if ch == '[' {
            flush_word(&mut word, &mut out);
            in_tag = true;
            in_tag_quote = false;
            line_start = false;
            i += step;
            continue;
        }
        if ch == '{' {
            flush_word(&mut word, &mut out);
            i += step;
            let start = i;
            while i < bytes.len() {
                let c = pgn[i..].chars().next().unwrap_or('\0');
                if c == '}' {
                    let comment = pgn[start..i].trim().to_owned();
                    if !comment.is_empty() {
                        out.push(PgnToken::Comment(comment));
                    }
                    i += c.len_utf8();
                    break;
                }
                i += c.len_utf8();
            }
            line_start = false;
            continue;
        }
        if ch == '(' {
            flush_word(&mut word, &mut out);
            out.push(PgnToken::LParen);
            line_start = false;
            i += step;
            continue;
        }
        if ch == ')' {
            flush_word(&mut word, &mut out);
            out.push(PgnToken::RParen);
            line_start = false;
            i += step;
            continue;
        }
        if ch.is_ascii_whitespace() {
            flush_word(&mut word, &mut out);
        } else {
            word.push(ch);
        }
        line_start = false;
        i += step;
    }
    flush_word(&mut word, &mut out);
    out
}

/// Importa um PGN completo com variantes aninhadas `(...)`, comentários `{...}` e NAGs
/// diretamente na árvore persistente do repertório, unificando transposições automaticamente.
pub fn import_pgn_into_repertoire(
    path: &Path,
    repertoire_id: i64,
    pgn: &str,
) -> AppResult<RepertoireImportReport> {
    let summary = list_repertoires(path)?
        .into_iter()
        .find(|r| r.id == repertoire_id)
        .ok_or_else(|| "Repertório não encontrado.".to_string())?;
    let start_fen = pgn_tag_value(pgn, "FEN")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| summary.root_fen.clone());
    let root_board = validate_fen(&start_fen)?;

    let tokens = tokenize_pgn_tree(pgn);
    if tokens.is_empty() {
        return Err("O PGN não contém lances válidos para importar.".into());
    }

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let book = opening_book();

    let mut existing_nodes: HashSet<String> = {
        let mut stmt = tx
            .prepare("SELECT pos_key FROM repertoire_nodes WHERE repertoire_id = ?1")
            .map_err(db_error)?;
        let iter = stmt
            .query_map(params![repertoire_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };
    let mut existing_edges: HashSet<(String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT parent_pos_key, move_uci FROM repertoire_edges WHERE repertoire_id = ?1",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map(params![repertoire_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };

    let root_key = repertoire_pos_key(&root_board);
    if existing_nodes.insert(root_key.clone()) {
        tx.execute(
            "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
             VALUES (?1, ?2, ?3, '', '[]', '', '', ?4)",
            params![repertoire_id, root_key, start_fen, now],
        )
        .map_err(db_error)?;
    }

    struct BranchFrame {
        current: Board,
        before_last: Board,
        last_edge: Option<(String, String)>,
    }

    let mut stack = vec![BranchFrame {
        current: root_board.clone(),
        before_last: root_board,
        last_edge: None,
    }];

    let mut moves_added = 0usize;
    let mut transpositions_merged = 0usize;
    let mut comments_imported = 0usize;

    for token in tokens {
        match token {
            PgnToken::LParen => {
                // Uma variante `(...)` no PGN começa na posição ANTES do último lance da linha pai.
                let parent_before = stack
                    .last()
                    .map(|f| f.before_last.clone())
                    .ok_or("Estrutura de variantes inválida no PGN.")?;
                stack.push(BranchFrame {
                    current: parent_before.clone(),
                    before_last: parent_before,
                    last_edge: None,
                });
            }
            PgnToken::RParen => {
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            PgnToken::Comment(comment) => {
                if let Some(frame) = stack.last() {
                    if let Some((parent_key, uci)) = &frame.last_edge {
                        tx.execute(
                            "UPDATE repertoire_edges SET comment = ?1
                             WHERE repertoire_id = ?2 AND parent_pos_key = ?3 AND move_uci = ?4",
                            params![comment, repertoire_id, parent_key, uci],
                        )
                        .map_err(db_error)?;
                        comments_imported += 1;
                    } else {
                        let cur_key = repertoire_pos_key(&frame.current);
                        tx.execute(
                            "UPDATE repertoire_nodes SET comment = ?1, updated_at_ms = ?2
                             WHERE repertoire_id = ?3 AND pos_key = ?4",
                            params![comment, now, repertoire_id, cur_key],
                        )
                        .map_err(db_error)?;
                        comments_imported += 1;
                    }
                }
            }
            PgnToken::Nag(nag) => {
                if let Some(frame) = stack.last() {
                    if let Some((parent_key, uci)) = &frame.last_edge {
                        tx.execute(
                            "UPDATE repertoire_edges SET nag = ?1
                             WHERE repertoire_id = ?2 AND parent_pos_key = ?3 AND move_uci = ?4",
                            params![nag, repertoire_id, parent_key, uci],
                        )
                        .map_err(db_error)?;
                    }
                }
            }
            PgnToken::San(raw_san) => {
                let on_main_branch = stack.len() == 1;
                let frame = stack
                    .last_mut()
                    .ok_or("Pilha vazia ao importar PGN de repertório.")?;
                let cleaned = raw_san.trim_end_matches(['!', '?']);
                let mv = parse_san_move(&frame.current, cleaned)
                    .map_err(|_| format!("Lance SAN inválido no PGN do repertório: {raw_san}"))?;
                if !frame.current.is_legal(mv) {
                    return Err(format!("Lance ilegal no PGN do repertório: {raw_san}"));
                }
                let parent_board = frame.current.clone();
                let parent_key = repertoire_pos_key(&parent_board);
                let move_uci = move_to_standard_uci(&parent_board, mv);
                let move_san = move_to_san(&parent_board, mv);
                let mut child_board = parent_board.clone();
                child_board.play_unchecked(mv);
                let child_fen = child_board.to_string();
                let child_key = repertoire_pos_key(&child_board);

                let already_had_node = !existing_nodes.insert(child_key.clone());
                let is_new_edge = existing_edges.insert((parent_key.clone(), move_uci.clone()));
                if is_new_edge && already_had_node {
                    transpositions_merged += 1;
                }

                if !already_had_node {
                    let book_entry = book.lookup_by_pos_key(&child_key);
                    tx.execute(
                        "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
                         VALUES (?1, ?2, ?3, '', '[]', ?4, ?5, ?6)",
                        params![
                            repertoire_id,
                            child_key,
                            child_fen,
                            book_entry.map(|e| e.eco.as_str()).unwrap_or(""),
                            book_entry.map(|e| e.full_name.as_str()).unwrap_or(""),
                            now
                        ],
                    )
                    .map_err(db_error)?;
                }

                if is_new_edge {
                    let sibling_count: i64 = tx
                        .query_row(
                            "SELECT COUNT(*) FROM repertoire_edges WHERE repertoire_id = ?1 AND parent_pos_key = ?2",
                            params![repertoire_id, parent_key],
                            |row| row.get(0),
                        )
                        .map_err(db_error)?;
                    let is_main = i64::from(sibling_count == 0);
                    let is_pref = i64::from(sibling_count == 0 || on_main_branch);
                    tx.execute(
                        "INSERT INTO repertoire_edges (
                            repertoire_id, parent_pos_key, move_uci, move_san, child_pos_key,
                            is_mainline, is_preferred, priority_order, comment, nag, created_at_ms
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '', '', ?9)",
                        params![
                            repertoire_id,
                            parent_key,
                            move_uci,
                            move_san,
                            child_key,
                            is_main,
                            is_pref,
                            sibling_count as i32,
                            now,
                        ],
                    )
                    .map_err(db_error)?;
                    moves_added += 1;
                }

                frame.before_last = parent_board;
                frame.current = child_board;
                frame.last_edge = Some((parent_key, move_uci));
            }
        }
    }

    tx.execute(
        "UPDATE repertoires SET updated_at_ms = ?1 WHERE id = ?2",
        params![now, repertoire_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    Ok(RepertoireImportReport {
        moves_added,
        transpositions_merged,
        comments_imported,
    })
}

/// Exporta o repertório completo em PGN padrão com todas as variantes recursivas `(...)`,
/// comentários `{...}`, NAGs e proteção contra ciclos de transposição.
pub fn export_repertoire_pgn(path: &Path, repertoire_id: i64) -> AppResult<String> {
    let tree = load_repertoire_tree(path, repertoire_id)?;
    let mut children_by_parent: BTreeMap<&str, Vec<&RepertoireEdge>> = BTreeMap::new();
    for edge in &tree.edges {
        children_by_parent
            .entry(edge.parent_pos_key.as_str())
            .or_default()
            .push(edge);
    }
    let nodes_by_key: HashMap<&str, &RepertoireNode> =
        tree.nodes.iter().map(|n| (n.pos_key.as_str(), n)).collect();

    let mut out = String::new();
    out.push_str(&format!(
        "[Event \"Repertório ChessForge: {}\"]\n",
        tree.repertoire.name.replace('"', "'")
    ));
    out.push_str(&format!(
        "[White \"{}\"]\n",
        if tree.repertoire.color == "white" {
            "Repertório (Brancas)"
        } else {
            "Adversário"
        }
    ));
    out.push_str(&format!(
        "[Black \"{}\"]\n",
        if tree.repertoire.color == "black" {
            "Repertório (Pretas)"
        } else {
            "Adversário"
        }
    ));
    if tree.repertoire.root_fen != STANDARD_START_FEN {
        out.push_str("[SetUp \"1\"]\n");
        out.push_str(&format!("[FEN \"{}\"]\n", tree.repertoire.root_fen));
    }
    out.push_str("[Result \"*\"]\n\n");

    let root_board = validate_fen(&tree.repertoire.root_fen)?;
    if let Some(root_node) = nodes_by_key.get(tree.root_pos_key.as_str()) {
        if !root_node.comment.is_empty() {
            out.push_str(&format!(
                "{{ {} }} ",
                root_node.comment.replace(['{', '}'], "")
            ));
        }
    }

    let mut visited_edges = HashSet::new();
    write_pgn_branch(
        &tree.root_pos_key,
        &root_board,
        1,
        true,
        &children_by_parent,
        &nodes_by_key,
        &mut visited_edges,
        &mut out,
    );
    out.push_str("*\n");
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn write_pgn_branch<'a>(
    pos_key: &str,
    board: &Board,
    fullmove: u32,
    need_black_number: bool,
    children_by_parent: &BTreeMap<&'a str, Vec<&'a RepertoireEdge>>,
    nodes_by_key: &HashMap<&'a str, &'a RepertoireNode>,
    visited_edges: &mut HashSet<i64>,
    out: &mut String,
) {
    let Some(edges) = children_by_parent.get(pos_key) else {
        return;
    };
    let Some((main_edge, sidelines)) = edges.split_first() else {
        return;
    };
    if !visited_edges.insert(main_edge.id) {
        return;
    }

    let is_white = board.side_to_move() == Color::White;
    if is_white {
        out.push_str(&format!("{fullmove}. "));
    } else if need_black_number {
        out.push_str(&format!("{fullmove}... "));
    }
    out.push_str(&main_edge.move_san);
    if !main_edge.nag.is_empty() {
        out.push(' ');
        out.push_str(&main_edge.nag);
    }
    if !main_edge.comment.is_empty() {
        out.push_str(&format!(
            " {{ {} }}",
            main_edge.comment.replace(['{', '}'], "")
        ));
    }
    out.push(' ');

    // Escreve as variantes alternativas irmãs logo após o lance principal.
    for side in sidelines {
        if !visited_edges.insert(side.id) {
            continue;
        }
        out.push_str("( ");
        if is_white {
            out.push_str(&format!("{fullmove}. "));
        } else {
            out.push_str(&format!("{fullmove}... "));
        }
        out.push_str(&side.move_san);
        if !side.nag.is_empty() {
            out.push(' ');
            out.push_str(&side.nag);
        }
        if !side.comment.is_empty() {
            out.push_str(&format!(" {{ {} }}", side.comment.replace(['{', '}'], "")));
        }
        out.push(' ');

        if let Some(child_node) = nodes_by_key.get(side.child_pos_key.as_str()) {
            if let Ok(child_board) = validate_fen(&child_node.fen) {
                let next_fm = if is_white { fullmove } else { fullmove + 1 };
                write_pgn_branch(
                    &side.child_pos_key,
                    &child_board,
                    next_fm,
                    !side.comment.is_empty(),
                    children_by_parent,
                    nodes_by_key,
                    visited_edges,
                    out,
                );
            }
        }
        out.push_str(") ");
    }

    // Continua na linha principal.
    if let Some(child_node) = nodes_by_key.get(main_edge.child_pos_key.as_str()) {
        if let Ok(child_board) = validate_fen(&child_node.fen) {
            let next_fm = if is_white { fullmove } else { fullmove + 1 };
            let force_num = !sidelines.is_empty() || !main_edge.comment.is_empty();
            write_pgn_branch(
                &main_edge.child_pos_key,
                &child_board,
                next_fm,
                force_num,
                children_by_parent,
                nodes_by_key,
                visited_edges,
                out,
            );
        }
    }
}
