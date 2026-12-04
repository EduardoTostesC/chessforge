-- Migração v14: ChessForge Opening Academy (repertórios por modalidade blitz/rápidas/pensadas,
-- progresso e provas de domínio por família de abertura, retenção FSRS-5 por linha,
-- pipeline editorial draft -> auto_validated -> under_review -> published e exercícios/alertas de lacunas).

ALTER TABLE repertoires ADD COLUMN modality_scope TEXT NOT NULL DEFAULT 'all'
    CHECK (modality_scope IN ('all', 'blitz', 'rapid', 'classical'));

CREATE TABLE IF NOT EXISTS opening_course_progress (
    opening_slug TEXT PRIMARY KEY,
    studied_levels_json TEXT NOT NULL DEFAULT '[]',
    completed_lessons INTEGER NOT NULL DEFAULT 0,
    exercises_attempted INTEGER NOT NULL DEFAULT 0,
    exercises_passed INTEGER NOT NULL DEFAULT 0,
    exercises_no_hint_passed INTEGER NOT NULL DEFAULT 0,
    mastery_exam_passed INTEGER NOT NULL DEFAULT 0 CHECK (mastery_exam_passed IN (0, 1)),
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

CREATE TABLE IF NOT EXISTS opening_line_retention (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    opening_slug TEXT NOT NULL,
    repertoire_id INTEGER REFERENCES repertoires(id) ON DELETE CASCADE,
    pos_key TEXT NOT NULL,
    fen TEXT NOT NULL,
    expected_move_uci TEXT NOT NULL,
    expected_move_san TEXT NOT NULL,
    line_label TEXT NOT NULL DEFAULT '',
    practice_policy TEXT NOT NULL DEFAULT 'pedagogical_objective',
    srs_state TEXT NOT NULL DEFAULT 'new'
        CHECK (srs_state IN ('new', 'learning', 'review', 'relearning')),
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 5.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    last_correct INTEGER NOT NULL DEFAULT 0 CHECK (last_correct IN (0, 1)),
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (opening_slug, pos_key, expected_move_uci)
);

CREATE INDEX IF NOT EXISTS opening_line_retention_due_idx
    ON opening_line_retention (srs_due_at_ms, opening_slug);

CREATE TABLE IF NOT EXISTS opening_editorial_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    opening_slug TEXT NOT NULL,
    item_kind TEXT NOT NULL CHECK (item_kind IN ('lesson', 'model_game', 'exercise', 'variant_note')),
    title TEXT NOT NULL,
    level TEXT NOT NULL DEFAULT 'basic' CHECK (level IN ('basic', 'intermediate', 'advanced', 'competitive')),
    pgn TEXT NOT NULL DEFAULT '',
    fen TEXT NOT NULL DEFAULT '',
    content_md TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'auto_validated', 'under_review', 'published', 'rejected')),
    validation_notes TEXT NOT NULL DEFAULT '',
    stockfish_checked INTEGER NOT NULL DEFAULT 0 CHECK (stockfish_checked IN (0, 1)),
    stockfish_eval_note TEXT NOT NULL DEFAULT '',
    reviewer_note TEXT NOT NULL DEFAULT '',
    theory_reviewed_on TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS opening_editorial_opening_idx
    ON opening_editorial_items (opening_slug, status, item_kind);
