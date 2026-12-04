use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::{
    normalization::now_utc_ms,
    persistence::{connect, db_error, MAX_PGN_BYTES},
    AppResult,
};

use super::SyncReport;

pub(super) struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunRecord {
    pub id: i64,
    pub account_id: Option<i64>,
    pub platform: String,
    pub username: String,
    pub mode: String,
    pub status: String,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub inserted: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub rejected: usize,
    pub cached_archives: usize,
    pub resume_cursor: String,
    pub last_message: String,
    pub error_message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectedSyncGame {
    pub id: i64,
    pub run_id: Option<i64>,
    pub account_id: Option<i64>,
    pub platform: String,
    pub username: String,
    pub external_id: String,
    pub source_url: String,
    pub raw_pgn: String,
    pub reason: String,
    pub attempts: u32,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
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

pub fn start_sync_run(
    path: &Path,
    account_id: Option<i64>,
    platform: &str,
    username: &str,
    mode: &str,
    started_at_ms: i64,
) -> AppResult<i64> {
    let db = connect(path)?;
    db.execute(
        "INSERT INTO sync_runs (account_id, platform, username, mode, status, started_at_ms)
         VALUES (?1, ?2, ?3, ?4, 'running', ?5)",
        params![account_id, platform, username, mode, started_at_ms],
    )
    .map_err(db_error)?;
    Ok(db.last_insert_rowid())
}

pub fn update_sync_run_progress(
    path: &Path,
    run_id: i64,
    counts: SyncReport,
    resume_cursor: &str,
    last_message: &str,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "UPDATE sync_runs
             SET inserted = ?1, duplicates = ?2, skipped = ?3, rejected = ?4,
                 cached_archives = ?5, resume_cursor = ?6, last_message = ?7
             WHERE id = ?8",
            params![
                counts.inserted as i64,
                counts.duplicates as i64,
                counts.skipped as i64,
                counts.rejected as i64,
                counts.cached_archives as i64,
                resume_cursor,
                last_message,
                run_id,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn finish_sync_run(
    path: &Path,
    run_id: i64,
    status: &str,
    counts: SyncReport,
    resume_cursor: &str,
    last_message: &str,
    error_message: &str,
    finished_at_ms: i64,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "UPDATE sync_runs
             SET status = ?1, finished_at_ms = ?2,
                 inserted = ?3, duplicates = ?4, skipped = ?5, rejected = ?6,
                 cached_archives = ?7, resume_cursor = ?8,
                 last_message = ?9, error_message = ?10
             WHERE id = ?11",
            params![
                status,
                finished_at_ms,
                counts.inserted as i64,
                counts.duplicates as i64,
                counts.skipped as i64,
                counts.rejected as i64,
                counts.cached_archives as i64,
                resume_cursor,
                last_message,
                error_message,
                run_id,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn sync_run_by_id(path: &Path, id: i64) -> AppResult<Option<SyncRunRecord>> {
    connect(path)?
        .query_row(
            "SELECT id, account_id, platform, username, mode, status, started_at_ms, finished_at_ms,
                    inserted, duplicates, skipped, rejected, cached_archives,
                    resume_cursor, last_message, error_message
             FROM sync_runs WHERE id = ?1",
            [id],
            map_sync_run,
        )
        .optional()
        .map_err(db_error)
}

pub fn list_sync_runs(path: &Path, limit: usize) -> AppResult<Vec<SyncRunRecord>> {
    let clamped = limit.clamp(1, 100) as i64;
    let db = connect(path)?;
    let mut stmt = db
        .prepare(
            "SELECT id, account_id, platform, username, mode, status, started_at_ms, finished_at_ms,
                    inserted, duplicates, skipped, rejected, cached_archives,
                    resume_cursor, last_message, error_message
             FROM sync_runs
             ORDER BY started_at_ms DESC, id DESC
             LIMIT ?1",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([clamped], map_sync_run)
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

fn map_sync_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncRunRecord> {
    Ok(SyncRunRecord {
        id: row.get(0)?,
        account_id: row.get(1)?,
        platform: row.get(2)?,
        username: row.get(3)?,
        mode: row.get(4)?,
        status: row.get(5)?,
        started_at_ms: row.get(6)?,
        finished_at_ms: row.get(7)?,
        inserted: row.get::<_, i64>(8)?.max(0) as usize,
        duplicates: row.get::<_, i64>(9)?.max(0) as usize,
        skipped: row.get::<_, i64>(10)?.max(0) as usize,
        rejected: row.get::<_, i64>(11)?.max(0) as usize,
        cached_archives: row.get::<_, i64>(12)?.max(0) as usize,
        resume_cursor: row.get(13)?,
        last_message: row.get(14)?,
        error_message: row.get(15)?,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn record_rejected_game(
    path: &Path,
    run_id: Option<i64>,
    account_id: Option<i64>,
    platform: &str,
    username: &str,
    external_id: &str,
    source_url: &str,
    raw_pgn: &str,
    reason: &str,
) -> AppResult<()> {
    let now = now_utc_ms();
    let safe_pgn = if raw_pgn.len() <= MAX_PGN_BYTES {
        raw_pgn
    } else {
        ""
    };
    connect(path)?
        .execute(
            "INSERT INTO sync_rejected_games (
                run_id, account_id, platform, username, external_id,
                source_url, raw_pgn, reason, attempts, resolved, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 0, ?9, ?9)
             ON CONFLICT(platform, external_id) DO UPDATE SET
                 run_id = excluded.run_id,
                 account_id = COALESCE(excluded.account_id, sync_rejected_games.account_id),
                 source_url = CASE WHEN excluded.source_url != '' THEN excluded.source_url ELSE sync_rejected_games.source_url END,
                 raw_pgn = CASE WHEN excluded.raw_pgn != '' THEN excluded.raw_pgn ELSE sync_rejected_games.raw_pgn END,
                 reason = excluded.reason,
                 attempts = sync_rejected_games.attempts + 1,
                 resolved = 0,
                 updated_at_ms = excluded.updated_at_ms",
            params![
                run_id,
                account_id,
                platform,
                username,
                external_id,
                source_url,
                safe_pgn,
                reason,
                now,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn list_rejected_games(path: &Path, limit: usize) -> AppResult<Vec<RejectedSyncGame>> {
    let clamped = limit.clamp(1, 200) as i64;
    let db = connect(path)?;
    let mut stmt = db
        .prepare(
            "SELECT id, run_id, account_id, platform, username, external_id,
                    source_url, raw_pgn, reason, attempts, created_at_ms, updated_at_ms
             FROM sync_rejected_games
             WHERE resolved = 0
             ORDER BY updated_at_ms DESC, id DESC
             LIMIT ?1",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([clamped], map_rejected_game)
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(rows)
}

pub fn get_rejected_game(path: &Path, id: i64) -> AppResult<Option<RejectedSyncGame>> {
    connect(path)?
        .query_row(
            "SELECT id, run_id, account_id, platform, username, external_id,
                    source_url, raw_pgn, reason, attempts, created_at_ms, updated_at_ms
             FROM sync_rejected_games WHERE id = ?1",
            [id],
            map_rejected_game,
        )
        .optional()
        .map_err(db_error)
}

pub fn resolve_rejected_game(path: &Path, id: i64) -> AppResult<()> {
    let now = now_utc_ms();
    let updated = connect(path)?
        .execute(
            "UPDATE sync_rejected_games SET resolved = 1, updated_at_ms = ?1 WHERE id = ?2",
            params![now, id],
        )
        .map_err(db_error)?;
    if updated == 0 {
        return Err("Registro rejeitado não encontrado.".into());
    }
    Ok(())
}

pub fn bump_rejected_game_error(path: &Path, id: i64, reason: &str) -> AppResult<()> {
    let now = now_utc_ms();
    connect(path)?
        .execute(
            "UPDATE sync_rejected_games
             SET reason = ?1, attempts = attempts + 1, updated_at_ms = ?2
             WHERE id = ?3",
            params![reason, now, id],
        )
        .map_err(db_error)?;
    Ok(())
}

fn map_rejected_game(row: &rusqlite::Row<'_>) -> rusqlite::Result<RejectedSyncGame> {
    Ok(RejectedSyncGame {
        id: row.get(0)?,
        run_id: row.get(1)?,
        account_id: row.get(2)?,
        platform: row.get(3)?,
        username: row.get(4)?,
        external_id: row.get(5)?,
        source_url: row.get(6)?,
        raw_pgn: row.get(7)?,
        reason: row.get(8)?,
        attempts: row.get::<_, i64>(9)?.max(1) as u32,
        created_at_ms: row.get(10)?,
        updated_at_ms: row.get(11)?,
    })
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

        let run_id = start_sync_run(&db, None, "chesscom", "ana", "full", 1_000).unwrap();
        update_sync_run_progress(
            &db,
            run_id,
            SyncReport {
                inserted: 3,
                ..Default::default()
            },
            "month:2026/05",
            "Processando",
        )
        .unwrap();
        finish_sync_run(
            &db,
            run_id,
            "failed",
            SyncReport {
                inserted: 3,
                rejected: 1,
                ..Default::default()
            },
            "month:2026/05",
            "Interrompida",
            "Erro de rede",
            2_000,
        )
        .unwrap();
        let runs = list_sync_runs(&db, 10).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].resume_cursor, "month:2026/05");
        assert_eq!(runs[0].status, "failed");

        record_rejected_game(
            &db,
            Some(run_id),
            None,
            "chesscom",
            "ana",
            "live/999",
            "https://www.chess.com/game/live/999",
            "1. e5 *",
            "Lance ilegal",
        )
        .unwrap();
        let rejected = list_rejected_games(&db, 10).unwrap();
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].external_id, "live/999");
        resolve_rejected_game(&db, rejected[0].id).unwrap();
        assert!(list_rejected_games(&db, 10).unwrap().is_empty());
    }
}
