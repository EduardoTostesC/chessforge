-- Migração v8: ChessForge Player Intelligence — persistência de diagnósticos verificáveis
-- por lance (múltiplos rótulos, confiança e evidência) e metadados de fase/oportunidade por partida.

CREATE TABLE game_intelligence_index (
    analysis_id INTEGER PRIMARY KEY REFERENCES game_analyses (id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    intel_version TEXT NOT NULL,
    white_reached_winning INTEGER NOT NULL DEFAULT 0 CHECK (white_reached_winning IN (0, 1)),
    black_reached_winning INTEGER NOT NULL DEFAULT 0 CHECK (black_reached_winning IN (0, 1)),
    white_reached_inferior INTEGER NOT NULL DEFAULT 0 CHECK (white_reached_inferior IN (0, 1)),
    black_reached_inferior INTEGER NOT NULL DEFAULT 0 CHECK (black_reached_inferior IN (0, 1)),
    opportunities_json TEXT NOT NULL DEFAULT '{}',
    indexed_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX game_intelligence_game ON game_intelligence_index (game_id, intel_version);

CREATE TABLE move_diagnostic_tags (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    analysis_id INTEGER NOT NULL REFERENCES game_analyses (id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('white', 'black')),
    phase TEXT NOT NULL CHECK (phase IN ('opening', 'middlegame', 'endgame')),
    pattern TEXT NOT NULL,
    confidence REAL NOT NULL CHECK (confidence >= 0.0 AND confidence <= 1.0),
    win_pct_loss REAL NOT NULL DEFAULT 0.0,
    cpl REAL,
    evidence TEXT NOT NULL,
    under_time_pressure INTEGER NOT NULL DEFAULT 0 CHECK (under_time_pressure IN (0, 1)),
    intel_version TEXT NOT NULL,
    UNIQUE (analysis_id, ply, pattern)
) STRICT;

CREATE INDEX move_diagnostic_game_side ON move_diagnostic_tags (game_id, side, phase);
CREATE INDEX move_diagnostic_pattern ON move_diagnostic_tags (pattern, game_id);
