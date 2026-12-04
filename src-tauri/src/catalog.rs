use cozy_chess::util::parse_uci_move;
use rusqlite::{params, CachedStatement, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

use crate::{
    engine::validate_fen,
    normalization::{
        classify_modality, extract_pgn_clocks, extract_pgn_opening_name, extract_pgn_source_url,
        extract_pgn_termination, parse_date_filter_ms, parse_pgn_timestamps_ms,
        sanitize_short_text, sanitize_url, NormalizedModality,
    },
    persistence::{
        connect, db_error, fold_search_text, pgn_tag_value, sanitize_eco, sanitize_time_control,
        MAX_PGN_BYTES,
    },
    profiles::{match_local_pgn_owner, GameOwnership, PlayerColor},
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
    pub(crate) white: String,
    pub(crate) black: String,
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
    #[serde(default)]
    opening_name: String,
    #[serde(default)]
    termination: String,
    #[serde(default)]
    source_url: String,
    #[serde(default)]
    ownership: Option<GameOwnership>,
    #[serde(default)]
    profile_id: Option<i64>,
}

impl GameInput {
    pub(crate) fn force_opponent_ownership(&mut self) {
        self.ownership = Some(GameOwnership::Opponent);
        self.profile_id = None;
    }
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayerOutcomeFilter {
    Win,
    Draw,
    Loss,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnalysisStatusFilter {
    Pending,
    Analyzed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogSort {
    #[default]
    ImportedDesc,
    PlayedDesc,
    PlayedAsc,
    RatingDesc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCursor {
    pub sort_value: i64,
    pub id: i64,
}

#[derive(Serialize)]
pub struct ImportCounts {
    pub inserted: usize,
    pub duplicates: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    pub id: i64,
    pub white: String,
    pub black: String,
    pub event: String,
    pub played_on: String,
    pub result: String,
    pub ply_count: u32,
    pub sources: Vec<String>,
    pub eco: String,
    pub white_rating: Option<u32>,
    pub black_rating: Option<u32>,
    pub modality: Option<String>,
    pub time_control: String,
    pub ownership: String,
    pub profile_id: Option<i64>,
    pub player_color: Option<String>,
    pub played_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub raw_modality: String,
    pub normalized_modality: String,
    pub modality_method: String,
    pub time_control_raw: String,
    pub time_control_normalized: String,
    pub initial_time_sec: Option<u32>,
    pub increment_sec: Option<u32>,
    pub time_control_origin: String,
    pub termination: String,
    pub opening_name: String,
    pub rated: Option<bool>,
    pub source_url: String,
    pub has_clocks: bool,
    pub analysis_status: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameQuery {
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub cursor: Option<PageCursor>,
    #[serde(default)]
    pub sort_by: CatalogSort,
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub result: Option<GameResult>,
    #[serde(default)]
    pub source: Option<SourceFilter>,
    #[serde(default)]
    pub profile_id: Option<i64>,
    #[serde(default)]
    pub account_id: Option<i64>,
    #[serde(default)]
    pub ownership: Option<GameOwnership>,
    #[serde(default)]
    pub modality: Option<NormalizedModality>,
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
    #[serde(default)]
    pub player_outcome: Option<PlayerOutcomeFilter>,
    #[serde(default)]
    pub player_color: Option<PlayerColor>,
    #[serde(default)]
    pub min_rating: Option<u32>,
    #[serde(default)]
    pub max_rating: Option<u32>,
    #[serde(default)]
    pub opening: Option<String>,
    #[serde(default)]
    pub opponent: Option<String>,
    #[serde(default)]
    pub analysis_status: Option<AnalysisStatusFilter>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePage {
    pub games: Vec<GameSummary>,
    pub next_cursor: Option<i64>,
    pub next_page_cursor: Option<PageCursor>,
    pub total_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioOverview {
    pub total_games: usize,
    pub local_pgn_games: usize,
    pub chesscom_games: usize,
    pub lichess_games: usize,
    pub recent_games: Vec<GameSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedTombstone {
    pub platform: String,
    pub external_id: String,
    pub deleted_at: String,
    pub white: String,
    pub black: String,
    pub played_on: String,
    pub source_url: String,
    pub has_pgn_snapshot: bool,
    pub pgn: String,
}

fn valid_optional_elo(elo: Option<u32>) -> bool {
    elo.is_none_or(|value| (10..=4000).contains(&value))
}

fn sanitize_optional_elo(elo: Option<u32>) -> Option<u32> {
    elo.filter(|value| (10..=4000).contains(value))
}

fn normalize_header_token(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn disambiguator_tag(pgn: &str, tag: &str) -> Option<String> {
    pgn_tag_value(pgn, tag)
        .map(|value| normalize_header_token(&value))
        .filter(|value| !value.is_empty() && value != "?" && value != "-")
}

fn remote_disambiguated_fingerprint(
    platform: &str,
    external_id: &str,
    base_key: &[u8; 32],
) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"chessforge-remote-game-v2");
    hash.update((platform.len() as u32).to_le_bytes());
    hash.update(platform.as_bytes());
    hash.update((external_id.len() as u32).to_le_bytes());
    hash.update(external_id.as_bytes());
    hash.update(base_key);
    hash.finalize().into()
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
        || !valid_optional_elo(game.white_elo)
        || !valid_optional_elo(game.black_elo)
        || headers
            .iter()
            .any(|tag| tag.len() > 2048 || tag.chars().any(char::is_control))
    {
        return Err("Uma partida excede os limites de importação.".into());
    }

    let mut board = validate_fen(&game.initial_fen)
        .map_err(|_| "Posição inicial inválida no catálogo.".to_string())?;
    let fields: Vec<_> = game.initial_fen.split(' ').collect();
    let root = fields[..4].join(" ");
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
        let normalized = normalize_header_token(header);
        field(&normalized);
    }
    field(game.result.as_str());
    for uci in &game.moves {
        field(uci);
    }
    // Inclui identificadores temporais/links presentes no PGN para distinguir partidas
    // legitimamente diferentes no mesmo dia com sequência idêntica de lances.
    let disambiguators: Vec<(&str, String)> = ["UTCTime", "StartTime", "Link"]
        .into_iter()
        .filter_map(|tag| disambiguator_tag(&game.pgn, tag).map(|value| (tag, value)))
        .collect();
    if !disambiguators.is_empty() {
        field("chessforge-disambiguators-v1");
        for (tag, value) in disambiguators {
            field(tag);
            field(&value);
        }
    }
    Ok(hash.finalize().into())
}

const INSERT_GAME: &str = "INSERT INTO games (
    fingerprint, white, black, event, site, played_on, round, result,
    search_text, search_folded, initial_fen, ply_count, pgn,
    eco, white_elo, black_elo, time_control,
    ownership, profile_id, player_color, played_at_ms, ended_at_ms,
    raw_modality, normalized_modality, modality_method,
    time_control_raw, time_control_normalized, initial_time_sec, increment_sec, time_control_origin,
    termination, opening_name, rated, source_url, has_clocks, clocks_json, analysis_status
) VALUES (
    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
    ?9, ?10, ?11, ?12, ?13,
    ?14, ?15, ?16, ?17,
    ?18, ?19, ?20, ?21, ?22,
    ?23, ?24, ?25,
    ?26, ?27, ?28, ?29, ?30,
    ?31, ?32, ?33, ?34, ?35, ?36, 'pending'
) ON CONFLICT(fingerprint) DO NOTHING";

struct GameInsertContext<'a> {
    platform: Option<&'a str>,
    ownership: GameOwnership,
    profile_id: Option<i64>,
    player_color: Option<PlayerColor>,
    source: Option<&'a SourceGame>,
}

fn insert_game(
    statement: &mut CachedStatement<'_>,
    game: &GameInput,
    key: &[u8; 32],
    ctx: &GameInsertContext<'_>,
) -> AppResult<usize> {
    let eco = {
        let from_game = sanitize_eco(&game.eco);
        if !from_game.is_empty() {
            from_game
        } else {
            ctx.source
                .and_then(|s| s.eco.as_deref())
                .map(sanitize_eco)
                .unwrap_or_default()
        }
    };
    let raw_tc_input = {
        let from_source = ctx
            .source
            .and_then(|s| s.time_control.as_deref())
            .map(sanitize_time_control)
            .unwrap_or_default();
        if !from_source.is_empty() {
            from_source
        } else {
            sanitize_time_control(&game.time_control)
        }
    };
    let classification = classify_modality(
        ctx.platform,
        ctx.source.and_then(|s| s.modality.as_deref()),
        &raw_tc_input,
    );
    let (pgn_start, pgn_end) = parse_pgn_timestamps_ms(&game.pgn);
    let played_at_ms = ctx
        .source
        .and_then(|s| s.started_at_ms.or(s.played_at_ms))
        .or(pgn_start);
    let ended_at_ms = ctx.source.and_then(|s| s.ended_at_ms).or(pgn_end);

    let opening_name = {
        let from_src = ctx
            .source
            .and_then(|s| s.opening_name.as_deref())
            .map(sanitize_short_text)
            .unwrap_or_default();
        if !from_src.is_empty() {
            from_src
        } else {
            let from_in = sanitize_short_text(&game.opening_name);
            if !from_in.is_empty() {
                from_in
            } else {
                extract_pgn_opening_name(&game.pgn)
            }
        }
    };
    let termination = {
        let from_src = ctx
            .source
            .and_then(|s| s.termination.as_deref())
            .map(sanitize_short_text)
            .unwrap_or_default();
        if !from_src.is_empty() {
            from_src
        } else {
            let from_in = sanitize_short_text(&game.termination);
            if !from_in.is_empty() {
                from_in
            } else {
                extract_pgn_termination(&game.pgn)
            }
        }
    };
    let source_url = {
        let from_src = ctx
            .source
            .and_then(|s| s.source_url.as_deref())
            .map(sanitize_url)
            .unwrap_or_default();
        if !from_src.is_empty() {
            from_src
        } else {
            let from_in = sanitize_url(&game.source_url);
            if !from_in.is_empty() {
                from_in
            } else {
                extract_pgn_source_url(&game.pgn)
            }
        }
    };
    let rated = ctx.source.and_then(|s| s.rated).map(i64::from);
    let white_elo = game.white_elo.or_else(|| {
        ctx.source
            .and_then(|s| sanitize_optional_elo(s.white_rating))
    });
    let black_elo = game.black_elo.or_else(|| {
        ctx.source
            .and_then(|s| sanitize_optional_elo(s.black_rating))
    });
    let (has_clocks, clocks_json) = extract_pgn_clocks(&game.pgn);

    let search_text = format!("{}\n{}\n{}", game.white, game.black, game.event).to_lowercase();
    let search_folded = fold_search_text(&format!(
        "{} {} {} {} {}",
        game.white, game.black, game.event, eco, opening_name
    ));
    let time_control_display = if !classification.time_control.normalized.is_empty() {
        classification.time_control.normalized.clone()
    } else {
        classification.time_control.raw.clone()
    };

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
            white_elo,
            black_elo,
            time_control_display,
            ctx.ownership.as_str(),
            ctx.profile_id,
            ctx.player_color.map(PlayerColor::as_str),
            played_at_ms,
            ended_at_ms,
            classification.raw_modality,
            classification.normalized_modality.as_str(),
            classification.method,
            classification.time_control.raw,
            classification.time_control.normalized,
            classification.time_control.initial_sec,
            classification.time_control.increment_sec,
            classification.time_control.origin,
            termination,
            opening_name,
            rated,
            source_url,
            i64::from(has_clocks),
            clocks_json,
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
            let (ownership, profile_id, player_color) = match game.ownership {
                Some(GameOwnership::Reference) => (GameOwnership::Reference, None, None),
                Some(GameOwnership::Opponent) => (GameOwnership::Opponent, None, None),
                Some(GameOwnership::Personal) => {
                    let matched = match_local_pgn_owner(&transaction, &game.white, &game.black)?;
                    (
                        GameOwnership::Personal,
                        game.profile_id.or_else(|| matched.map(|(p, _)| p)),
                        matched.map(|(_, c)| c),
                    )
                }
                None => {
                    if let Some((pid, color)) =
                        match_local_pgn_owner(&transaction, &game.white, &game.black)?
                    {
                        (GameOwnership::Personal, Some(pid), Some(color))
                    } else {
                        (GameOwnership::Reference, None, None)
                    }
                }
            };
            let ctx = GameInsertContext {
                platform: None,
                ownership,
                profile_id,
                player_color,
                source: None,
            };
            inserted += insert_game(&mut stmt, game, &key, &ctx)?;
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(ImportCounts {
        inserted,
        duplicates: games.len() - inserted,
    })
}

#[derive(Clone, Default)]
pub struct SourceGame {
    pub external_id: String,
    pub played_at_ms: Option<i64>,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub white_rating: Option<u32>,
    pub black_rating: Option<u32>,
    pub modality: Option<String>,
    pub time_control: Option<String>,
    pub rated: Option<bool>,
    pub eco: Option<String>,
    pub opening_name: Option<String>,
    pub termination: Option<String>,
    pub source_url: Option<String>,
    pub account_id: Option<i64>,
    pub profile_id: Option<i64>,
    pub player_color: Option<PlayerColor>,
    pub ownership: Option<GameOwnership>,
}

pub struct RemoteImportCounts {
    pub inserted: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub rejected: usize,
}

#[derive(Default)]
pub struct KnownSources {
    pub active: HashSet<String>,
    pub deleted: HashSet<String>,
}

pub fn existing_source_ids(
    path: &Path,
    platform: &str,
    external_ids: &[String],
) -> AppResult<KnownSources> {
    let mut found = KnownSources::default();
    if external_ids.is_empty() {
        return Ok(found);
    }
    let db = connect(path)?;
    let mut active_stmt = db
        .prepare_cached("SELECT 1 FROM game_sources WHERE platform = ?1 AND external_id = ?2")
        .map_err(db_error)?;
    let mut deleted_stmt = db
        .prepare_cached(
            "SELECT 1 FROM deleted_game_sources WHERE platform = ?1 AND external_id = ?2",
        )
        .map_err(db_error)?;
    for external_id in external_ids {
        let seen = active_stmt
            .query_row(params![platform, external_id], |_| Ok(()))
            .optional()
            .map_err(db_error)?
            .is_some();
        if seen {
            found.active.insert(external_id.clone());
            continue;
        }
        let tombstoned = deleted_stmt
            .query_row(params![platform, external_id], |_| Ok(()))
            .optional()
            .map_err(db_error)?
            .is_some();
        if tombstoned {
            found.deleted.insert(external_id.clone());
        }
    }
    Ok(found)
}

pub fn import_remote(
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
    let mut skipped = 0;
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
            let tombstoned = transaction
                .query_row(
                    "SELECT 1 FROM deleted_game_sources WHERE platform = ?1 AND external_id = ?2",
                    params![platform, source.external_id],
                    |_| Ok(()),
                )
                .optional()
                .map_err(db_error)?
                .is_some();
            if tombstoned {
                skipped += 1;
                continue;
            }
            let Ok(key) = fingerprint(game) else {
                rejected += 1;
                continue;
            };
            let white_rating = sanitize_optional_elo(source.white_rating);
            let black_rating = sanitize_optional_elo(source.black_rating);
            let ownership = source.ownership.unwrap_or_else(|| {
                if source.profile_id.is_some() {
                    GameOwnership::Personal
                } else {
                    GameOwnership::Opponent
                }
            });
            let ctx = GameInsertContext {
                platform: Some(platform),
                ownership,
                profile_id: source.profile_id,
                player_color: source.player_color,
                source: Some(source),
            };
            let mut effective_key = key;
            let mut added = insert_game(&mut statement, game, &effective_key, &ctx)?;
            let mut id: i64 = transaction
                .query_row(
                    "SELECT id FROM games WHERE fingerprint = ?1",
                    [effective_key.as_slice()],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if added == 0 {
                // Jamais colapsa dois external_ids distintos da mesma plataforma no mesmo game_id.
                let same_platform_conflict = transaction
                    .query_row(
                        "SELECT 1 FROM game_sources WHERE game_id = ?1 AND platform = ?2 LIMIT 1",
                        params![id, platform],
                        |_| Ok(()),
                    )
                    .optional()
                    .map_err(db_error)?
                    .is_some();
                if same_platform_conflict {
                    effective_key =
                        remote_disambiguated_fingerprint(platform, &source.external_id, &key);
                    added = insert_game(&mut statement, game, &effective_key, &ctx)?;
                    id = transaction
                        .query_row(
                            "SELECT id FROM games WHERE fingerprint = ?1",
                            [effective_key.as_slice()],
                            |row| row.get(0),
                        )
                        .map_err(db_error)?;
                }
            }
            inserted += added;
            if added == 0 {
                duplicates += 1;
            }

            let raw_tc = source
                .time_control
                .as_deref()
                .map(sanitize_time_control)
                .unwrap_or_default();
            let classification =
                classify_modality(Some(platform), source.modality.as_deref(), &raw_tc);
            let (pgn_start, pgn_end) = parse_pgn_timestamps_ms(&game.pgn);
            let started_at_ms = source.started_at_ms.or(source.played_at_ms).or(pgn_start);
            let ended_at_ms = source.ended_at_ms.or(pgn_end);
            let src_url = source
                .source_url
                .as_deref()
                .map(sanitize_url)
                .unwrap_or_else(|| extract_pgn_source_url(&game.pgn));
            let src_opening = source
                .opening_name
                .as_deref()
                .map(sanitize_short_text)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| extract_pgn_opening_name(&game.pgn));
            let src_termination = source
                .termination
                .as_deref()
                .map(sanitize_short_text)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| extract_pgn_termination(&game.pgn));
            let (has_clocks, clocks_json) = extract_pgn_clocks(&game.pgn);

            transaction
                .execute(
                    "INSERT INTO game_sources (
                        platform, external_id, game_id, played_at_ms, white_rating, black_rating,
                        modality, time_control, rated, eco,
                        account_id, source_url, started_at_ms, ended_at_ms, player_color,
                        normalized_modality, modality_method, time_control_normalized,
                        initial_time_sec, increment_sec, termination, opening_name, has_clocks, clocks_json
                     ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6,
                        ?7, ?8, ?9, ?10,
                        ?11, ?12, ?13, ?14, ?15,
                        ?16, ?17, ?18,
                        ?19, ?20, ?21, ?22, ?23, ?24
                     )",
                    params![
                        platform,
                        source.external_id,
                        id,
                        started_at_ms,
                        white_rating,
                        black_rating,
                        source.modality,
                        source.time_control,
                        source.rated.map(i64::from),
                        source.eco,
                        source.account_id,
                        src_url,
                        started_at_ms,
                        ended_at_ms,
                        source.player_color.map(PlayerColor::as_str),
                        classification.normalized_modality.as_str(),
                        classification.method,
                        classification.time_control.normalized,
                        classification.time_control.initial_sec,
                        classification.time_control.increment_sec,
                        src_termination,
                        src_opening,
                        i64::from(has_clocks),
                        clocks_json,
                    ],
                )
                .map_err(db_error)?;

            // Enriquece o registro local existente com metadados ausentes sem sobrescrever o PGN original.
            if added == 0 {
                enrich_existing_game(
                    &transaction,
                    id,
                    source,
                    &classification,
                    started_at_ms,
                    ended_at_ms,
                    &src_url,
                    &src_opening,
                    &src_termination,
                    has_clocks,
                    &clocks_json,
                    white_rating,
                    black_rating,
                )?;
            }
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(RemoteImportCounts {
        inserted,
        duplicates,
        skipped,
        rejected,
    })
}

struct StoredGameMeta {
    white: String,
    black: String,
    event: String,
    eco: String,
    white_elo: Option<u32>,
    black_elo: Option<u32>,
    time_control: String,
    ownership: String,
    profile_id: Option<i64>,
    player_color: Option<String>,
    played_at_ms: Option<i64>,
    normalized_modality: String,
    opening_name: String,
    termination: String,
    source_url: String,
}

#[allow(clippy::too_many_arguments)]
fn enrich_existing_game(
    transaction: &rusqlite::Transaction<'_>,
    id: i64,
    source: &SourceGame,
    classification: &crate::normalization::ModalityClassification,
    started_at_ms: Option<i64>,
    ended_at_ms: Option<i64>,
    src_url: &str,
    src_opening: &str,
    src_termination: &str,
    has_clocks: bool,
    clocks_json: &str,
    white_rating: Option<u32>,
    black_rating: Option<u32>,
) -> AppResult<()> {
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

    let stored = transaction
        .query_row(
            "SELECT white, black, event, eco, white_elo, black_elo, time_control,
                    ownership, profile_id, player_color, played_at_ms,
                    normalized_modality, opening_name, termination, source_url
             FROM games WHERE id = ?1",
            [id],
            |row| {
                Ok(StoredGameMeta {
                    white: row.get(0)?,
                    black: row.get(1)?,
                    event: row.get(2)?,
                    eco: row.get(3)?,
                    white_elo: row.get(4)?,
                    black_elo: row.get(5)?,
                    time_control: row.get(6)?,
                    ownership: row.get(7)?,
                    profile_id: row.get(8)?,
                    player_color: row.get(9)?,
                    played_at_ms: row.get(10)?,
                    normalized_modality: row.get(11)?,
                    opening_name: row.get(12)?,
                    termination: row.get(13)?,
                    source_url: row.get(14)?,
                })
            },
        )
        .map_err(db_error)?;

    let StoredGameMeta {
        white: stored_white,
        black: stored_black,
        event: stored_event,
        eco: stored_eco,
        white_elo: stored_w_elo,
        black_elo: stored_b_elo,
        time_control: stored_tc,
        ownership: stored_ownership,
        profile_id: stored_profile,
        player_color: stored_color,
        played_at_ms: stored_played_at,
        normalized_modality: stored_norm_mod,
        opening_name: stored_opening,
        termination: stored_term,
        source_url: stored_url,
    } = stored;

    let next_eco = if stored_eco.is_empty() {
        src_eco.unwrap_or_default()
    } else {
        stored_eco
    };
    let next_w_elo = stored_w_elo.or(white_rating);
    let next_b_elo = stored_b_elo.or(black_rating);
    let next_tc = if stored_tc.is_empty() {
        src_tc.unwrap_or_default()
    } else {
        stored_tc
    };
    let (next_ownership, next_profile, next_color) =
        if stored_ownership != "personal" && source.profile_id.is_some() {
            (
                "personal".to_owned(),
                source.profile_id,
                source.player_color.map(|c| c.as_str().to_owned()),
            )
        } else {
            (
                stored_ownership,
                stored_profile,
                stored_color.or_else(|| source.player_color.map(|c| c.as_str().to_owned())),
            )
        };
    let next_played_at = stored_played_at.or(started_at_ms);
    let next_opening = if stored_opening.is_empty() {
        src_opening.to_owned()
    } else {
        stored_opening
    };
    let next_term = if stored_term.is_empty() {
        src_termination.to_owned()
    } else {
        stored_term
    };
    let next_url = if stored_url.is_empty() {
        src_url.to_owned()
    } else {
        stored_url
    };
    let update_modality = stored_norm_mod == "Unknown"
        && classification.normalized_modality != NormalizedModality::Unknown;
    let folded = fold_search_text(&format!(
        "{stored_white} {stored_black} {stored_event} {next_eco} {next_opening}"
    ));

    transaction
        .execute(
            "UPDATE games
             SET eco = ?1,
                 white_elo = ?2,
                 black_elo = ?3,
                 time_control = ?4,
                 ownership = ?5,
                 profile_id = ?6,
                 player_color = ?7,
                 played_at_ms = ?8,
                 ended_at_ms = COALESCE(ended_at_ms, ?9),
                 opening_name = ?10,
                 termination = ?11,
                 source_url = ?12,
                 rated = COALESCE(rated, ?13),
                 has_clocks = CASE WHEN has_clocks = 1 THEN 1 ELSE ?14 END,
                 clocks_json = CASE WHEN clocks_json != '' THEN clocks_json ELSE ?15 END,
                 raw_modality = CASE WHEN ?16 = 1 THEN ?17 ELSE raw_modality END,
                 normalized_modality = CASE WHEN ?16 = 1 THEN ?18 ELSE normalized_modality END,
                 modality_method = CASE WHEN ?16 = 1 THEN ?19 ELSE modality_method END,
                 time_control_raw = CASE WHEN time_control_raw = '' THEN ?20 ELSE time_control_raw END,
                 time_control_normalized = CASE WHEN time_control_normalized = '' THEN ?21 ELSE time_control_normalized END,
                 initial_time_sec = COALESCE(initial_time_sec, ?22),
                 increment_sec = COALESCE(increment_sec, ?23),
                 search_folded = ?24
             WHERE id = ?25",
            params![
                next_eco,
                next_w_elo,
                next_b_elo,
                next_tc,
                next_ownership,
                next_profile,
                next_color,
                next_played_at,
                ended_at_ms,
                next_opening,
                next_term,
                next_url,
                source.rated.map(i64::from),
                i64::from(has_clocks),
                clocks_json,
                i64::from(update_modality),
                classification.raw_modality,
                classification.normalized_modality.as_str(),
                classification.method,
                classification.time_control.raw,
                classification.time_control.normalized,
                classification.time_control.initial_sec,
                classification.time_control.increment_sec,
                folded,
                id,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

const SUMMARY_SELECT: &str = "SELECT g.id, g.white, g.black, g.event, g.played_on, g.result, g.ply_count,
    (SELECT group_concat(DISTINCT platform) FROM game_sources WHERE game_id = g.id),
    g.eco,
    COALESCE((SELECT white_rating FROM game_sources WHERE game_id = g.id AND white_rating IS NOT NULL ORDER BY platform, external_id LIMIT 1), g.white_elo),
    COALESCE((SELECT black_rating FROM game_sources WHERE game_id = g.id AND black_rating IS NOT NULL ORDER BY platform, external_id LIMIT 1), g.black_elo),
    COALESCE(NULLIF(g.raw_modality, ''), (SELECT modality FROM game_sources WHERE game_id = g.id AND modality IS NOT NULL AND modality != '' ORDER BY platform, external_id LIMIT 1)),
    CASE WHEN g.time_control != '' THEN g.time_control ELSE COALESCE((SELECT time_control FROM game_sources WHERE game_id = g.id AND time_control IS NOT NULL ORDER BY platform, external_id LIMIT 1), '') END,
    g.ownership,
    g.profile_id,
    g.player_color,
    g.played_at_ms,
    g.ended_at_ms,
    g.raw_modality,
    g.normalized_modality,
    g.modality_method,
    g.time_control_raw,
    g.time_control_normalized,
    g.initial_time_sec,
    g.increment_sec,
    g.time_control_origin,
    g.termination,
    g.opening_name,
    g.rated,
    g.source_url,
    g.has_clocks,
    g.analysis_status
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
        ownership: row.get(13)?,
        profile_id: row.get(14)?,
        player_color: row.get(15)?,
        played_at_ms: row.get(16)?,
        ended_at_ms: row.get(17)?,
        raw_modality: row.get(18)?,
        normalized_modality: row.get(19)?,
        modality_method: row.get(20)?,
        time_control_raw: row.get(21)?,
        time_control_normalized: row.get(22)?,
        initial_time_sec: row.get(23)?,
        increment_sec: row.get(24)?,
        time_control_origin: row.get(25)?,
        termination: row.get(26)?,
        opening_name: row.get(27)?,
        rated: row.get::<_, Option<i64>>(28)?.map(|v| v != 0),
        source_url: row.get(29)?,
        has_clocks: row.get::<_, i64>(30)? != 0,
        analysis_status: row.get(31)?,
    })
}

fn rating_expr() -> &'static str {
    "CASE
        WHEN g.player_color = 'white' THEN COALESCE(g.white_elo, (SELECT white_rating FROM game_sources gs WHERE gs.game_id = g.id AND gs.white_rating IS NOT NULL ORDER BY gs.platform, gs.external_id LIMIT 1), 0)
        WHEN g.player_color = 'black' THEN COALESCE(g.black_elo, (SELECT black_rating FROM game_sources gs WHERE gs.game_id = g.id AND gs.black_rating IS NOT NULL ORDER BY gs.platform, gs.external_id LIMIT 1), 0)
        ELSE max(COALESCE(g.white_elo, 0), COALESCE(g.black_elo, 0))
     END"
}

fn sort_key_for_game(game: &GameSummary, sort_by: CatalogSort) -> i64 {
    match sort_by {
        CatalogSort::ImportedDesc => game.id,
        CatalogSort::PlayedDesc | CatalogSort::PlayedAsc => game.played_at_ms.unwrap_or(0),
        CatalogSort::RatingDesc => match game.player_color.as_deref() {
            Some("white") => i64::from(game.white_rating.unwrap_or(0)),
            Some("black") => i64::from(game.black_rating.unwrap_or(0)),
            _ => i64::from(
                game.white_rating
                    .unwrap_or(0)
                    .max(game.black_rating.unwrap_or(0)),
            ),
        },
    }
}

pub fn list(path: &Path, query: GameQuery) -> AppResult<GamePage> {
    let raw_search = query.search.trim();
    if raw_search.len() > 1024 {
        return Err("O texto da busca é longo demais.".into());
    }
    let folded_search = fold_search_text(raw_search);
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
    if let Some(profile_id) = query.profile_id {
        filter_values.push(profile_id.into());
        where_parts.push(format!("g.profile_id = ?{}", filter_values.len()));
    }
    if let Some(account_id) = query.account_id {
        filter_values.push(account_id.into());
        where_parts.push(format!(
            "EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id AND gs.account_id = ?{})",
            filter_values.len()
        ));
    }
    if let Some(ownership) = query.ownership {
        filter_values.push(ownership.as_str().to_string().into());
        where_parts.push(format!("g.ownership = ?{}", filter_values.len()));
    }
    if let Some(modality) = query.modality {
        filter_values.push(modality.as_str().to_string().into());
        where_parts.push(format!("g.normalized_modality = ?{}", filter_values.len()));
    }
    if let Some(color) = query.player_color {
        filter_values.push(color.as_str().to_string().into());
        where_parts.push(format!("g.player_color = ?{}", filter_values.len()));
    }
    if let Some(outcome) = query.player_outcome {
        match outcome {
            PlayerOutcomeFilter::Win => where_parts.push(
                "((g.player_color = 'white' AND g.result = '1-0') OR (g.player_color = 'black' AND g.result = '0-1'))"
                    .into(),
            ),
            PlayerOutcomeFilter::Loss => where_parts.push(
                "((g.player_color = 'white' AND g.result = '0-1') OR (g.player_color = 'black' AND g.result = '1-0'))"
                    .into(),
            ),
            PlayerOutcomeFilter::Draw => {
                where_parts.push("(g.player_color IS NOT NULL AND g.result = '1/2-1/2')".into());
            }
        }
    }
    if let Some(date_from) = query
        .date_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(ms) = parse_date_filter_ms(date_from, false) {
            filter_values.push(ms.into());
            where_parts.push(format!("g.played_at_ms >= ?{}", filter_values.len()));
        } else {
            return Err("Data inicial inválida. Use o formato AAAA-MM-DD.".into());
        }
    }
    if let Some(date_to) = query
        .date_to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(ms) = parse_date_filter_ms(date_to, true) {
            filter_values.push(ms.into());
            where_parts.push(format!("g.played_at_ms <= ?{}", filter_values.len()));
        } else {
            return Err("Data final inválida. Use o formato AAAA-MM-DD.".into());
        }
    }
    if let Some(min_rating) = query.min_rating {
        filter_values.push(i64::from(min_rating).into());
        where_parts.push(format!("({}) >= ?{}", rating_expr(), filter_values.len()));
    }
    if let Some(max_rating) = query.max_rating {
        filter_values.push(i64::from(max_rating).into());
        where_parts.push(format!(
            "({}) > 0 AND ({}) <= ?{}",
            rating_expr(),
            rating_expr(),
            filter_values.len()
        ));
    }
    if let Some(opening) = query
        .opening
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if opening.len() > 128 {
            return Err("O filtro de abertura é longo demais.".into());
        }
        let folded = fold_search_text(opening);
        filter_values.push(folded.into());
        let param = filter_values.len();
        where_parts.push(format!(
            "(lower(g.eco) LIKE ?{param} || '%' OR instr(lower(g.opening_name), ?{param}) > 0 OR instr(g.search_folded, ?{param}) > 0)"
        ));
    }
    if let Some(opponent) = query
        .opponent
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if opponent.len() > 128 {
            return Err("O filtro de adversário é longo demais.".into());
        }
        let lower_opp = opponent.to_lowercase();
        filter_values.push(lower_opp.into());
        let param = filter_values.len();
        where_parts.push(format!(
            "((g.player_color = 'white' AND instr(lower(g.black), ?{param}) > 0)
              OR (g.player_color = 'black' AND instr(lower(g.white), ?{param}) > 0)
              OR (g.player_color IS NULL AND (instr(lower(g.white), ?{param}) > 0 OR instr(lower(g.black), ?{param}) > 0)))"
        ));
    }
    if let Some(status) = query.analysis_status {
        let label = match status {
            AnalysisStatusFilter::Pending => "pending",
            AnalysisStatusFilter::Analyzed => "analyzed",
        };
        filter_values.push(label.to_string().into());
        where_parts.push(format!("g.analysis_status = ?{}", filter_values.len()));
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
    let mut page_where_parts = where_parts;

    let (order_clause, keyset_clause) = match query.sort_by {
        CatalogSort::ImportedDesc => {
            let cursor_id = query
                .cursor
                .map(|c| c.id)
                .or(query.before_id)
                .unwrap_or(i64::MAX);
            page_values.push(cursor_id.into());
            let p_id = page_values.len();
            ("ORDER BY g.id DESC", Some(format!("g.id < ?{p_id}")))
        }
        CatalogSort::PlayedDesc => {
            let clause = query.cursor.map(|cursor| {
                page_values.push(cursor.sort_value.into());
                let p_val = page_values.len();
                page_values.push(cursor.id.into());
                let p_id = page_values.len();
                format!(
                    "(COALESCE(g.played_at_ms, 0) < ?{p_val} OR (COALESCE(g.played_at_ms, 0) = ?{p_val} AND g.id < ?{p_id}))"
                )
            });
            (
                "ORDER BY COALESCE(g.played_at_ms, 0) DESC, g.id DESC",
                clause,
            )
        }
        CatalogSort::PlayedAsc => {
            let clause = query.cursor.map(|cursor| {
                page_values.push(cursor.sort_value.into());
                let p_val = page_values.len();
                page_values.push(cursor.id.into());
                let p_id = page_values.len();
                format!(
                    "(COALESCE(g.played_at_ms, 0) > ?{p_val} OR (COALESCE(g.played_at_ms, 0) = ?{p_val} AND g.id > ?{p_id}))"
                )
            });
            ("ORDER BY COALESCE(g.played_at_ms, 0) ASC, g.id ASC", clause)
        }
        CatalogSort::RatingDesc => {
            let r_expr = rating_expr();
            let clause = query.cursor.map(|cursor| {
                page_values.push(cursor.sort_value.into());
                let p_val = page_values.len();
                page_values.push(cursor.id.into());
                let p_id = page_values.len();
                format!("(({r_expr}) < ?{p_val} OR (({r_expr}) = ?{p_val} AND g.id < ?{p_id}))")
            });
            (
                "ORDER BY CASE
                    WHEN g.player_color = 'white' THEN COALESCE(g.white_elo, (SELECT white_rating FROM game_sources gs WHERE gs.game_id = g.id AND gs.white_rating IS NOT NULL ORDER BY gs.platform, gs.external_id LIMIT 1), 0)
                    WHEN g.player_color = 'black' THEN COALESCE(g.black_elo, (SELECT black_rating FROM game_sources gs WHERE gs.game_id = g.id AND gs.black_rating IS NOT NULL ORDER BY gs.platform, gs.external_id LIMIT 1), 0)
                    ELSE max(COALESCE(g.white_elo, 0), COALESCE(g.black_elo, 0))
                 END DESC, g.id DESC",
                clause,
            )
        }
    };

    if let Some(clause) = keyset_clause {
        page_where_parts.push(clause);
    }
    page_values.push(((PAGE_SIZE + 1) as i64).into());
    let limit_param = page_values.len();

    let page_where = if page_where_parts.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", page_where_parts.join(" AND "))
    };
    let list_sql = format!("{SUMMARY_SELECT}{page_where} {order_clause} LIMIT ?{limit_param}");

    let mut games = {
        let mut stmt = tx.prepare(&list_sql).map_err(db_error)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(page_values), map_summary_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        rows
    };
    let (next_cursor, next_page_cursor) = if games.len() > PAGE_SIZE {
        games.truncate(PAGE_SIZE);
        let last = games.last();
        let next_id = last.map(|game| game.id);
        let next_page = last.map(|game| PageCursor {
            sort_value: sort_key_for_game(game, query.sort_by),
            id: game.id,
        });
        (next_id, next_page)
    } else {
        (None, None)
    };
    Ok(GamePage {
        games,
        next_cursor,
        next_page_cursor,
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
    let mut db = connect(path)?;
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    transaction
        .execute(
            "INSERT INTO deleted_game_sources (platform, external_id, white, black, played_on, source_url, pgn)
             SELECT gs.platform, gs.external_id, g.white, g.black, g.played_on,
                    CASE WHEN gs.source_url != '' THEN gs.source_url ELSE g.source_url END,
                    g.pgn
             FROM game_sources gs
             JOIN games g ON g.id = gs.game_id
             WHERE gs.game_id = ?1
             ON CONFLICT(platform, external_id) DO UPDATE SET
                 deleted_at = CURRENT_TIMESTAMP,
                 white = excluded.white,
                 black = excluded.black,
                 played_on = excluded.played_on,
                 source_url = excluded.source_url,
                 pgn = excluded.pgn",
            [id],
        )
        .map_err(db_error)?;
    let deleted = transaction
        .execute("DELETE FROM games WHERE id = ?1", [id])
        .map_err(db_error)?;
    if deleted == 0 {
        return Err("Partida não encontrada no catálogo.".into());
    }
    crate::pro_db::remove_game_from_fts(&transaction, id);
    transaction.commit().map_err(db_error)
}

pub fn list_deleted_tombstones(path: &Path, limit: usize) -> AppResult<Vec<DeletedTombstone>> {
    let clamped = limit.clamp(1, 200) as i64;
    let db = connect(path)?;
    let mut stmt = db
        .prepare(
            "SELECT platform, external_id, deleted_at, white, black, played_on, source_url, pgn
             FROM deleted_game_sources
             ORDER BY deleted_at DESC, platform ASC, external_id ASC
             LIMIT ?1",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([clamped], |row| {
            let pgn: String = row.get(7)?;
            Ok(DeletedTombstone {
                platform: row.get(0)?,
                external_id: row.get(1)?,
                deleted_at: row.get(2)?,
                white: row.get(3)?,
                black: row.get(4)?,
                played_on: row.get(5)?,
                source_url: row.get(6)?,
                has_pgn_snapshot: !pgn.trim().is_empty(),
                pgn,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

/// Remove o tombstone para permitir reimportação na próxima sincronização e,
/// se uma partida já validada a partir do snapshot PGN for enviada, restaura-a imediatamente.
pub fn restore_deleted_tombstone(
    path: &Path,
    platform: &str,
    external_id: &str,
    validated_game: Option<GameInput>,
) -> AppResult<bool> {
    if !matches!(platform, "chesscom" | "lichess") {
        return Err("Plataforma inválida para restauração.".into());
    }
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let meta: Option<(String,)> = tx
        .query_row(
            "SELECT source_url FROM deleted_game_sources WHERE platform = ?1 AND external_id = ?2",
            params![platform, external_id],
            |row| Ok((row.get(0)?,)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((source_url,)) = meta else {
        return Err("Registro excluído não encontrado.".into());
    };
    tx.execute(
        "DELETE FROM deleted_game_sources WHERE platform = ?1 AND external_id = ?2",
        params![platform, external_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    if let Some(game) = validated_game {
        let mut source = SourceGame {
            external_id: external_id.to_owned(),
            source_url: (!source_url.is_empty()).then_some(source_url),
            ..Default::default()
        };
        // Tenta vincular automaticamente à conta correspondente no banco local.
        {
            let mut conn = connect(path)?;
            let lookup_tx = conn
                .transaction_with_behavior(TransactionBehavior::Deferred)
                .map_err(db_error)?;
            if let Some((pid, color)) = match_local_pgn_owner(&lookup_tx, &game.white, &game.black)?
            {
                source.profile_id = Some(pid);
                source.player_color = Some(color);
                source.ownership = Some(GameOwnership::Personal);
            }
        }
        let report = import_remote(path, platform, vec![(game, source)])?;
        Ok(report.inserted > 0)
    } else {
        Ok(false)
    }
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

    let recent_sql =
        format!("{SUMMARY_SELECT} ORDER BY COALESCE(g.played_at_ms, 0) DESC, g.id DESC LIMIT 5");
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
    use cozy_chess::Board;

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
            opening_name: String::new(),
            termination: String::new(),
            source_url: String::new(),
            ownership: None,
            profile_id: None,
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
        assert!(known.active.contains("Ab1234Cd"));
        assert!(!known.active.contains("Novo9999"));
        assert!(known.deleted.is_empty());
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
                source: Some(SourceFilter::Lichess),
                ..Default::default()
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

        let query = |before_id| GameQuery {
            before_id,
            search: "alvaro taca c20".into(),
            result: Some(GameResult::White),
            source: Some(SourceFilter::Pgn),
            sort_by: CatalogSort::ImportedDesc,
            ..Default::default()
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

        delete_game(&db, 33).unwrap();
        assert!(delete_game(&db, 9999).is_err());
        let summary = overview(&db).unwrap();
        assert_eq!(summary.total_games, 32);
        assert_eq!(summary.local_pgn_games, 32);
        assert_eq!(summary.chesscom_games, 0);
        assert_eq!(summary.recent_games.len(), 5);
    }
}
