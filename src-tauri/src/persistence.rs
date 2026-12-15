use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use crate::{
    normalization::{
        classify_modality, extract_pgn_clocks, extract_pgn_opening_name, extract_pgn_source_url,
        extract_pgn_termination, parse_pgn_timestamps_ms, sanitize_short_text, sanitize_url,
    },
    AppResult,
};

static INITIALIZED_DBS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

fn initialized_dbs() -> &'static Mutex<HashSet<PathBuf>> {
    INITIALIZED_DBS.get_or_init(|| Mutex::new(HashSet::new()))
}

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_initial.sql"),
    include_str!("../migrations/002_games.sql"),
    include_str!("../migrations/003_online_sync.sql"),
    include_str!("../migrations/004_catalog_metadata.sql"),
    include_str!("../migrations/005_sync_tombstones.sql"),
    include_str!("../migrations/006_profiles_history_and_normalization.sql"),
    include_str!("../migrations/007_analysis_engine_queue_and_cache.sql"),
    include_str!("../migrations/008_player_intelligence.sql"),
    include_str!("../migrations/009_opening_intelligence_and_fsrs.sql"),
    include_str!("../migrations/010_academy_and_adaptive_coach.sql"),
    include_str!("../migrations/011_competitive_prep_pro.sql"),
    include_str!("../migrations/012_educational_academy_platform.sql"),
    include_str!("../migrations/013_tactical_academy.sql"),
    include_str!("../migrations/014_opening_academy.sql"),
    include_str!("../migrations/015_endgame_academy.sql"),
    include_str!("../migrations/016_strategy_academy.sql"),
    include_str!("../migrations/017_chessforge_library.sql"),
    include_str!("../migrations/018_interactive_books.sql"),
    include_str!("../migrations/019_onboarding_goals_and_training.sql"),
];
pub const MAX_PGN_BYTES: usize = 256 * 1024;

/// Normaliza texto latino removendo diacríticos comuns (NFC e marcas combinantes NFD)
/// e convertendo para minúsculas, permitindo busca tolerante a acentos.
pub(crate) fn fold_search_text(input: &str) -> String {
    let mut folded = String::with_capacity(input.len());
    for ch in input.chars().flat_map(char::to_lowercase) {
        if ('\u{0300}'..='\u{036f}').contains(&ch) {
            continue;
        }
        match ch {
            'ß' => {
                folded.push_str("ss");
                continue;
            }
            'æ' => {
                folded.push_str("ae");
                continue;
            }
            'œ' => {
                folded.push_str("oe");
                continue;
            }
            _ => {}
        }
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
            'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
            'ý' | 'ÿ' | 'ŷ' => 'y',
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ł' | 'ļ' | 'ĺ' | 'ľ' => 'l',
            'đ' | 'ð' | 'ď' => 'd',
            'ğ' | 'ģ' => 'g',
            'ķ' => 'k',
            'ř' | 'ŕ' | 'ŗ' => 'r',
            'ť' | 'ţ' | 'ț' => 't',
            _ => ch,
        };
        folded.push(mapped);
    }
    folded
}

pub(crate) fn sanitize_eco(input: &str) -> String {
    let trimmed = input.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 3
        && (b'A'..=b'E').contains(&bytes[0])
        && bytes[1..].iter().all(u8::is_ascii_digit)
    {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn sanitize_time_control(input: &str) -> String {
    let trimmed = input.trim();
    if !trimmed.is_empty()
        && trimmed != "?"
        && trimmed != "-"
        && trimmed.len() <= 48
        && !trimmed.chars().any(char::is_control)
    {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn parse_elo(input: &str) -> Option<u32> {
    let trimmed = input.trim();
    if !(2..=4).contains(&trimmed.len()) || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u32>().ok().filter(|&elo| elo <= 4000)
}

/// Extrai o valor de um cabeçalho PGN (inclusive quando há múltiplas tags na mesma linha),
/// interrompendo ao atingir o movetext.
pub(crate) fn pgn_tag_value(pgn: &str, tag: &str) -> Option<String> {
    let mut rest = pgn.trim_start_matches('\u{feff}');
    loop {
        rest = rest.trim_start();
        if !rest.starts_with('[') {
            return None;
        }
        let after_bracket = rest[1..].trim_start();
        let name_end = after_bracket
            .find(|ch: char| ch.is_ascii_whitespace() || ch == '"' || ch == ']')
            .unwrap_or(after_bracket.len());
        let name = &after_bracket[..name_end];
        let after_name = after_bracket[name_end..].trim_start();
        if !after_name.starts_with('"') {
            return None;
        }
        let bytes = after_name.as_bytes();
        let mut index = 1;
        let mut value = String::new();
        let mut escaped = false;
        let mut closed_quote = false;
        while index < bytes.len() {
            let ch = after_name[index..].chars().next()?;
            index += ch.len_utf8();
            if ch == '\n' || ch == '\r' {
                return None;
            }
            if escaped {
                value.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                closed_quote = true;
                break;
            } else {
                value.push(ch);
            }
        }
        if !closed_quote {
            return None;
        }
        let after_quote = after_name[index..].trim_start();
        let after_close = after_quote.strip_prefix(']')?;
        if name == tag {
            return Some(value);
        }
        rest = after_close;
    }
}

fn default_analysis_threads() -> u8 {
    2
}

fn default_analysis_hash_mb() -> u16 {
    64
}

fn default_background_analysis_threads() -> u8 {
    1
}

fn default_true_pref() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub engine_path: Option<String>,
    pub theme: Theme,
    #[serde(default)]
    pub sync_on_startup: bool,
    #[serde(default = "default_analysis_threads")]
    pub analysis_threads: u8,
    #[serde(default = "default_analysis_hash_mb")]
    pub analysis_hash_mb: u16,
    #[serde(default = "default_background_analysis_threads")]
    pub background_analysis_threads: u8,
    /// Desativado por padrão (Modo Simples). Quando true, exibe siglas e detalhes técnicos.
    #[serde(default)]
    pub show_advanced_technical: bool,
    #[serde(default = "default_true_pref")]
    pub enable_gamification: bool,
    #[serde(default)]
    pub reduce_animations: bool,
    #[serde(default = "default_true_pref")]
    pub sound_effects: bool,
    #[serde(default)]
    pub informal_blunder_label: bool,
    #[serde(default)]
    pub active_profile_id: Option<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine_path: None,
            theme: Theme::Dark,
            sync_on_startup: false,
            analysis_threads: default_analysis_threads(),
            analysis_hash_mb: default_analysis_hash_mb(),
            background_analysis_threads: default_background_analysis_threads(),
            show_advanced_technical: false,
            enable_gamification: true,
            reduce_animations: false,
            sound_effects: true,
            informal_blunder_label: false,
            active_profile_id: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub pgn: String,
    pub cursor: u32,
    pub flipped: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalData {
    pub settings: Settings,
    pub workspace: Option<Workspace>,
}

pub(crate) fn db_error(error: rusqlite::Error) -> String {
    format!("Falha no banco de dados local: {error}")
}

pub(crate) fn connect(path: &Path) -> AppResult<Connection> {
    let key = path.to_path_buf();
    let schema_version = MIGRATIONS.len() as i64;
    let cached = path.is_file()
        && initialized_dbs()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .contains(&key);

    if !cached {
        initialized_dbs()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .remove(&key);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .map_err(|error| format!("Falha ao preparar a pasta de dados: {error}"))?;
        }
    }

    let mut connection = Connection::open(path).map_err(db_error)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(db_error)?;

    if cached {
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(db_error)?;
        if version == schema_version {
            connection
                .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
                .map_err(db_error)?;
            return Ok(connection);
        }
        // Banco substituído externamente ou versão alterada: remove do cache e prepara novamente.
        initialized_dbs()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .remove(&key);
    }

    connection
        .execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
        )
        .map_err(db_error)?;
    migrate(&mut connection)?;
    initialized_dbs()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .insert(key);
    Ok(connection)
}

fn migrate(connection: &mut Connection) -> AppResult<()> {
    let version = |db: &Connection| {
        db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
            .map_err(db_error)
    };
    let schema_version = MIGRATIONS.len() as i64;
    if version(connection)? == schema_version {
        return Ok(());
    }

    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let previous = version(&transaction)?;
    if !(0..=schema_version).contains(&previous) {
        return Err("A versão do banco é incompatível com este ChessForge.".into());
    }
    for (offset, migration) in MIGRATIONS[previous as usize..].iter().enumerate() {
        transaction.execute_batch(migration).map_err(db_error)?;
        let applied_version = previous + (offset as i64) + 1;
        if applied_version == 4 {
            backfill_catalog_v4(&transaction)?;
        } else if applied_version == 6 {
            backfill_catalog_v6(&transaction)?;
        }
    }
    transaction
        .pragma_update(None, "user_version", schema_version)
        .map_err(db_error)?;
    transaction.commit().map_err(db_error)
}

struct BackfillRow {
    id: i64,
    white: String,
    black: String,
    event: String,
    pgn: String,
    src_eco: Option<String>,
    src_white_elo: Option<u32>,
    src_black_elo: Option<u32>,
    src_time_control: Option<String>,
}

fn backfill_catalog_v4(transaction: &rusqlite::Transaction<'_>) -> AppResult<()> {
    let mut rows: Vec<BackfillRow> = Vec::new();
    {
        let mut stmt = transaction
            .prepare(
                "SELECT g.id, g.white, g.black, g.event, g.pgn,
                 (SELECT eco FROM game_sources WHERE game_id = g.id AND eco IS NOT NULL AND eco != '' LIMIT 1),
                 (SELECT white_rating FROM game_sources WHERE game_id = g.id AND white_rating IS NOT NULL LIMIT 1),
                 (SELECT black_rating FROM game_sources WHERE game_id = g.id AND black_rating IS NOT NULL LIMIT 1),
                 (SELECT time_control FROM game_sources WHERE game_id = g.id AND time_control IS NOT NULL AND time_control != '' LIMIT 1)
                 FROM games g",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map([], |row| {
                Ok(BackfillRow {
                    id: row.get(0)?,
                    white: row.get(1)?,
                    black: row.get(2)?,
                    event: row.get(3)?,
                    pgn: row.get(4)?,
                    src_eco: row.get(5)?,
                    src_white_elo: row.get(6)?,
                    src_black_elo: row.get(7)?,
                    src_time_control: row.get(8)?,
                })
            })
            .map_err(db_error)?;
        for entry in iter {
            rows.push(entry.map_err(db_error)?);
        }
    }

    let mut update = transaction
        .prepare(
            "UPDATE games
             SET eco = ?1, white_elo = ?2, black_elo = ?3, time_control = ?4, search_folded = ?5
             WHERE id = ?6",
        )
        .map_err(db_error)?;

    for row in rows {
        let eco = row
            .src_eco
            .as_deref()
            .map(sanitize_eco)
            .filter(|value| !value.is_empty())
            .or_else(|| {
                pgn_tag_value(&row.pgn, "ECO")
                    .as_deref()
                    .map(sanitize_eco)
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default();
        let white_elo = row.src_white_elo.or_else(|| {
            pgn_tag_value(&row.pgn, "WhiteElo")
                .as_deref()
                .and_then(parse_elo)
        });
        let black_elo = row.src_black_elo.or_else(|| {
            pgn_tag_value(&row.pgn, "BlackElo")
                .as_deref()
                .and_then(parse_elo)
        });
        let time_control = row
            .src_time_control
            .as_deref()
            .map(sanitize_time_control)
            .filter(|value| !value.is_empty())
            .or_else(|| {
                pgn_tag_value(&row.pgn, "TimeControl")
                    .as_deref()
                    .map(sanitize_time_control)
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default();
        let folded = fold_search_text(&format!(
            "{} {} {} {}",
            row.white, row.black, row.event, eco
        ));
        update
            .execute(params![
                eco,
                white_elo,
                black_elo,
                time_control,
                folded,
                row.id
            ])
            .map_err(db_error)?;
    }
    Ok(())
}

struct BackfillV6Game {
    id: i64,
    white: String,
    black: String,
    event: String,
    eco: String,
    time_control: String,
    pgn: String,
    src_platform: Option<String>,
    src_external_id: Option<String>,
    src_played_at_ms: Option<i64>,
    src_modality: Option<String>,
    src_time_control: Option<String>,
    src_rated: Option<i64>,
}

fn backfill_catalog_v6(transaction: &rusqlite::Transaction<'_>) -> AppResult<()> {
    let mut rows: Vec<BackfillV6Game> = Vec::new();
    {
        let mut stmt = transaction
            .prepare(
                "SELECT g.id, g.white, g.black, g.event, g.eco, g.time_control, g.pgn,
                 (SELECT platform FROM game_sources WHERE game_id = g.id ORDER BY platform, external_id LIMIT 1),
                 (SELECT external_id FROM game_sources WHERE game_id = g.id ORDER BY platform, external_id LIMIT 1),
                 (SELECT played_at_ms FROM game_sources WHERE game_id = g.id AND played_at_ms IS NOT NULL ORDER BY platform, external_id LIMIT 1),
                 (SELECT modality FROM game_sources WHERE game_id = g.id AND modality IS NOT NULL AND modality != '' ORDER BY platform, external_id LIMIT 1),
                 (SELECT time_control FROM game_sources WHERE game_id = g.id AND time_control IS NOT NULL AND time_control != '' ORDER BY platform, external_id LIMIT 1),
                 (SELECT rated FROM game_sources WHERE game_id = g.id AND rated IS NOT NULL ORDER BY platform, external_id LIMIT 1)
                 FROM games g",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map([], |row| {
                Ok(BackfillV6Game {
                    id: row.get(0)?,
                    white: row.get(1)?,
                    black: row.get(2)?,
                    event: row.get(3)?,
                    eco: row.get(4)?,
                    time_control: row.get(5)?,
                    pgn: row.get(6)?,
                    src_platform: row.get(7)?,
                    src_external_id: row.get(8)?,
                    src_played_at_ms: row.get(9)?,
                    src_modality: row.get(10)?,
                    src_time_control: row.get(11)?,
                    src_rated: row.get(12)?,
                })
            })
            .map_err(db_error)?;
        for entry in iter {
            rows.push(entry.map_err(db_error)?);
        }
    }

    let mut update_game = transaction
        .prepare(
            "UPDATE games
             SET played_at_ms = ?1,
                 ended_at_ms = ?2,
                 raw_modality = ?3,
                 normalized_modality = ?4,
                 modality_method = ?5,
                 time_control_raw = ?6,
                 time_control_normalized = ?7,
                 initial_time_sec = ?8,
                 increment_sec = ?9,
                 time_control_origin = ?10,
                 termination = ?11,
                 opening_name = ?12,
                 rated = ?13,
                 source_url = ?14,
                 has_clocks = ?15,
                 clocks_json = ?16,
                 search_folded = ?17
             WHERE id = ?18",
        )
        .map_err(db_error)?;

    let mut update_source = transaction
        .prepare(
            "UPDATE game_sources
             SET source_url = CASE WHEN source_url = '' THEN ?1 ELSE source_url END,
                 started_at_ms = COALESCE(started_at_ms, ?2),
                 ended_at_ms = COALESCE(ended_at_ms, ?3),
                 normalized_modality = ?4,
                 modality_method = ?5,
                 time_control_normalized = ?6,
                 initial_time_sec = ?7,
                 increment_sec = ?8,
                 termination = ?9,
                 opening_name = ?10,
                 has_clocks = ?11,
                 clocks_json = ?12
             WHERE game_id = ?13",
        )
        .map_err(db_error)?;

    for row in rows {
        let raw_tc = if !row.time_control.is_empty() {
            row.time_control.as_str()
        } else {
            row.src_time_control.as_deref().unwrap_or("")
        };
        let classification = classify_modality(
            row.src_platform.as_deref(),
            row.src_modality.as_deref(),
            raw_tc,
        );
        let (pgn_start, pgn_end) = parse_pgn_timestamps_ms(&row.pgn);
        let played_at_ms = row.src_played_at_ms.or(pgn_start);
        let ended_at_ms = pgn_end;
        let termination = extract_pgn_termination(&row.pgn);
        let opening_name = extract_pgn_opening_name(&row.pgn);
        let mut source_url = extract_pgn_source_url(&row.pgn);
        if source_url.is_empty() {
            if let (Some(plat), Some(ext)) =
                (row.src_platform.as_deref(), row.src_external_id.as_deref())
            {
                source_url = match plat {
                    "lichess" => sanitize_url(&format!("https://lichess.org/{ext}")),
                    "chesscom" => sanitize_url(&format!("https://www.chess.com/game/{ext}")),
                    _ => String::new(),
                };
            }
        }
        let (has_clocks, clocks_json) = extract_pgn_clocks(&row.pgn);
        let folded = fold_search_text(&format!(
            "{} {} {} {} {}",
            row.white,
            row.black,
            row.event,
            row.eco,
            sanitize_short_text(&opening_name)
        ));

        update_game
            .execute(params![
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
                row.src_rated,
                source_url,
                i64::from(has_clocks),
                clocks_json,
                folded,
                row.id,
            ])
            .map_err(db_error)?;

        if row.src_platform.is_some() {
            update_source
                .execute(params![
                    source_url,
                    played_at_ms,
                    ended_at_ms,
                    classification.normalized_modality.as_str(),
                    classification.method,
                    classification.time_control.normalized,
                    classification.time_control.initial_sec,
                    classification.time_control.increment_sec,
                    termination,
                    opening_name,
                    i64::from(has_clocks),
                    clocks_json,
                    row.id,
                ])
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn read_settings(connection: &Connection) -> AppResult<Settings> {
    connection
        .query_row(
            "SELECT engine_path, theme, sync_on_startup, analysis_threads, analysis_hash_mb, background_analysis_threads,
                    show_advanced_technical, enable_gamification, reduce_animations, sound_effects,
                    informal_blunder_label, active_profile_id
             FROM application_settings WHERE id = 1",
            [],
            |row| {
                let stored_engine: Option<String> = row.get(0)?;
                let engine_path = stored_engine
                    .filter(|s| !s.trim().is_empty())
                    .or_else(crate::engine::detect_bundled_stockfish);
                let theme: String = row.get(1)?;
                Ok(Settings {
                    engine_path,
                    theme: if theme == "light" {
                        Theme::Light
                    } else {
                        Theme::Dark
                    },
                    sync_on_startup: row.get::<_, i64>(2)? != 0,
                    analysis_threads: row.get::<_, u8>(3).unwrap_or(2).clamp(1, 16),
                    analysis_hash_mb: row.get::<_, u16>(4).unwrap_or(64).clamp(16, 1024),
                    background_analysis_threads: row.get::<_, u8>(5).unwrap_or(1).clamp(1, 8),
                    show_advanced_technical: row.get::<_, i64>(6).unwrap_or(0) != 0,
                    enable_gamification: row.get::<_, i64>(7).unwrap_or(1) != 0,
                    reduce_animations: row.get::<_, i64>(8).unwrap_or(0) != 0,
                    sound_effects: row.get::<_, i64>(9).unwrap_or(1) != 0,
                    informal_blunder_label: row.get::<_, i64>(10).unwrap_or(0) != 0,
                    active_profile_id: row.get::<_, Option<i64>>(11).unwrap_or(None),
                })
            },
        )
        .map_err(db_error)
}

pub fn settings(path: &Path) -> AppResult<Settings> {
    read_settings(&connect(path)?)
}

pub fn load(path: &Path) -> AppResult<LocalData> {
    let connection = connect(path)?;
    let workspace = connection
        .query_row(
            "SELECT pgn, cursor, flipped FROM analysis_workspace WHERE id = 1",
            [],
            |row| {
                Ok(Workspace {
                    pgn: row.get(0)?,
                    cursor: row.get(1)?,
                    flipped: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(LocalData {
        settings: read_settings(&connection)?,
        workspace,
    })
}

pub fn save_settings(path: &Path, settings: &Settings) -> AppResult<()> {
    let theme = match settings.theme {
        Theme::Dark => "dark",
        Theme::Light => "light",
    };
    let analysis_threads = settings.analysis_threads.clamp(1, 16);
    let analysis_hash_mb = settings.analysis_hash_mb.clamp(16, 1024);
    let background_analysis_threads = settings.background_analysis_threads.clamp(1, 8);
    connect(path)?
        .execute(
            "UPDATE application_settings
             SET engine_path = ?1, theme = ?2, sync_on_startup = ?3,
                 analysis_threads = ?4, analysis_hash_mb = ?5, background_analysis_threads = ?6,
                 show_advanced_technical = ?7, enable_gamification = ?8, reduce_animations = ?9,
                 sound_effects = ?10, informal_blunder_label = ?11, active_profile_id = ?12
             WHERE id = 1",
            params![
                settings.engine_path,
                theme,
                i64::from(settings.sync_on_startup),
                analysis_threads,
                analysis_hash_mb,
                background_analysis_threads,
                i64::from(settings.show_advanced_technical),
                i64::from(settings.enable_gamification),
                i64::from(settings.reduce_animations),
                i64::from(settings.sound_effects),
                i64::from(settings.informal_blunder_label),
                settings.active_profile_id,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn save_workspace(path: &Path, workspace: &Workspace) -> AppResult<()> {
    if workspace.pgn.len() > MAX_PGN_BYTES || workspace.pgn.trim().is_empty() {
        return Err("A sessão precisa conter um PGN de até 256 KiB.".into());
    }
    if workspace
        .pgn
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        return Err("O PGN da sessão contém caracteres de controle inválidos.".into());
    }
    if workspace.cursor > 10_000 {
        return Err("O cursor da sessão excede o limite suportado.".into());
    }
    connect(path)?
        .execute(
            "INSERT INTO analysis_workspace (id, pgn, cursor, flipped) VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET pgn = excluded.pgn, cursor = excluded.cursor,
                 flipped = excluded.flipped, updated_at = CURRENT_TIMESTAMP",
            params![workspace.pgn, workspace.cursor, workspace.flipped],
        )
        .map_err(db_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_idempotently_and_rejects_newer_schema() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db).unwrap();
        migrate(&mut db).unwrap();
        assert_eq!(
            read_settings(&db).unwrap(),
            Settings {
                engine_path: None,
                theme: Theme::Dark,
                sync_on_startup: false,
                analysis_threads: 2,
                analysis_hash_mb: 64,
                background_analysis_threads: 1,
                show_advanced_technical: false,
                enable_gamification: true,
                reduce_animations: false,
                sound_effects: true,
                informal_blunder_label: false,
                active_profile_id: None,
            }
        );
        db.pragma_update(None, "user_version", (MIGRATIONS.len() + 1) as i64)
            .unwrap();
        assert!(migrate(&mut db).is_err());
    }

    #[test]
    fn persists_and_replaces_workspace_across_connections() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join("chessforge.sqlite3");
        assert!(load(&path).unwrap().workspace.is_none());
        let mut workspace = Workspace {
            pgn: "1. e4 *".into(),
            cursor: 1,
            flipped: true,
        };
        save_workspace(&path, &workspace).unwrap();
        assert_eq!(load(&path).unwrap().workspace.as_ref(), Some(&workspace));
        workspace.cursor = 0;
        save_workspace(&path, &workspace).unwrap();
        let settings = Settings {
            engine_path: None,
            theme: Theme::Light,
            sync_on_startup: true,
            analysis_threads: 4,
            analysis_hash_mb: 128,
            background_analysis_threads: 2,
            show_advanced_technical: true,
            enable_gamification: false,
            reduce_animations: true,
            sound_effects: false,
            informal_blunder_label: true,
            active_profile_id: Some(7),
        };
        save_settings(&path, &settings).unwrap();
        let stored = load(&path).unwrap();
        assert_eq!(stored.workspace, Some(workspace));
        assert_eq!(stored.settings, settings);
    }

    #[test]
    fn upgrades_v1_without_losing_the_workspace_or_preferences() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.execute_batch(
            "UPDATE application_settings SET theme = 'light';
             INSERT INTO analysis_workspace (id, pgn, cursor, flipped) VALUES (1, '1. e4 *', 1, 1);",
        ).unwrap();
        migrate(&mut db).unwrap();
        let upgraded = read_settings(&db).unwrap();
        assert_eq!(upgraded.theme, Theme::Light);
        assert!(!upgraded.show_advanced_technical);
        assert!(upgraded.enable_gamification);
        let pgn: String = db
            .query_row("SELECT pgn FROM analysis_workspace", [], |row| row.get(0))
            .unwrap();
        assert_eq!(pgn, "1. e4 *");
        let count: i64 = db
            .query_row("SELECT count(*) FROM games", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn upgrades_v2_without_changing_existing_catalog_ids_or_pgn() {
        let mut db = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..2] {
            db.execute_batch(migration).unwrap();
        }
        db.pragma_update(None, "user_version", 2).unwrap();
        db.execute_batch(
            "INSERT INTO games (id, fingerprint, white, black, event, site, played_on, round, result, search_text, initial_fen, ply_count, pgn)
             VALUES (42, zeroblob(32), 'Ana', 'Bia', '', '', '', '', '*', 'ana bia', '', 1, '1. e4 *');",
        ).unwrap();
        migrate(&mut db).unwrap();
        let pgn: String = db
            .query_row("SELECT pgn FROM games WHERE id = 42", [], |row| row.get(0))
            .unwrap();
        assert_eq!(pgn, "1. e4 *");
        let version: i64 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
    }

    #[test]
    fn upgrades_v3_and_backfills_folded_search_and_metadata() {
        let mut db = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..3] {
            db.execute_batch(migration).unwrap();
        }
        db.pragma_update(None, "user_version", 3).unwrap();
        db.execute_batch(
            "INSERT INTO games (id, fingerprint, white, black, event, site, played_on, round, result, search_text, initial_fen, ply_count, pgn)
             VALUES (7, zeroblob(32), 'Álvaro', 'José', 'Taça Clássica', '', '2026.11.20', '', '1-0', 'álvaro\njosé\ntaça clássica', '', 2, '1. e4 e5 1-0');
             INSERT INTO game_sources (platform, external_id, game_id, white_rating, black_rating, time_control, eco)
             VALUES ('lichess', 'Ab1234Cd', 7, 1850, 1820, '600+0', 'C20');
             INSERT INTO games (id, fingerprint, white, black, event, site, played_on, round, result, search_text, initial_fen, ply_count, pgn)
             VALUES (8, randomblob(32), 'Caruana', 'Nepo', 'Candidatos', '', '2024.04.12', '', '1/2-1/2', 'caruana\nnepo\ncandidatos', '', 2, '[ECO \"C88\"]\n[WhiteElo \"2803\"]\n[BlackElo \"2758\"]\n[TimeControl \"7200+30\"]\n\n1. e4 e5 1/2-1/2');",
        )
        .unwrap();
        migrate(&mut db).unwrap();
        let (eco, white_elo, folded): (String, Option<u32>, String) = db
            .query_row(
                "SELECT eco, white_elo, search_folded FROM games WHERE id = 7",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(eco, "C20");
        assert_eq!(white_elo, Some(1850));
        assert!(folded.contains("alvaro"));
        assert!(folded.contains("jose"));
        assert!(folded.contains("taca"));
        assert!(folded.contains("c20"));

        // PGN local sem game_sources também recebe backfill de ECO, ratings e time_control.
        let (local_eco, local_elo, local_tc, local_folded): (String, Option<u32>, String, String) =
            db.query_row(
                "SELECT eco, white_elo, time_control, search_folded FROM games WHERE id = 8",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(local_eco, "C88");
        assert_eq!(local_elo, Some(2803));
        assert_eq!(local_tc, "7200+30");
        assert!(local_folded.contains("c88"));
    }

    #[test]
    fn revalidates_when_database_file_is_replaced_at_same_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("replaced.sqlite3");
        load(&path).unwrap();
        // Substitui o arquivo no mesmo caminho por um banco v1 antigo.
        fs::remove_file(&path).unwrap();
        {
            let legacy = Connection::open(&path).unwrap();
            legacy.execute_batch(MIGRATIONS[0]).unwrap();
            legacy.pragma_update(None, "user_version", 1).unwrap();
        }
        let reloaded = connect(&path).unwrap();
        let version: i64 = reloaded
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
    }
}
