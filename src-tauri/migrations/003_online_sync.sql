CREATE TABLE game_sources (
    platform TEXT NOT NULL CHECK (platform IN ('chesscom', 'lichess')),
    external_id TEXT NOT NULL,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    played_at_ms INTEGER,
    white_rating INTEGER CHECK (white_rating >= 0),
    black_rating INTEGER CHECK (black_rating >= 0),
    modality TEXT,
    time_control TEXT,
    rated INTEGER CHECK (rated IN (0, 1)),
    eco TEXT,
    PRIMARY KEY (platform, external_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX game_sources_game ON game_sources (game_id);

CREATE TABLE chesscom_archives (
    username TEXT NOT NULL,
    month TEXT NOT NULL,
    etag TEXT,
    last_modified TEXT,
    PRIMARY KEY (username, month)
) STRICT, WITHOUT ROWID;

CREATE TABLE lichess_checkpoints (
    username TEXT PRIMARY KEY,
    until_ms INTEGER NOT NULL CHECK (until_ms > 0)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_cooldowns (
    platform TEXT PRIMARY KEY CHECK (platform IN ('chesscom', 'lichess')),
    until_ms INTEGER NOT NULL CHECK (until_ms > 0)
) STRICT, WITHOUT ROWID;
