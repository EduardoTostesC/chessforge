-- Migração v7: cache persistente de avaliações UCI, análise lance a lance de partidas,
-- fila persistente de processamento em lote e limites configuráveis de recursos da engine.

ALTER TABLE application_settings ADD COLUMN analysis_threads INTEGER NOT NULL DEFAULT 2 CHECK (analysis_threads BETWEEN 1 AND 16);
ALTER TABLE application_settings ADD COLUMN analysis_hash_mb INTEGER NOT NULL DEFAULT 64 CHECK (analysis_hash_mb BETWEEN 16 AND 1024);
ALTER TABLE application_settings ADD COLUMN background_analysis_threads INTEGER NOT NULL DEFAULT 1 CHECK (background_analysis_threads BETWEEN 1 AND 8);

CREATE TABLE position_eval_cache (
    cache_key TEXT PRIMARY KEY,
    position_fen TEXT NOT NULL,
    halfmove_clock INTEGER NOT NULL,
    history_fingerprint TEXT NOT NULL,
    engine_name TEXT NOT NULL,
    nnue_network TEXT NOT NULL DEFAULT '',
    options_json TEXT NOT NULL,
    budget_json TEXT NOT NULL,
    algo_version TEXT NOT NULL,
    best_move TEXT,
    depth INTEGER NOT NULL,
    nodes INTEGER,
    nps INTEGER,
    time_ms INTEGER,
    lines_json TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    last_hit_at_ms INTEGER NOT NULL,
    hit_count INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX position_eval_cache_lookup ON position_eval_cache (position_fen, engine_name, algo_version);
CREATE INDEX position_eval_cache_lru ON position_eval_cache (last_hit_at_ms DESC);

CREATE TABLE game_analyses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    engine_name TEXT NOT NULL,
    nnue_network TEXT NOT NULL DEFAULT '',
    algo_version TEXT NOT NULL,
    profile_name TEXT NOT NULL,
    options_json TEXT NOT NULL,
    budget_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'partial', 'cancelled', 'failed')),
    total_plies INTEGER NOT NULL,
    evaluated_plies INTEGER NOT NULL,
    coverage_pct REAL NOT NULL,
    low_confidence_plies INTEGER NOT NULL DEFAULT 0,
    white_accuracy REAL,
    black_accuracy REAL,
    white_acpl REAL,
    black_acpl REAL,
    white_acpl_samples INTEGER NOT NULL DEFAULT 0,
    black_acpl_samples INTEGER NOT NULL DEFAULT 0,
    white_counts_json TEXT NOT NULL,
    black_counts_json TEXT NOT NULL,
    critical_plies_json TEXT NOT NULL,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    total_nodes INTEGER NOT NULL DEFAULT 0,
    cache_hits INTEGER NOT NULL DEFAULT 0,
    error_message TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (game_id)
) STRICT;

CREATE INDEX game_analyses_updated ON game_analyses (updated_at_ms DESC);

CREATE TABLE game_move_analyses (
    analysis_id INTEGER NOT NULL REFERENCES game_analyses (id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('white', 'black')),
    move_uci TEXT NOT NULL,
    move_san TEXT NOT NULL,
    fen_before TEXT NOT NULL,
    fen_after TEXT NOT NULL,
    eval_before_json TEXT,
    eval_after_json TEXT,
    depth_before INTEGER,
    depth_after INTEGER,
    win_pct_before REAL,
    win_pct_after REAL,
    win_pct_loss REAL,
    wdl_expected_before REAL,
    wdl_expected_after REAL,
    cpl REAL,
    accuracy REAL,
    classification TEXT NOT NULL CHECK (classification IN ('best', 'good', 'inaccuracy', 'mistake', 'blunder', 'incomplete')),
    best_move_uci TEXT,
    alternatives_json TEXT NOT NULL,
    reason TEXT NOT NULL,
    is_critical INTEGER NOT NULL DEFAULT 0 CHECK (is_critical IN (0, 1)),
    low_confidence INTEGER NOT NULL DEFAULT 0 CHECK (low_confidence IN (0, 1)),
    budget_comparable INTEGER NOT NULL DEFAULT 1 CHECK (budget_comparable IN (0, 1)),
    clock_sec REAL,
    time_spent_sec REAL,
    PRIMARY KEY (analysis_id, ply)
) STRICT;

CREATE TABLE analysis_queue_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    profile_name TEXT NOT NULL,
    options_json TEXT NOT NULL,
    priority_score INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'paused', 'completed', 'cancelled', 'failed')),
    current_ply INTEGER NOT NULL DEFAULT 0,
    total_plies INTEGER NOT NULL DEFAULT 0,
    force_reprocess INTEGER NOT NULL DEFAULT 0 CHECK (force_reprocess IN (0, 1)),
    error_message TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX analysis_queue_order ON analysis_queue_jobs (status, priority_score DESC, id ASC);
CREATE INDEX analysis_queue_game ON analysis_queue_jobs (game_id, status);
