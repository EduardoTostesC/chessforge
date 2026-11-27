CREATE TABLE application_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    engine_path TEXT,
    theme TEXT NOT NULL DEFAULT 'dark' CHECK (theme IN ('dark', 'light'))
) STRICT;

INSERT INTO application_settings (id) VALUES (1);

CREATE TABLE analysis_workspace (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    pgn TEXT NOT NULL,
    cursor INTEGER NOT NULL CHECK (cursor >= 0),
    flipped INTEGER NOT NULL CHECK (flipped IN (0, 1)),
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
