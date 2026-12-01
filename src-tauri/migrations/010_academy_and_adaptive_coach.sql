-- Migração v10: ChessForge Academy (base Lichess CC0 streaming, gerador de exercícios próprios,
-- laboratórios, avaliação/FSRS-5) e ChessForge Adaptive Coach (perfil, planos e aderência).

CREATE TABLE IF NOT EXISTS academy_exercises (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    external_key TEXT NOT NULL UNIQUE,
    source_kind TEXT NOT NULL CHECK (source_kind IN ('lichess_cc0', 'own_game', 'original_curriculum')),
    source_attribution TEXT NOT NULL,
    source_license TEXT NOT NULL,
    source_url TEXT NOT NULL DEFAULT '',
    source_game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
    source_ply INTEGER,
    title TEXT NOT NULL,
    prompt_fen TEXT NOT NULL,
    setup_fen TEXT NOT NULL DEFAULT '',
    setup_move_uci TEXT NOT NULL DEFAULT '',
    setup_move_san TEXT NOT NULL DEFAULT '',
    pos_key TEXT NOT NULL,
    player_color TEXT NOT NULL CHECK (player_color IN ('white', 'black')),
    solution_uci_json TEXT NOT NULL,
    solution_san_json TEXT NOT NULL,
    equivalent_first_moves_json TEXT NOT NULL DEFAULT '[]',
    category TEXT NOT NULL CHECK (category IN (
        'tactics',
        'calculation',
        'endgame',
        'defense',
        'advantage_conversion',
        'opening',
        'own_game_review'
    )),
    phase TEXT NOT NULL CHECK (phase IN ('Opening', 'Middlegame', 'Endgame')),
    themes_json TEXT NOT NULL DEFAULT '[]',
    error_pattern TEXT NOT NULL DEFAULT '',
    endgame_type TEXT NOT NULL DEFAULT '',
    opening_eco TEXT NOT NULL DEFAULT '',
    opening_tags TEXT NOT NULL DEFAULT '',
    difficulty_rating INTEGER NOT NULL DEFAULT 1500,
    popularity INTEGER NOT NULL DEFAULT 0,
    pedagogical_score REAL NOT NULL DEFAULT 0.0,
    priority_score REAL NOT NULL DEFAULT 0.0,
    objective TEXT NOT NULL DEFAULT '',
    explanation TEXT NOT NULL DEFAULT '',
    hint_text TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    srs_state TEXT NOT NULL DEFAULT 'new' CHECK (srs_state IN ('new', 'learning', 'review', 'relearning')),
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 0.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    srs_algo_version TEXT NOT NULL DEFAULT 'fsrs-5-v1'
);

CREATE INDEX IF NOT EXISTS academy_exercises_category_idx
    ON academy_exercises (category, difficulty_rating);
CREATE INDEX IF NOT EXISTS academy_exercises_due_idx
    ON academy_exercises (srs_due_at_ms, priority_score DESC);
CREATE INDEX IF NOT EXISTS academy_exercises_source_idx
    ON academy_exercises (source_kind, source_game_id);
CREATE INDEX IF NOT EXISTS academy_exercises_pattern_idx
    ON academy_exercises (error_pattern, phase, endgame_type);

CREATE TABLE IF NOT EXISTS academy_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    exercise_id INTEGER NOT NULL REFERENCES academy_exercises(id) ON DELETE CASCADE,
    mode TEXT NOT NULL,
    solved INTEGER NOT NULL CHECK (solved IN (0, 1)),
    attempts_count INTEGER NOT NULL DEFAULT 1,
    hints_used INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    played_moves_json TEXT NOT NULL DEFAULT '[]',
    used_equivalent_alt INTEGER NOT NULL DEFAULT 0 CHECK (used_equivalent_alt IN (0, 1)),
    fsrs_rating INTEGER NOT NULL CHECK (fsrs_rating BETWEEN 1 AND 4),
    stability_before REAL NOT NULL DEFAULT 0.0,
    stability_after REAL NOT NULL DEFAULT 0.0,
    difficulty_before REAL NOT NULL DEFAULT 0.0,
    difficulty_after REAL NOT NULL DEFAULT 0.0,
    retrievability_before REAL NOT NULL DEFAULT 0.0,
    scheduled_days REAL NOT NULL DEFAULT 0.0,
    attempted_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS academy_attempts_exercise_idx
    ON academy_attempts (exercise_id, attempted_at_ms DESC);
CREATE INDEX IF NOT EXISTS academy_attempts_time_idx
    ON academy_attempts (attempted_at_ms DESC);

CREATE TABLE IF NOT EXISTS academy_import_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_mode TEXT NOT NULL CHECK (source_mode IN ('local_file', 'remote_subset')),
    source_ref TEXT NOT NULL,
    dataset_version TEXT NOT NULL DEFAULT '',
    scanned_rows INTEGER NOT NULL DEFAULT 0,
    imported_rows INTEGER NOT NULL DEFAULT 0,
    skipped_rows INTEGER NOT NULL DEFAULT 0,
    invalid_rows INTEGER NOT NULL DEFAULT 0,
    filter_json TEXT NOT NULL DEFAULT '{}',
    status TEXT NOT NULL CHECK (status IN ('completed', 'partial', 'failed')),
    error_message TEXT NOT NULL DEFAULT '',
    started_at_ms INTEGER NOT NULL,
    finished_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS coach_profiles (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    daily_minutes INTEGER NOT NULL DEFAULT 45 CHECK (daily_minutes BETWEEN 10 AND 360),
    training_days_json TEXT NOT NULL DEFAULT '["mon","tue","wed","thu","fri","sat"]',
    primary_modality TEXT NOT NULL DEFAULT 'Rapid' CHECK (primary_modality IN ('Classical', 'Rapid', 'Blitz')),
    chess_goal TEXT NOT NULL DEFAULT 'Consolidar precisão, reduzir erros recorrentes e dominar finais essenciais',
    next_tournament_name TEXT NOT NULL DEFAULT '',
    next_tournament_date TEXT NOT NULL DEFAULT '',
    study_preferences_json TEXT NOT NULL DEFAULT '{"tactics":1.0,"calculation":1.0,"opening":1.0,"middlegame":1.0,"endgame":1.0,"review":1.0}',
    weekly_exercise_goal INTEGER NOT NULL DEFAULT 35 CHECK (weekly_exercise_goal BETWEEN 5 AND 500),
    weekly_review_games_goal INTEGER NOT NULL DEFAULT 3 CHECK (weekly_review_games_goal BETWEEN 1 AND 50),
    weekly_srs_goal INTEGER NOT NULL DEFAULT 40 CHECK (weekly_srs_goal BETWEEN 5 AND 500),
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS coach_plans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    plan_version TEXT NOT NULL DEFAULT 'cf-coach-v1',
    generated_at_ms INTEGER NOT NULL,
    trigger_reason TEXT NOT NULL DEFAULT 'manual',
    daily_minutes INTEGER NOT NULL,
    training_days_count INTEGER NOT NULL,
    primary_modality TEXT NOT NULL,
    days_to_tournament INTEGER,
    allocation_json TEXT NOT NULL,
    daily_routine_json TEXT NOT NULL,
    weekly_routine_json TEXT NOT NULL,
    monthly_milestones_json TEXT NOT NULL,
    rationale_json TEXT NOT NULL,
    signals_snapshot_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS coach_plans_generated_idx
    ON coach_plans (generated_at_ms DESC);

CREATE TABLE IF NOT EXISTS coach_session_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    plan_id INTEGER REFERENCES coach_plans(id) ON DELETE SET NULL,
    date_ymd TEXT NOT NULL,
    block_pillar TEXT NOT NULL,
    title TEXT NOT NULL,
    planned_minutes INTEGER NOT NULL DEFAULT 0,
    completed_minutes INTEGER NOT NULL DEFAULT 0,
    completed INTEGER NOT NULL DEFAULT 1 CHECK (completed IN (0, 1)),
    notes TEXT NOT NULL DEFAULT '',
    logged_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS coach_session_logs_date_idx
    ON coach_session_logs (date_ymd DESC, logged_at_ms DESC);
