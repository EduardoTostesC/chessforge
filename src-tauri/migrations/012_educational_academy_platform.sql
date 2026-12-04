-- Migração 012: Arquitetura Educacional Completa da Academia ChessForge
-- Pacotes versionados (cf-edu-pack-v1), Cursos, Módulos, Capítulos, Lições,
-- Progresso desacoplado (nunca perdido ao atualizar/remover pacotes),
-- Histórico de tentativas, Retenção FSRS-5 e Avaliação Diagnóstica Inicial.

CREATE TABLE IF NOT EXISTS edu_packages (
    package_id TEXT PRIMARY KEY,
    schema_version TEXT NOT NULL,
    version TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    domain TEXT NOT NULL,
    author TEXT NOT NULL,
    license TEXT NOT NULL,
    origin TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT 'pt-BR',
    level TEXT NOT NULL,
    objectives_json TEXT NOT NULL DEFAULT '[]',
    dependencies_json TEXT NOT NULL DEFAULT '[]',
    review_status TEXT NOT NULL DEFAULT 'verified',
    content_sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    is_optional INTEGER NOT NULL DEFAULT 0,
    is_installed INTEGER NOT NULL DEFAULT 1,
    installed_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_edu_packages_domain
    ON edu_packages(domain, is_installed);

CREATE TABLE IF NOT EXISTS edu_courses (
    course_id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL REFERENCES edu_packages(package_id) ON DELETE CASCADE,
    domain TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    objectives_json TEXT NOT NULL DEFAULT '[]',
    prerequisites_json TEXT NOT NULL DEFAULT '[]',
    references_json TEXT NOT NULL DEFAULT '[]',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_edu_courses_domain_level
    ON edu_courses(domain, level, sort_order);

CREATE TABLE IF NOT EXISTS edu_modules (
    module_id TEXT PRIMARY KEY,
    course_id TEXT NOT NULL REFERENCES edu_courses(course_id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS edu_chapters (
    chapter_id TEXT PRIMARY KEY,
    module_id TEXT NOT NULL REFERENCES edu_modules(module_id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS edu_lessons (
    lesson_id TEXT PRIMARY KEY,
    chapter_id TEXT NOT NULL REFERENCES edu_chapters(chapter_id) ON DELETE CASCADE,
    course_id TEXT NOT NULL,
    domain TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    objectives_json TEXT NOT NULL DEFAULT '[]',
    prerequisites_json TEXT NOT NULL DEFAULT '[]',
    explanation_md TEXT NOT NULL,
    diagrams_json TEXT NOT NULL DEFAULT '[]',
    examples_json TEXT NOT NULL DEFAULT '[]',
    variant_tree_json TEXT NOT NULL DEFAULT '[]',
    activities_json TEXT NOT NULL DEFAULT '[]',
    references_json TEXT NOT NULL DEFAULT '[]',
    estimated_minutes INTEGER NOT NULL DEFAULT 15,
    review_status TEXT NOT NULL DEFAULT 'verified',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_edu_lessons_course
    ON edu_lessons(course_id, sort_order);

CREATE INDEX IF NOT EXISTS idx_edu_lessons_domain_level
    ON edu_lessons(domain, level, sort_order);

-- Progresso e domínio de lições: propositalmente SEM FK CASCADE para `edu_lessons`
-- para que atualizar, desinstalar ou reinstalar pacotes educacionais NUNCA apague o progresso do jogador.
CREATE TABLE IF NOT EXISTS edu_lesson_progress (
    lesson_id TEXT PRIMARY KEY,
    read_completed INTEGER NOT NULL DEFAULT 0,
    exercises_attempted INTEGER NOT NULL DEFAULT 0,
    exercises_passed INTEGER NOT NULL DEFAULT 0,
    exercises_no_hint_passed INTEGER NOT NULL DEFAULT 0,
    unseen_attempted INTEGER NOT NULL DEFAULT 0,
    unseen_passed INTEGER NOT NULL DEFAULT 0,
    mastery_score REAL NOT NULL DEFAULT 0.0,
    mastery_status TEXT NOT NULL DEFAULT 'not_started',
    srs_state TEXT NOT NULL DEFAULT 'new',
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 5.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    srs_algo_version TEXT NOT NULL DEFAULT 'fsrs-5-v1',
    user_notes TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_edu_progress_due
    ON edu_lesson_progress(srs_due_at_ms, mastery_status);

-- Histórico de tentativas por atividade (também preservado independentemente do pacote estar instalado)
CREATE TABLE IF NOT EXISTS edu_activity_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    lesson_id TEXT NOT NULL,
    activity_id TEXT NOT NULL,
    activity_kind TEXT NOT NULL,
    is_unseen INTEGER NOT NULL DEFAULT 0,
    passed INTEGER NOT NULL,
    used_hint INTEGER NOT NULL DEFAULT 0,
    submitted_answer TEXT NOT NULL DEFAULT '',
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    score_pct REAL NOT NULL DEFAULT 0.0,
    attempted_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_edu_attempts_lesson
    ON edu_activity_attempts(lesson_id, attempted_at_ms DESC);

-- Avaliação diagnóstica inicial (recomenda nível adequado sem bloquear acesso voluntário aos demais)
CREATE TABLE IF NOT EXISTS edu_diagnostic_assessments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    overall_recommended_level TEXT NOT NULL,
    domain_levels_json TEXT NOT NULL,
    answers_json TEXT NOT NULL,
    total_score_pct REAL NOT NULL,
    summary TEXT NOT NULL,
    taken_at_ms INTEGER NOT NULL
);
