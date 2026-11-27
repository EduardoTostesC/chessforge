use std::path::Path;

use rusqlite::{params, OptionalExtension};

use crate::{
    persistence::{connect, db_error},
    AppResult,
};

pub(super) struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

pub(super) fn archive(path: &Path, user: &str, month: &str) -> AppResult<Option<Validators>> {
    connect(path)?
        .query_row(
            "SELECT etag, last_modified FROM chesscom_archives WHERE username = ?1 AND month = ?2",
            params![user, month],
            |row| {
                Ok(Validators {
                    etag: row.get(0)?,
                    last_modified: row.get(1)?,
                })
            },
        )
        .optional()
        .map_err(db_error)
}

pub(super) fn finish_archive(
    path: &Path,
    user: &str,
    month: &str,
    validators: Validators,
) -> AppResult<()> {
    connect(path)?.execute(
        "INSERT INTO chesscom_archives (username, month, etag, last_modified) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(username, month) DO UPDATE SET etag = excluded.etag, last_modified = excluded.last_modified",
        params![user, month, validators.etag, validators.last_modified],
    ).map_err(db_error)?;
    Ok(())
}

pub(super) fn checkpoint(path: &Path, user: &str) -> AppResult<Option<i64>> {
    connect(path)?
        .query_row(
            "SELECT until_ms FROM lichess_checkpoints WHERE username = ?1",
            [user],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)
}

pub(super) fn finish_lichess(path: &Path, user: &str, until: i64) -> AppResult<()> {
    connect(path)?
        .execute(
            "INSERT INTO lichess_checkpoints (username, until_ms) VALUES (?1, ?2)
         ON CONFLICT(username) DO UPDATE SET until_ms = max(until_ms, excluded.until_ms)",
            params![user, until],
        )
        .map_err(db_error)?;
    Ok(())
}

pub(super) fn cooldown(path: &Path, platform: &str) -> AppResult<Option<i64>> {
    connect(path)?
        .query_row(
            "SELECT until_ms FROM sync_cooldowns WHERE platform = ?1",
            [platform],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)
}

pub(super) fn block_until(path: &Path, platform: &str, until: i64) -> AppResult<()> {
    connect(path)?
        .execute(
            "INSERT INTO sync_cooldowns (platform, until_ms) VALUES (?1, ?2)
         ON CONFLICT(platform) DO UPDATE SET until_ms = max(until_ms, excluded.until_ms)",
            params![platform, until],
        )
        .map_err(db_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_archive_validators_and_separates_provider_cursors_and_cooldowns() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("sync.sqlite");
        assert!(archive(&db, "ana", "2026/11").unwrap().is_none());
        finish_archive(
            &db,
            "ana",
            "2026/11",
            Validators {
                etag: Some("tag".into()),
                last_modified: None,
            },
        )
        .unwrap();
        assert_eq!(
            archive(&db, "ana", "2026/11")
                .unwrap()
                .unwrap()
                .etag
                .as_deref(),
            Some("tag")
        );
        assert!(archive(&db, "bia", "2026/11").unwrap().is_none());
        finish_lichess(&db, "ana", 100).unwrap();
        finish_lichess(&db, "ana", 50).unwrap();
        assert_eq!(checkpoint(&db, "ana").unwrap(), Some(100));
        assert!(checkpoint(&db, "bia").unwrap().is_none());
        block_until(&db, "lichess", 200).unwrap();
        block_until(&db, "lichess", 120).unwrap();
        assert_eq!(cooldown(&db, "lichess").unwrap(), Some(200));
        assert!(cooldown(&db, "chesscom").unwrap().is_none());
    }
}
