-- Migração v13: ChessForge Tactical Academy (índice incremental de 31 temas táticos,
-- pacotes offline opcionais para Android/Windows, perfil tático adaptativo com separação
-- entre reconhecimento de posições conhecidas e resolução inédita, 12 modos de treinamento
-- persistentes e sistema original de ciclos de repetição intensiva).

CREATE TABLE IF NOT EXISTS tactical_theme_index (
    exercise_id INTEGER NOT NULL REFERENCES academy_exercises(id) ON DELETE CASCADE,
    theme_slug TEXT NOT NULL,
    difficulty_rating INTEGER NOT NULL DEFAULT 1500,
    popularity INTEGER NOT NULL DEFAULT 0,
    source_kind TEXT NOT NULL DEFAULT 'original_curriculum',
    PRIMARY KEY (exercise_id, theme_slug)
);

CREATE INDEX IF NOT EXISTS tactical_theme_index_lookup_idx
    ON tactical_theme_index (theme_slug, difficulty_rating, popularity DESC);

CREATE TABLE IF NOT EXISTS tactical_offline_packs (
    pack_id TEXT PRIMARY KEY,
    version TEXT NOT NULL DEFAULT '1.0.0',
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    license TEXT NOT NULL,
    origin TEXT NOT NULL,
    target_level TEXT NOT NULL,
    themes_json TEXT NOT NULL DEFAULT '[]',
    exercise_count INTEGER NOT NULL DEFAULT 0,
    approx_bytes INTEGER NOT NULL DEFAULT 0,
    is_installed INTEGER NOT NULL DEFAULT 0 CHECK (is_installed IN (0, 1)),
    installed_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tactical_user_profile (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    tactical_rating REAL NOT NULL DEFAULT 1200.0,
    rating_rd REAL NOT NULL DEFAULT 220.0,
    current_no_hint_streak INTEGER NOT NULL DEFAULT 0,
    best_no_hint_streak INTEGER NOT NULL DEFAULT 0,
    best_speed_score INTEGER NOT NULL DEFAULT 0,
    known_attempts INTEGER NOT NULL DEFAULT 0,
    known_solved INTEGER NOT NULL DEFAULT 0,
    known_total_ms INTEGER NOT NULL DEFAULT 0,
    novel_attempts INTEGER NOT NULL DEFAULT 0,
    novel_solved INTEGER NOT NULL DEFAULT 0,
    novel_total_ms INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO tactical_user_profile (id, updated_at_ms) VALUES (1, 0);

CREATE TABLE IF NOT EXISTS tactical_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mode TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    theme_slug TEXT NOT NULL DEFAULT '',
    target_count INTEGER NOT NULL DEFAULT 10,
    time_limit_sec INTEGER NOT NULL DEFAULT 0,
    allow_hints INTEGER NOT NULL DEFAULT 1 CHECK (allow_hints IN (0, 1)),
    only_unseen INTEGER NOT NULL DEFAULT 0 CHECK (only_unseen IN (0, 1)),
    lives_limit INTEGER NOT NULL DEFAULT 0,
    lives_remaining INTEGER NOT NULL DEFAULT 0,
    exercise_ids_json TEXT NOT NULL DEFAULT '[]',
    current_index INTEGER NOT NULL DEFAULT 0,
    completed_count INTEGER NOT NULL DEFAULT 0,
    solved_count INTEGER NOT NULL DEFAULT 0,
    wrong_count INTEGER NOT NULL DEFAULT 0,
    hints_used INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed', 'cancelled')),
    started_at_ms INTEGER NOT NULL,
    finished_at_ms INTEGER
);

CREATE INDEX IF NOT EXISTS tactical_sessions_status_idx
    ON tactical_sessions (status, started_at_ms DESC);

CREATE TABLE IF NOT EXISTS tactical_repetition_sets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    source_kinds_json TEXT NOT NULL DEFAULT '["original_curriculum","lichess_cc0","own_game"]',
    themes_json TEXT NOT NULL DEFAULT '[]',
    min_rating INTEGER NOT NULL DEFAULT 600,
    max_rating INTEGER NOT NULL DEFAULT 2600,
    requested_size INTEGER NOT NULL DEFAULT 50,
    actual_size INTEGER NOT NULL DEFAULT 0,
    exercise_ids_json TEXT NOT NULL DEFAULT '[]',
    daily_budget_exercises INTEGER NOT NULL DEFAULT 25,
    availability_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tactical_repetition_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    set_id INTEGER NOT NULL REFERENCES tactical_repetition_sets(id) ON DELETE CASCADE,
    cycle_number INTEGER NOT NULL,
    target_days INTEGER NOT NULL DEFAULT 7,
    target_duration_sec INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed', 'abandoned')),
    current_index INTEGER NOT NULL DEFAULT 0,
    solved_count INTEGER NOT NULL DEFAULT 0,
    wrong_count INTEGER NOT NULL DEFAULT 0,
    attempts_total INTEGER NOT NULL DEFAULT 0,
    hints_used INTEGER NOT NULL DEFAULT 0,
    total_elapsed_ms INTEGER NOT NULL DEFAULT 0,
    accuracy_pct REAL NOT NULL DEFAULT 0.0,
    avg_sec_per_puzzle REAL NOT NULL DEFAULT 0.0,
    retention_delta_pct REAL,
    adaptation_note TEXT NOT NULL DEFAULT '',
    started_at_ms INTEGER NOT NULL,
    finished_at_ms INTEGER,
    UNIQUE (set_id, cycle_number)
);

CREATE INDEX IF NOT EXISTS tactical_repetition_cycles_set_idx
    ON tactical_repetition_cycles (set_id, cycle_number ASC);

CREATE TABLE IF NOT EXISTS tactical_repetition_cycle_items (
    cycle_id INTEGER NOT NULL REFERENCES tactical_repetition_cycles(id) ON DELETE CASCADE,
    position_index INTEGER NOT NULL,
    exercise_id INTEGER NOT NULL REFERENCES academy_exercises(id) ON DELETE CASCADE,
    solved INTEGER NOT NULL CHECK (solved IN (0, 1)),
    attempts_count INTEGER NOT NULL DEFAULT 1,
    hints_used INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    is_known_position INTEGER NOT NULL DEFAULT 0 CHECK (is_known_position IN (0, 1)),
    completed_at_ms INTEGER NOT NULL,
    PRIMARY KEY (cycle_id, position_index)
);
