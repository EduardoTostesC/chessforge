use cozy_chess::{util::parse_uci_move, Board};
use rusqlite::{params, CachedStatement, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

use crate::{
    persistence::{
        connect, db_error, fold_search_text, sanitize_eco, sanitize_time_control, MAX_PGN_BYTES,
    },
    AppResult,
};

const PAGE_SIZE: usize = 30;
const MAX_BATCH_BYTES: usize = 1024 * 1024;
const MAX_SEARCH_TOKENS: usize = 6;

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
    #[serde(default)]
    eco: String,
    #[serde(default)]
    white_elo: Option<u32>,
    #[serde(default)]
    black_elo: Option<u32>,
    #[serde(default)]
    time_control: String,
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

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceFilter {
    Pgn,
    Chesscom,
    Lichess,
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
    eco: String,
    white_rating: Option<u32>,
    black_rating: Option<u32>,
    modality: Option<String>,
    time_control: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameQuery {
    before_id: Option<i64>,
    search: String,
    result: Option<GameResult>,
    #[serde(default)]
    source: Option<SourceFilter>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePage {
    games: Vec<GameSummary>,
    next_cursor: Option<i64>,
    total_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioOverview {
    total_games: usize,
    local_pgn_games: usize,
    chesscom_games: usize,
    lichess_games: usize,
    recent_games: Vec<GameSummary>,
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

const INSERT_GAME: &str = "INSERT INTO games (fingerprint, white, black, event, site, played_on, round, result, search_text, search_folded, initial_fen, ply_count, pgn, eco, white_elo, black_elo, time_control)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
    ON CONFLICT(fingerprint) DO NOTHING";

fn insert_game(
    statement: &mut CachedStatement<'_>,
    game: &GameInput,
    key: &[u8; 32],
) -> AppResult<usize> {
    let eco = sanitize_eco(&game.eco);
    let time_control = sanitize_time_control(&game.time_control);
    let search_text = format!("{}\n{}\n{}", game.white, game.black, game.event).to_lowercase();
    let search_folded = fold_search_text(&format!(
        "{} {} {} {}",
        game.white, game.black, game.event, eco
    ));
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
            search_folded,
            game.initial_fen,
            game.moves.len() as u32,
            game.pgn,
            eco,
            game.white_elo,
            game.black_elo,
            time_control,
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
            // Enriquece o registro local existente com metadados sanitizados da API quando ausentes.
            let src_eco = source
                .eco
                .as_deref()
                .map(sanitize_eco)
                .filter(|value| !value.is_empty());
            let src_tc = source
                .time_control
                .as_deref()
                .map(sanitize_time_control)
                .filter(|value| !value.is_empty());
            let (stored_white, stored_black, stored_event, stored_eco, stored_w_elo, stored_b_elo, stored_tc): (
                String,
                String,
                String,
                String,
                Option<u32>,
                Option<u32>,
                String,
            ) = transaction
                .query_row(
                    "SELECT white, black, event, eco, white_elo, black_elo, time_control FROM games WHERE id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                        ))
                    },
                )
                .map_err(db_error)?;
            let next_eco = if stored_eco.is_empty() {
                src_eco.unwrap_or_default()
            } else {
                stored_eco.clone()
            };
            let next_w_elo = stored_w_elo.or(source.white_rating);
            let next_b_elo = stored_b_elo.or(source.black_rating);
            let next_tc = if stored_tc.is_empty() {
                src_tc.unwrap_or_default()
            } else {
                stored_tc.clone()
            };
            if next_eco != stored_eco
                || next_w_elo != stored_w_elo
                || next_b_elo != stored_b_elo
                || next_tc != stored_tc
            {
                let folded = fold_search_text(&format!(
                    "{stored_white} {stored_black} {stored_event} {next_eco}"
                ));
                transaction
                    .execute(
                        "UPDATE games
                         SET eco = ?1, white_elo = ?2, black_elo = ?3, time_control = ?4, search_folded = ?5
                         WHERE id = ?6",
                        params![next_eco, next_w_elo, next_b_elo, next_tc, folded, id],
                    )
                    .map_err(db_error)?;
            }
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(RemoteImportCounts {
        inserted,
        duplicates,
        rejected,
    })
}

const SUMMARY_SELECT: &str = "SELECT g.id, g.white, g.black, g.event, g.played_on, g.result, g.ply_count,
    (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = g.id),
    g.eco,
    COALESCE((SELECT white_rating FROM game_sources WHERE game_id = g.id AND white_rating IS NOT NULL LIMIT 1), g.white_elo),
    COALESCE((SELECT black_rating FROM game_sources WHERE game_id = g.id AND black_rating IS NOT NULL LIMIT 1), g.black_elo),
    (SELECT modality FROM game_sources WHERE game_id = g.id AND modality IS NOT NULL AND modality != '' LIMIT 1),
    CASE WHEN g.time_control != '' THEN g.time_control ELSE COALESCE((SELECT time_control FROM game_sources WHERE game_id = g.id AND time_control IS NOT NULL LIMIT 1), '') END
    FROM games g";

fn map_summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameSummary> {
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
        eco: row.get(8)?,
        white_rating: row.get(9)?,
        black_rating: row.get(10)?,
        modality: row.get(11)?,
        time_control: row.get(12)?,
    })
}

pub fn list(path: &Path, query: GameQuery) -> AppResult<GamePage> {
    let folded_search = fold_search_text(query.search.trim());
    if folded_search.len() > 512 {
        return Err("O texto da busca é longo demais.".into());
    }
    let tokens: Vec<String> = folded_search
        .split_whitespace()
        .take(MAX_SEARCH_TOKENS)
        .map(str::to_owned)
        .collect();

    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(db_error)?;
    let mut where_parts: Vec<String> = Vec::new();
    let mut filter_values: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(result) = query.result {
        filter_values.push(result.as_str().to_string().into());
        where_parts.push(format!("g.result = ?{}", filter_values.len()));
    }
    match query.source {
        Some(SourceFilter::Pgn) => {
            where_parts
                .push("NOT EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id)".into());
        }
        Some(SourceFilter::Chesscom) => {
            where_parts.push(
                "EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id AND gs.platform = 'chesscom')"
                    .into(),
            );
        }
        Some(SourceFilter::Lichess) => {
            where_parts.push(
                "EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id AND gs.platform = 'lichess')"
                    .into(),
            );
        }
        None => {}
    }
    for token in tokens {
        filter_values.push(token.into());
        where_parts.push(format!(
            "instr(g.search_folded, ?{}) > 0",
            filter_values.len()
        ));
    }

    let filter_clause = if where_parts.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", where_parts.join(" AND "))
    };

    let count_sql = format!("SELECT count(*) FROM games g{filter_clause}");
    let total_count: usize = tx
        .query_row(
            &count_sql,
            rusqlite::params_from_iter(filter_values.clone()),
            |row| row.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;

    let mut page_values = filter_values;
    page_values.push(query.before_id.unwrap_or(i64::MAX).into());
    let before_param = page_values.len();
    page_values.push(((PAGE_SIZE + 1) as i64).into());
    let limit_param = page_values.len();

    let page_where = if where_parts.is_empty() {
        format!(" WHERE g.id < ?{before_param}")
    } else {
        format!(
            " WHERE {} AND g.id < ?{before_param}",
            where_parts.join(" AND ")
        )
    };
    let list_sql = format!("{SUMMARY_SELECT}{page_where} ORDER BY g.id DESC LIMIT ?{limit_param}");

    let mut games = {
        let mut stmt = tx.prepare(&list_sql).map_err(db_error)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(page_values), map_summary_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        rows
    };
    let next_cursor = if games.len() > PAGE_SIZE {
        games.truncate(PAGE_SIZE);
        games.last().map(|game| game.id)
    } else {
        None
    };
    Ok(GamePage {
        games,
        next_cursor,
        total_count,
    })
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

pub fn delete_game(path: &Path, id: i64) -> AppResult<()> {
    let deleted = connect(path)?
        .execute("DELETE FROM games WHERE id = ?1", [id])
        .map_err(db_error)?;
    if deleted == 0 {
        return Err("Partida não encontrada no catálogo.".into());
    }
    Ok(())
}

pub fn overview(path: &Path) -> AppResult<StudioOverview> {
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(db_error)?;
    let total_games: i64 = tx
        .query_row("SELECT count(*) FROM games", [], |row| row.get(0))
        .map_err(db_error)?;
    let chesscom_games: i64 = tx
        .query_row(
            "SELECT count(DISTINCT game_id) FROM game_sources WHERE platform = 'chesscom'",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let lichess_games: i64 = tx
        .query_row(
            "SELECT count(DISTINCT game_id) FROM game_sources WHERE platform = 'lichess'",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let local_pgn_games: i64 = tx
        .query_row(
            "SELECT count(*) FROM games g WHERE NOT EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id)",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;

    let recent_sql = format!("{SUMMARY_SELECT} ORDER BY g.id DESC LIMIT 5");
    let recent_games = {
        let mut stmt = tx.prepare(&recent_sql).map_err(db_error)?;
        let rows = stmt
            .query_map([], map_summary_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        rows
    };

    Ok(StudioOverview {
        total_games: total_games.max(0) as usize,
        local_pgn_games: local_pgn_games.max(0) as usize,
        chesscom_games: chesscom_games.max(0) as usize,
        lichess_games: lichess_games.max(0) as usize,
        recent_games,
    })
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
            eco: "C20".into(),
            white_elo: Some(1780),
            black_elo: Some(1755),
            time_control: "600+0".into(),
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
            modality: Some("rapid".into()),
            eco: Some("C50".into()),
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
                source: Some(SourceFilter::Lichess),
                before_id: None,
            },
        )
        .unwrap();
        assert_eq!(page.total_count, 2);
        assert_eq!(page.games.len(), 2);
        assert_eq!(page.games[1].sources, ["lichess"]);
        assert_eq!(page.games[1].white_rating, Some(1700));
        assert_eq!(page.games[1].modality.as_deref(), Some("rapid"));
    }

    #[test]
    fn lists_filtered_pages_by_cursor_supports_accent_free_multi_token_search_and_delete() {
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

        // Busca sem acentos e multi-palavra: "alvaro taca c20" encontra "Álvaro" / "Taça de Inverno" / "C20".
        let query = |before_id| GameQuery {
            before_id,
            search: "alvaro taca c20".into(),
            result: Some(GameResult::White),
            source: Some(SourceFilter::Pgn),
        };
        let first = list(&db, query(None)).unwrap();
        assert_eq!(first.total_count, 32);
        assert_eq!(first.games.len(), 30);
        assert_eq!(first.games[0].id, 32);
        assert_eq!(first.games[0].eco, "C20");
        assert_eq!(first.games[0].white_rating, Some(1780));
        let next = list(&db, query(first.next_cursor)).unwrap();
        assert_eq!(
            next.games.iter().map(|game| game.id).collect::<Vec<_>>(),
            [2, 1]
        );
        assert!(next.next_cursor.is_none());

        // Exclusão e resumo de visão geral.
        delete_game(&db, 33).unwrap();
        assert!(delete_game(&db, 9999).is_err());
        let summary = overview(&db).unwrap();
        assert_eq!(summary.total_games, 32);
        assert_eq!(summary.local_pgn_games, 32);
        assert_eq!(summary.chesscom_games, 0);
        assert_eq!(summary.recent_games.len(), 5);
    }
}
