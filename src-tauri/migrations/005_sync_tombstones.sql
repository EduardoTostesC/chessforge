CREATE TABLE deleted_game_sources (
    platform TEXT NOT NULL CHECK (platform IN ('chesscom', 'lichess')),
    external_id TEXT NOT NULL,
    deleted_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (platform, external_id)
) STRICT, WITHOUT ROWID;
