use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use crate::AppResult;

static INITIALIZED_DBS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

fn initialized_dbs() -> &'static Mutex<HashSet<PathBuf>> {
    INITIALIZED_DBS.get_or_init(|| Mutex::new(HashSet::new()))
}

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_initial.sql"),
    include_str!("../migrations/002_games.sql"),
    include_str!("../migrations/003_online_sync.sql"),
];
pub const MAX_PGN_BYTES: usize = 256 * 1024;

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub engine_path: Option<String>,
    pub theme: Theme,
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
    settings: Settings,
    workspace: Option<Workspace>,
}

pub(crate) fn db_error(error: rusqlite::Error) -> String {
    format!("Falha no banco de dados local: {error}")
}

pub(crate) fn connect(path: &Path) -> AppResult<Connection> {
    let key = path.to_path_buf();
    let already_ready = path.is_file()
        && initialized_dbs()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .contains(&key);

    if !already_ready {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .map_err(|error| format!("Falha ao preparar a pasta de dados: {error}"))?;
        }
    }

    let mut connection = Connection::open(path).map_err(db_error)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(db_error)?;

    if already_ready {
        connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
            .map_err(db_error)?;
        return Ok(connection);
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
    for migration in &MIGRATIONS[previous as usize..] {
        transaction.execute_batch(migration).map_err(db_error)?;
    }
    transaction
        .pragma_update(None, "user_version", schema_version)
        .map_err(db_error)?;
    transaction.commit().map_err(db_error)
}

fn read_settings(connection: &Connection) -> AppResult<Settings> {
    connection
        .query_row(
            "SELECT engine_path, theme FROM application_settings WHERE id = 1",
            [],
            |row| {
                let theme: String = row.get(1)?;
                Ok(Settings {
                    engine_path: row.get(0)?,
                    theme: if theme == "light" {
                        Theme::Light
                    } else {
                        Theme::Dark
                    },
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
    connect(path)?
        .execute(
            "UPDATE application_settings SET engine_path = ?1, theme = ?2 WHERE id = 1",
            params![settings.engine_path, theme],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn save_workspace(path: &Path, workspace: &Workspace) -> AppResult<()> {
    if workspace.pgn.len() > MAX_PGN_BYTES || workspace.pgn.trim().is_empty() {
        return Err("A sessão precisa conter um PGN de até 256 KiB.".into());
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
                theme: Theme::Dark
            }
        );
        db.pragma_update(None, "user_version", 4).unwrap();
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
        assert_eq!(read_settings(&db).unwrap().theme, Theme::Light);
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
        assert_eq!(version, 3);
    }
}
