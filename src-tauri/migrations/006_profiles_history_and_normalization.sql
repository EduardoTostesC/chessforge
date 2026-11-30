-- Migração v6: perfis locais, múltiplas contas vinculadas, normalização de modalidade/tempo,
-- metadados ricos de partidas, histórico de sincronizações, registros rejeitados e tombstones restauráveis.

ALTER TABLE application_settings ADD COLUMN sync_on_startup INTEGER NOT NULL DEFAULT 0 CHECK (sync_on_startup IN (0, 1));

CREATE TABLE player_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    display_name TEXT NOT NULL,
    is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE TABLE player_accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER NOT NULL REFERENCES player_profiles (id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN ('chesscom', 'lichess')),
    username TEXT NOT NULL,
    display_username TEXT NOT NULL DEFAULT '',
    auto_sync INTEGER NOT NULL DEFAULT 1 CHECK (auto_sync IN (0, 1)),
    last_synced_at_ms INTEGER,
    last_reconciled_at_ms INTEGER,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (platform, username)
) STRICT;

CREATE INDEX player_accounts_profile ON player_accounts (profile_id);

ALTER TABLE games ADD COLUMN ownership TEXT NOT NULL DEFAULT 'reference' CHECK (ownership IN ('personal', 'reference', 'opponent'));
ALTER TABLE games ADD COLUMN profile_id INTEGER REFERENCES player_profiles (id) ON DELETE SET NULL;
ALTER TABLE games ADD COLUMN player_color TEXT CHECK (player_color IN ('white', 'black'));
ALTER TABLE games ADD COLUMN played_at_ms INTEGER;
ALTER TABLE games ADD COLUMN ended_at_ms INTEGER;
ALTER TABLE games ADD COLUMN raw_modality TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN normalized_modality TEXT NOT NULL DEFAULT 'Unknown' CHECK (normalized_modality IN ('Classical', 'Rapid', 'Blitz', 'Bullet', 'UltraBullet', 'Correspondence', 'Unknown'));
ALTER TABLE games ADD COLUMN modality_method TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN time_control_raw TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN time_control_normalized TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN initial_time_sec INTEGER;
ALTER TABLE games ADD COLUMN increment_sec INTEGER;
ALTER TABLE games ADD COLUMN time_control_origin TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN termination TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN opening_name TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN rated INTEGER CHECK (rated IN (0, 1));
ALTER TABLE games ADD COLUMN source_url TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN has_clocks INTEGER NOT NULL DEFAULT 0 CHECK (has_clocks IN (0, 1));
ALTER TABLE games ADD COLUMN clocks_json TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN analysis_status TEXT NOT NULL DEFAULT 'pending' CHECK (analysis_status IN ('pending', 'analyzed'));

CREATE INDEX games_played_at_id ON games (played_at_ms DESC, id DESC);
CREATE INDEX games_ownership_modality ON games (ownership, normalized_modality, id DESC);
CREATE INDEX games_profile_color ON games (profile_id, player_color, id DESC);
CREATE INDEX games_eco ON games (eco);

ALTER TABLE game_sources ADD COLUMN account_id INTEGER REFERENCES player_accounts (id) ON DELETE SET NULL;
ALTER TABLE game_sources ADD COLUMN source_url TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sources ADD COLUMN started_at_ms INTEGER;
ALTER TABLE game_sources ADD COLUMN ended_at_ms INTEGER;
ALTER TABLE game_sources ADD COLUMN player_color TEXT CHECK (player_color IN ('white', 'black'));
ALTER TABLE game_sources ADD COLUMN normalized_modality TEXT NOT NULL DEFAULT 'Unknown' CHECK (normalized_modality IN ('Classical', 'Rapid', 'Blitz', 'Bullet', 'UltraBullet', 'Correspondence', 'Unknown'));
ALTER TABLE game_sources ADD COLUMN modality_method TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sources ADD COLUMN time_control_normalized TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sources ADD COLUMN initial_time_sec INTEGER;
ALTER TABLE game_sources ADD COLUMN increment_sec INTEGER;
ALTER TABLE game_sources ADD COLUMN termination TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sources ADD COLUMN opening_name TEXT NOT NULL DEFAULT '';
ALTER TABLE game_sources ADD COLUMN has_clocks INTEGER NOT NULL DEFAULT 0 CHECK (has_clocks IN (0, 1));
ALTER TABLE game_sources ADD COLUMN clocks_json TEXT NOT NULL DEFAULT '';

CREATE INDEX game_sources_account ON game_sources (account_id);

ALTER TABLE deleted_game_sources ADD COLUMN white TEXT NOT NULL DEFAULT '';
ALTER TABLE deleted_game_sources ADD COLUMN black TEXT NOT NULL DEFAULT '';
ALTER TABLE deleted_game_sources ADD COLUMN played_on TEXT NOT NULL DEFAULT '';
ALTER TABLE deleted_game_sources ADD COLUMN source_url TEXT NOT NULL DEFAULT '';
ALTER TABLE deleted_game_sources ADD COLUMN pgn TEXT NOT NULL DEFAULT '';

CREATE TABLE sync_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER REFERENCES player_accounts (id) ON DELETE SET NULL,
    platform TEXT NOT NULL CHECK (platform IN ('chesscom', 'lichess')),
    username TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('incremental', 'full', 'reconcile', 'startup')),
    status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'cancelled', 'failed')),
    started_at_ms INTEGER NOT NULL,
    finished_at_ms INTEGER,
    inserted INTEGER NOT NULL DEFAULT 0,
    duplicates INTEGER NOT NULL DEFAULT 0,
    skipped INTEGER NOT NULL DEFAULT 0,
    rejected INTEGER NOT NULL DEFAULT 0,
    cached_archives INTEGER NOT NULL DEFAULT 0,
    resume_cursor TEXT NOT NULL DEFAULT '',
    last_message TEXT NOT NULL DEFAULT '',
    error_message TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX sync_runs_account_started ON sync_runs (account_id, started_at_ms DESC);
CREATE INDEX sync_runs_started ON sync_runs (started_at_ms DESC);

CREATE TABLE sync_rejected_games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER REFERENCES sync_runs (id) ON DELETE SET NULL,
    account_id INTEGER REFERENCES player_accounts (id) ON DELETE SET NULL,
    platform TEXT NOT NULL CHECK (platform IN ('chesscom', 'lichess')),
    username TEXT NOT NULL,
    external_id TEXT NOT NULL,
    source_url TEXT NOT NULL DEFAULT '',
    raw_pgn TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 1,
    resolved INTEGER NOT NULL DEFAULT 0 CHECK (resolved IN (0, 1)),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (platform, external_id)
) STRICT;

CREATE INDEX sync_rejected_unresolved ON sync_rejected_games (resolved, updated_at_ms DESC);
