use cozy_chess::{util::parse_uci_move, Board};
use rusqlite::{params, CachedStatement, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

use crate::{
    persistence::{connect, db_error, MAX_PGN_BYTES},
    AppResult,
};

const PAGE_SIZE: usize = 30;
const MAX_BATCH_BYTES: usize = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInput {
    pub(crate) pgn: String,
    initial_fen: String,
    moves: Vec<String>,
    white: String,
    black: String,
    event: String,
    site: String,
    played_on: String,
    round: String,
    pub(crate) result: GameResult,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum GameResult {
    #[serde(rename = "1-0")]
    White,
    #[serde(rename = "0-1")]
    Black,
    #[serde(rename = "1/2-1/2")]
    Draw,
    #[serde(rename = "*")]
    Unfinished,
}

impl GameResult {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::White => "1-0",
            Self::Black => "0-1",
            Self::Draw => "1/2-1/2",
            Self::Unfinished => "*",
        }
    }
}

#[derive(Serialize)]
pub struct ImportCounts {
    pub(crate) inserted: usize,
    pub(crate) duplicates: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    id: i64,
    white: String,
    black: String,
    event: String,
    played_on: String,
    result: String,
    ply_count: u32,
    sources: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameQuery {
    before_id: Option<i64>,
    search: String,
    result: Option<GameResult>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePage {
    games: Vec<GameSummary>,
    next_cursor: Option<i64>,
}

fn fingerprint(game: &GameInput) -> AppResult<[u8; 32]> {
    let headers = [
        &game.white,
        &game.black,
        &game.event,
        &game.site,
        &game.played_on,
        &game.round,
    ];
    if game.pgn.len() > MAX_PGN_BYTES
        || game.pgn.trim().is_empty()
        || game.initial_fen.len() > 128
        || game.moves.is_empty()
        || game.moves.len() > 2048
        || headers
            .iter()
            .any(|tag| tag.len() > 2048 || tag.chars().any(char::is_control))
    {
        return Err("Uma partida excede os limites de importação.".into());
    }

    let fields: Vec<_> = game.initial_fen.split(' ').collect();
    if fields.len() != 6 {
        return Err("Posição inicial inválida no catálogo.".into());
    }
    let root = fields[..4].join(" ");
    let mut board = Board::from_fen(&format!("{root} 0 1"), false)
        .map_err(|_| "Posição inicial inválida no catálogo.")?;
    for uci in &game.moves {
        if !matches!(uci.len(), 4 | 5) || !uci.is_ascii() {
            return Err("Lance inválido no catálogo.".into());
        }
        let next = parse_uci_move(&board, uci).map_err(|_| "Lance inválido no catálogo.")?;
        board
            .try_play(next)
            .map_err(|_| "Lance ilegal no catálogo.")?;
    }

    let mut hash = Sha256::new();
    hash.update(b"chessforge-local-game-v1");
    let mut field = |value: &str| {
        hash.update((value.len() as u32).to_le_bytes());
        hash.update(value.as_bytes());
    };
    field(&root);
    for header in headers {
        let normalized = header
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        field(&normalized);
    }
    field(game.result.as_str());
    for uci in &game.moves {
        field(uci);
    }
    Ok(hash.finalize().into())
}

const INSERT_GAME: &str = "INSERT INTO games (fingerprint, white, black, event, site, played_on, round, result, search_text, initial_fen, ply_count, pgn)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
    ON CONFLICT(fingerprint) DO NOTHING";

fn insert_game(
    statement: &mut CachedStatement<'_>,
    game: &GameInput,
    key: &[u8; 32],
) -> AppResult<usize> {
    let search_text = format!("{}\n{}\n{}", game.white, game.black, game.event).to_lowercase();
    statement
        .execute(params![
            key.as_slice(),
            game.white,
            game.black,
            game.event,
            game.site,
            game.played_on,
            game.round,
            game.result.as_str(),
            search_text,
            game.initial_fen,
            game.moves.len() as u32,
            game.pgn,
        ])
        .map_err(db_error)
}

pub fn import(path: &Path, games: Vec<GameInput>) -> AppResult<ImportCounts> {
    if games.len() > 40 || games.iter().map(|game| game.pgn.len()).sum::<usize>() > MAX_BATCH_BYTES
    {
        return Err("O lote de partidas excede o limite de importação.".into());
    }
    let fingerprints = games
        .iter()
        .map(fingerprint)
        .collect::<AppResult<Vec<_>>>()?;
    let mut db = connect(path)?;
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut inserted = 0;
    {
        let mut stmt = transaction.prepare_cached(INSERT_GAME).map_err(db_error)?;
        for (game, key) in games.iter().zip(fingerprints) {
            inserted += insert_game(&mut stmt, game, &key)?;
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(ImportCounts {
        inserted,
        duplicates: games.len() - inserted,
    })
}

#[derive(Default)]
pub(crate) struct SourceGame {
    pub external_id: String,
    pub played_at_ms: Option<i64>,
    pub white_rating: Option<u32>,
    pub black_rating: Option<u32>,
    pub modality: Option<String>,
    pub time_control: Option<String>,
    pub rated: Option<bool>,
    pub eco: Option<String>,
}

pub(crate) struct RemoteImportCounts {
    pub(crate) inserted: usize,
    pub(crate) duplicates: usize,
    pub(crate) rejected: usize,
}

pub(crate) fn existing_source_ids(
    path: &Path,
    platform: &str,
    external_ids: &[String],
) -> AppResult<HashSet<String>> {
    let mut found = HashSet::new();
    if external_ids.is_empty() {
        return Ok(found);
    }
    let db = connect(path)?;
    let mut stmt = db
        .prepare_cached("SELECT 1 FROM game_sources WHERE platform = ?1 AND external_id = ?2")
        .map_err(db_error)?;
    for external_id in external_ids {
        let seen = stmt
            .query_row(params![platform, external_id], |_| Ok(()))
            .optional()
            .map_err(db_error)?
            .is_some();
        if seen {
            found.insert(external_id.clone());
        }
    }
    Ok(found)
}

pub(crate) fn import_remote(
    path: &Path,
    platform: &str,
    games: Vec<(GameInput, SourceGame)>,
) -> AppResult<RemoteImportCounts> {
    let mut db = connect(path)?;
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut inserted = 0;
    let mut duplicates = 0;
    let mut rejected = 0;
    {
        let mut statement = transaction.prepare_cached(INSERT_GAME).map_err(db_error)?;
        for (game, source) in &games {
            let seen = transaction
                .query_row(
                    "SELECT 1 FROM game_sources WHERE platform = ?1 AND external_id = ?2",
                    params![platform, source.external_id],
                    |_| Ok(()),
                )
                .optional()
                .map_err(db_error)?
                .is_some();
            if seen {
                duplicates += 1;
                continue;
            }
            let Ok(key) = fingerprint(game) else {
                rejected += 1;
                continue;
            };
            let added = insert_game(&mut statement, game, &key)?;
            inserted += added;
            if added == 0 {
                duplicates += 1;
            }
            let id: i64 = transaction
                .query_row(
                    "SELECT id FROM games WHERE fingerprint = ?1",
                    [key.as_slice()],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            transaction.execute(
                "INSERT INTO game_sources (platform, external_id, game_id, played_at_ms, white_rating, black_rating, modality, time_control, rated, eco)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![platform, source.external_id, id, source.played_at_ms, source.white_rating, source.black_rating, source.modality, source.time_control, source.rated, source.eco],
            ).map_err(db_error)?;
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(RemoteImportCounts {
        inserted,
        duplicates,
        rejected,
    })
}

pub fn list(path: &Path, query: GameQuery) -> AppResult<GamePage> {
    let search = query.search.trim().to_lowercase();
    if search.len() > 512 {
        return Err("O texto da busca é longo demais.".into());
    }
    let db = connect(path)?;
    // Evita varredura desnecessária em search_text quando a busca está vazia, aproveitando o índice (result, id).
    let (sql, values): (&str, Vec<rusqlite::types::Value>) = match (query.result, search.is_empty())
    {
        (Some(result), true) => (
            "SELECT id, white, black, event, played_on, result, ply_count,
             (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = games.id) FROM games
             WHERE result = ?1 AND id < ?2 ORDER BY id DESC LIMIT ?3",
            vec![
                result.as_str().to_string().into(),
                query.before_id.unwrap_or(i64::MAX).into(),
                ((PAGE_SIZE + 1) as i64).into(),
            ],
        ),
        (None, true) => (
            "SELECT id, white, black, event, played_on, result, ply_count,
             (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = games.id) FROM games
             WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
            vec![
                query.before_id.unwrap_or(i64::MAX).into(),
                ((PAGE_SIZE + 1) as i64).into(),
            ],
        ),
        (Some(result), false) => (
            "SELECT id, white, black, event, played_on, result, ply_count,
             (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = games.id) FROM games
             WHERE result = ?1 AND id < ?2 AND instr(search_text, ?3) > 0 ORDER BY id DESC LIMIT ?4",
            vec![
                result.as_str().to_string().into(),
                query.before_id.unwrap_or(i64::MAX).into(),
                search.into(),
                ((PAGE_SIZE + 1) as i64).into(),
            ],
        ),
        (None, false) => (
            "SELECT id, white, black, event, played_on, result, ply_count,
             (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = games.id) FROM games
             WHERE id < ?1 AND instr(search_text, ?2) > 0 ORDER BY id DESC LIMIT ?3",
            vec![
                query.before_id.unwrap_or(i64::MAX).into(),
                search.into(),
                ((PAGE_SIZE + 1) as i64).into(),
            ],
        ),
    };
    let mut stmt = db.prepare(sql).map_err(db_error)?;
    let mut games = stmt
        .query_map(rusqlite::params_from_iter(values), |row| {
            Ok(GameSummary {
                id: row.get(0)?,
                white: row.get(1)?,
                black: row.get(2)?,
                event: row.get(3)?,
                played_on: row.get(4)?,
                result: row.get(5)?,
                ply_count: row.get(6)?,
                sources: row
                    .get::<_, Option<String>>(7)?
                    .map_or_else(Vec::new, |source| {
                        source.split(',').map(str::to_owned).collect()
                    }),
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let next_cursor = if games.len() > PAGE_SIZE {
        games.truncate(PAGE_SIZE);
        games.last().map(|game| game.id)
    } else {
        None
    };
    Ok(GamePage { games, next_cursor })
}

pub fn game_pgn(path: &Path, id: i64) -> AppResult<String> {
    connect(path)?
        .query_row("SELECT pgn FROM games WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "Partida indisponível no catálogo.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(round: usize) -> GameInput {
        GameInput {
            pgn: "[White \"Álvaro\"]\n\n1. e4 e5 1-0".into(),
            initial_fen: Board::default().to_string(),
            moves: vec!["e2e4".into(), "e7e5".into()],
            white: "Álvaro".into(),
            black: "Beatriz".into(),
            event: "Taça de Inverno".into(),
            site: String::new(),
            played_on: "2026.11.27".into(),
            round: round.to_string(),
            result: GameResult::White,
        }
    }

    #[test]
    fn deduplicates_the_same_game_with_annotations_and_keeps_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("catalog.sqlite");
        let first = game(1);
        let mut annotated = game(1);
        annotated.pgn = "1. e4 {comentário} e5 1-0".into();
        assert_eq!(import(&db, vec![first]).unwrap().inserted, 1);
        let again = import(&db, vec![annotated, game(2)]).unwrap();
        assert_eq!((again.inserted, again.duplicates), (1, 1));
        assert_eq!(game_pgn(&db, 1).unwrap(), game(1).pgn);
    }

    #[test]
    fn links_local_pgn_and_deduplicates_remote_identity_even_when_headers_change() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("catalog.sqlite");
        let supplied = |id: &str| SourceGame {
            external_id: id.into(),
            white_rating: Some(1700),
            ..Default::default()
        };
        import(&db, vec![game(1)]).unwrap();
        let attached =
            import_remote(&db, "lichess", vec![(game(1), supplied("Ab1234Cd"))]).unwrap();
        assert_eq!(
            (attached.inserted, attached.duplicates, attached.rejected),
            (0, 1, 0)
        );
        let replayed =
            import_remote(&db, "lichess", vec![(game(2), supplied("Ab1234Cd"))]).unwrap();
        assert_eq!(
            (replayed.inserted, replayed.duplicates, replayed.rejected),
            (0, 1, 0)
        );
        let known =
            existing_source_ids(&db, "lichess", &["Ab1234Cd".into(), "Novo9999".into()]).unwrap();
        assert!(known.contains("Ab1234Cd"));
        assert!(!known.contains("Novo9999"));
        let mut bad = game(3);
        bad.moves[0] = "e2e5".into();
        let mixed = import_remote(
            &db,
            "lichess",
            vec![(bad, supplied("Bad00001")), (game(4), supplied("Good0001"))],
        )
        .unwrap();
        assert_eq!(
            (mixed.inserted, mixed.duplicates, mixed.rejected),
            (1, 0, 1)
        );
        assert!(import_remote(&db, "other", vec![(game(2), supplied("Ab1234Cd"))]).is_err());
        let page = list(
            &db,
            GameQuery {
                search: String::new(),
                result: None,
                before_id: None,
            },
        )
        .unwrap();
        assert_eq!(page.games.len(), 2);
        assert_eq!(page.games[1].sources, ["lichess"]);
        let rating: u32 = connect(&db)
            .unwrap()
            .query_row(
                "SELECT white_rating FROM game_sources WHERE external_id = 'Ab1234Cd'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rating, 1700);
    }

    #[test]
    fn lists_filtered_pages_by_cursor_and_rejects_illegal_batches_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("catalog.sqlite");
        let mut illegal = game(0);
        illegal.moves[0] = "e2e5".into();
        assert!(import(&db, vec![game(99), illegal]).is_err());
        assert_eq!(
            import(&db, (1..=32).map(game).collect()).unwrap().inserted,
            32
        );
        let mut black_win = game(33);
        black_win.result = GameResult::Black;
        import(&db, vec![black_win]).unwrap();

        let query = |before_id| GameQuery {
            before_id,
            search: "ÁLVARO".into(),
            result: Some(GameResult::White),
        };
        let first = list(&db, query(None)).unwrap();
        assert_eq!(first.games.len(), 30);
        assert_eq!(first.games[0].id, 32);
        let next = list(&db, query(first.next_cursor)).unwrap();
        assert_eq!(
            next.games.iter().map(|game| game.id).collect::<Vec<_>>(),
            [2, 1]
        );
        assert!(next.next_cursor.is_none());
    }
}
