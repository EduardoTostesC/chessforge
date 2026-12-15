-- Migração v19 (não destrutiva):
-- Preferências de experiência humana (Modo Simples por padrão + gamificação pedagógica + acessibilidade),
-- Onboarding personalizado por perfil com rascunho persistido, histórico multi-plataforma de ratings,
-- metas de curto/médio/longo prazo, disponibilidade por dia da semana com descanso,
-- tarefas diárias vinculadas ("Treino de hoje"), log de ajustes adaptativos e marcos pedagógicos.

ALTER TABLE application_settings
    ADD COLUMN show_advanced_technical INTEGER NOT NULL DEFAULT 0 CHECK (show_advanced_technical IN (0, 1));
ALTER TABLE application_settings
    ADD COLUMN enable_gamification INTEGER NOT NULL DEFAULT 1 CHECK (enable_gamification IN (0, 1));
ALTER TABLE application_settings
    ADD COLUMN reduce_animations INTEGER NOT NULL DEFAULT 0 CHECK (reduce_animations IN (0, 1));
ALTER TABLE application_settings
    ADD COLUMN sound_effects INTEGER NOT NULL DEFAULT 1 CHECK (sound_effects IN (0, 1));
ALTER TABLE application_settings
    ADD COLUMN informal_blunder_label INTEGER NOT NULL DEFAULT 0 CHECK (informal_blunder_label IN (0, 1));
ALTER TABLE application_settings
    ADD COLUMN active_profile_id INTEGER;

CREATE TABLE IF NOT EXISTS onboarding_profiles (
    profile_key INTEGER PRIMARY KEY,
    status TEXT NOT NULL DEFAULT 'not_started'
        CHECK (status IN ('not_started', 'in_progress', 'skipped', 'completed')),
    current_step INTEGER NOT NULL DEFAULT 1 CHECK (current_step BETWEEN 1 AND 11),
    primary_goal TEXT NOT NULL DEFAULT 'improve_all',
    secondary_goals_json TEXT NOT NULL DEFAULT '[]',
    custom_goal_text TEXT NOT NULL DEFAULT '',
    experience_level TEXT NOT NULL DEFAULT 'unknown'
        CHECK (experience_level IN (
            'never_played', 'rules_only', 'beginner', 'intermediate', 'advanced', 'competitive', 'unknown'
        )),
    priority_modalities_json TEXT NOT NULL DEFAULT '["Rapid"]',
    study_preferences_json TEXT NOT NULL DEFAULT '["mixed"]',
    preferred_time_of_day TEXT NOT NULL DEFAULT 'flexible'
        CHECK (preferred_time_of_day IN ('morning', 'afternoon', 'evening', 'flexible')),
    max_session_minutes INTEGER NOT NULL DEFAULT 45 CHECK (max_session_minutes BETWEEN 10 AND 240),
    prefer_short_sessions INTEGER NOT NULL DEFAULT 0 CHECK (prefer_short_sessions IN (0, 1)),
    variable_availability INTEGER NOT NULL DEFAULT 0 CHECK (variable_availability IN (0, 1)),
    draft_json TEXT NOT NULL DEFAULT '{}',
    diagnostic_assessment_id INTEGER,
    started_at_ms INTEGER,
    completed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS player_rating_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_key INTEGER NOT NULL DEFAULT 0,
    platform TEXT NOT NULL CHECK (platform IN (
        'chesscom', 'lichess', 'fide', 'cbx', 'club', 'other', 'chessforge_tactics'
    )),
    modality TEXT NOT NULL CHECK (modality IN (
        'Bullet', 'Blitz', 'Rapid', 'Classical', 'Correspondence', 'Daily', 'Tactics', 'Other'
    )),
    rating_value INTEGER NOT NULL CHECK (rating_value BETWEEN 100 AND 3500),
    source TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual', 'public_import', 'diagnostic', 'system')),
    is_provisional INTEGER NOT NULL DEFAULT 0 CHECK (is_provisional IN (0, 1)),
    reference_date TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    recorded_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS player_rating_history_profile_idx
    ON player_rating_history (profile_key, platform, modality, recorded_at_ms DESC);

CREATE TABLE IF NOT EXISTS training_goals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_key INTEGER NOT NULL DEFAULT 0,
    goal_kind TEXT NOT NULL CHECK (goal_kind IN (
        'rating', 'exercises', 'repertoire', 'book', 'endgames',
        'reduce_blunders', 'tournament', 'game_analysis', 'custom'
    )),
    horizon TEXT NOT NULL DEFAULT 'short' CHECK (horizon IN ('short', 'medium', 'long', 'custom')),
    horizon_months INTEGER NOT NULL DEFAULT 3 CHECK (horizon_months BETWEEN 1 AND 60),
    title TEXT NOT NULL,
    platform TEXT NOT NULL DEFAULT '',
    modality TEXT NOT NULL DEFAULT '',
    baseline_rating INTEGER,
    target_rating INTEGER,
    target_numeric_value INTEGER,
    current_numeric_value INTEGER NOT NULL DEFAULT 0,
    target_date TEXT NOT NULL DEFAULT '',
    priority INTEGER NOT NULL DEFAULT 1 CHECK (priority BETWEEN 1 AND 3),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'achieved', 'paused', 'archived')),
    realism_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS training_goals_profile_status_idx
    ON training_goals (profile_key, status, priority ASC);

CREATE TABLE IF NOT EXISTS training_availability (
    profile_key INTEGER NOT NULL DEFAULT 0,
    day_of_week INTEGER NOT NULL CHECK (day_of_week BETWEEN 0 AND 6),
    day_code TEXT NOT NULL CHECK (day_code IN ('mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun')),
    minutes INTEGER NOT NULL DEFAULT 0 CHECK (minutes BETWEEN 0 AND 480),
    is_rest_day INTEGER NOT NULL DEFAULT 0 CHECK (is_rest_day IN (0, 1)),
    preferred_slot TEXT NOT NULL DEFAULT 'flexible',
    PRIMARY KEY (profile_key, day_of_week)
);

CREATE TABLE IF NOT EXISTS daily_training_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_key INTEGER NOT NULL DEFAULT 0,
    date_ymd TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    pillar TEXT NOT NULL CHECK (pillar IN (
        'tactics', 'calculation', 'openings', 'middlegame', 'endgames',
        'books', 'reviews', 'game_analysis', 'sparring', 'tournament'
    )),
    title TEXT NOT NULL,
    subtitle TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    planned_minutes INTEGER NOT NULL CHECK (planned_minutes BETWEEN 1 AND 240),
    actual_minutes INTEGER NOT NULL DEFAULT 0 CHECK (actual_minutes BETWEEN 0 AND 480),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN (
        'pending', 'in_progress', 'paused', 'partial', 'completed', 'skipped'
    )),
    target_view TEXT NOT NULL,
    target_payload_json TEXT NOT NULL DEFAULT '{}',
    started_at_ms INTEGER,
    completed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS daily_training_tasks_profile_date_idx
    ON daily_training_tasks (profile_key, date_ymd, sort_order ASC);

CREATE TABLE IF NOT EXISTS coach_plan_adjustments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_key INTEGER NOT NULL DEFAULT 0,
    date_ymd TEXT NOT NULL,
    summary TEXT NOT NULL,
    evidence_json TEXT NOT NULL DEFAULT '{}',
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS coach_plan_adjustments_profile_idx
    ON coach_plan_adjustments (profile_key, created_at_ms DESC);

CREATE TABLE IF NOT EXISTS pedagogical_achievements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_key INTEGER NOT NULL DEFAULT 0,
    achievement_key TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    category TEXT NOT NULL,
    unlocked_at_ms INTEGER NOT NULL,
    UNIQUE (profile_key, achievement_key)
);
