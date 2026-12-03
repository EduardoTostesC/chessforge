-- Migração v16: ChessForge Strategy Academy (28 conceitos de meio-jogo, laboratório de cálculo
-- com variantes propostas pelo usuário, partidas modelo com modo Adivinhe o Lance em 5 categorias
-- e retenção FSRS-5 integrada às aberturas e finais reais do jogador).

CREATE TABLE IF NOT EXISTS strategy_concept_progress (
    concept_slug TEXT PRIMARY KEY,
    lesson_completed INTEGER NOT NULL DEFAULT 0 CHECK (lesson_completed IN (0, 1)),
    model_game_completed INTEGER NOT NULL DEFAULT 0 CHECK (model_game_completed IN (0, 1)),
    guess_attempts INTEGER NOT NULL DEFAULT 0,
    guess_good_decisions INTEGER NOT NULL DEFAULT 0,
    calc_attempts INTEGER NOT NULL DEFAULT 0,
    calc_defensible INTEGER NOT NULL DEFAULT 0,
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

CREATE TABLE IF NOT EXISTS strategy_calculation_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    exercise_id TEXT NOT NULL,
    concept_slug TEXT NOT NULL,
    category TEXT NOT NULL,
    proposed_line_uci TEXT NOT NULL,
    proposed_line_san TEXT NOT NULL,
    resulting_fen TEXT NOT NULL,
    user_eval TEXT NOT NULL,
    user_reasoning TEXT NOT NULL DEFAULT '',
    verdict TEXT NOT NULL CHECK (verdict IN (
        'primary_plan', 'defensible_alternative', 'practical_acceptable', 'objective_error'
    )),
    validation_source TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS strategy_calc_concept_idx
    ON strategy_calculation_logs (concept_slug, created_at_ms DESC);

CREATE TABLE IF NOT EXISTS strategy_guess_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    concept_slug TEXT NOT NULL,
    moment_id TEXT NOT NULL,
    played_move_uci TEXT NOT NULL,
    played_move_san TEXT NOT NULL,
    decision_category TEXT NOT NULL CHECK (decision_category IN (
        'master_played', 'engine_preferred', 'equivalent_alternative',
        'practical_acceptable', 'objective_error'
    )),
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS strategy_guess_concept_idx
    ON strategy_guess_logs (concept_slug, created_at_ms DESC);
