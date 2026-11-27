CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    fingerprint BLOB NOT NULL UNIQUE CHECK (length(fingerprint) = 32),
    white TEXT NOT NULL,
    black TEXT NOT NULL,
    event TEXT NOT NULL,
    site TEXT NOT NULL,
    played_on TEXT NOT NULL,
    round TEXT NOT NULL,
    result TEXT NOT NULL CHECK (result IN ('1-0', '0-1', '1/2-1/2', '*')),
    search_text TEXT NOT NULL,
    initial_fen TEXT NOT NULL,
    ply_count INTEGER NOT NULL CHECK (ply_count > 0),
    pgn TEXT NOT NULL,
    imported_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE INDEX games_result_id ON games (result, id DESC);
