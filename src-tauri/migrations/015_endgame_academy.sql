-- Migração v15: ChessForge Endgame Academy (progresso em 40 módulos nos 4 níveis,
-- retenção FSRS-5 por posição final, sessões nos 10 modos de estudo e exercícios
-- gerados automaticamente de finais reais das partidas do jogador).

CREATE TABLE IF NOT EXISTS endgame_module_progress (
    module_slug TEXT PRIMARY KEY,
    demo_completed INTEGER NOT NULL DEFAULT 0 CHECK (demo_completed IN (0, 1)),
    interactive_completed INTEGER NOT NULL DEFAULT 0 CHECK (interactive_completed IN (0, 1)),
    exercises_attempted INTEGER NOT NULL DEFAULT 0,
    exercises_passed INTEGER NOT NULL DEFAULT 0,
    no_hint_passed INTEGER NOT NULL DEFAULT 0,
    defense_passed INTEGER NOT NULL DEFAULT 0,
    conversion_passed INTEGER NOT NULL DEFAULT 0,
    vs_engine_completed INTEGER NOT NULL DEFAULT 0,
    mastery_score REAL NOT NULL DEFAULT 0.0,
    mastery_status TEXT NOT NULL DEFAULT 'not_started'
        CHECK (mastery_status IN ('not_started', 'studying', 'practicing', 'needs_retention', 'mastered')),
    srs_state TEXT NOT NULL DEFAULT 'new'
        CHECK (srs_state IN ('new', 'learning', 'review', 'relearning')),
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 5.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    user_notes TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS endgame_exercise_retention (
    exercise_key TEXT PRIMARY KEY,
    module_slug TEXT NOT NULL,
    fen TEXT NOT NULL,
    goal TEXT NOT NULL CHECK (goal IN ('win', 'draw', 'mate', 'find_best')),
    expected_moves_json TEXT NOT NULL DEFAULT '[]',
    srs_state TEXT NOT NULL DEFAULT 'new'
        CHECK (srs_state IN ('new', 'learning', 'review', 'relearning')),
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 5.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    last_validation_source TEXT NOT NULL DEFAULT '',
    last_correct INTEGER NOT NULL DEFAULT 0 CHECK (last_correct IN (0, 1)),
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS endgame_retention_due_idx
    ON endgame_exercise_retention (srs_due_at_ms, module_slug);

CREATE TABLE IF NOT EXISTS endgame_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mode TEXT NOT NULL CHECK (mode IN (
        'demo_lesson', 'interactive_explanation', 'move_choice', 'vs_engine',
        'no_hints_exam', 'defense_inferior', 'convert_winning',
        'timed_training', 'spaced_repetition', 'own_games_endgames'
    )),
    module_slug TEXT,
    timed_limit_sec INTEGER NOT NULL DEFAULT 0,
    no_hints INTEGER NOT NULL DEFAULT 0 CHECK (no_hints IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed')),
    current_index INTEGER NOT NULL DEFAULT 0,
    total_items INTEGER NOT NULL DEFAULT 0,
    solved_count INTEGER NOT NULL DEFAULT 0,
    wrong_count INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    items_json TEXT NOT NULL DEFAULT '[]',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS endgame_personal_exercises (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    fen TEXT NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('white', 'black')),
    endgame_class TEXT NOT NULL,
    recommended_module_slug TEXT NOT NULL,
    goal TEXT NOT NULL CHECK (goal IN ('win', 'draw', 'find_best')),
    best_move_uci TEXT NOT NULL,
    best_move_san TEXT NOT NULL,
    played_move_san TEXT NOT NULL DEFAULT '',
    loss_kind TEXT NOT NULL CHECK (loss_kind IN ('wasted_win', 'unpreserved_draw', 'endgame_error')),
    win_pct_before REAL NOT NULL DEFAULT 50.0,
    win_pct_after REAL NOT NULL DEFAULT 50.0,
    evidence_note TEXT NOT NULL DEFAULT '',
    attempts INTEGER NOT NULL DEFAULT 0,
    solved INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    UNIQUE (game_id, ply)
);

CREATE INDEX IF NOT EXISTS endgame_personal_module_idx
    ON endgame_personal_exercises (recommended_module_slug, loss_kind);
