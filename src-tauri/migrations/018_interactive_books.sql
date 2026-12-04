-- Migração v18: ChessForge Interactive Books (cf-book-pack-v1)
-- Ambiente completo de literatura enxadrística interativa para Windows e Android:
-- 17 entidades relacionais cobrindo catálogo de livros, edições, fontes, permissões multinível,
-- validação de posições sem invenção de metadados ausentes, seções, referências de página PDF/impressa,
-- 20 tipos de unidades pedagógicas, posições com variantes/setas/destaques/peças, partidas referenciadas
-- sem duplicação, 5 camadas explícitas de comentários/atribuição + variantes pessoais, exercícios com
-- critérios específicos, metodologias de treinamento, progresso desacoplado de mera leitura, tentativas,
-- revisão espaçada FSRS-5 e jobs de importação.

CREATE TABLE IF NOT EXISTS books (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    subtitle TEXT NOT NULL DEFAULT '',
    author_name TEXT NOT NULL,
    description TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN (
        'Fundamentos',
        'Aberturas',
        'Táticas',
        'Combinações',
        'Meio-jogo',
        'Estratégia',
        'Ataque',
        'Defesa',
        'Finais',
        'Partidas de mestres',
        'Preparação competitiva'
    )),
    recommended_level TEXT NOT NULL CHECK (recommended_level IN (
        'basic', 'intermediate', 'advanced', 'competitive', 'specialist'
    )),
    language TEXT NOT NULL DEFAULT 'pt-BR',
    bibliographic_id TEXT NOT NULL DEFAULT '',
    package_id TEXT NOT NULL DEFAULT '',
    package_version TEXT NOT NULL DEFAULT '1.0.0',
    content_sha256 TEXT NOT NULL DEFAULT '',
    is_builtin INTEGER NOT NULL DEFAULT 1,
    is_installed INTEGER NOT NULL DEFAULT 1,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 100,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_books_category_level ON books (category, recommended_level, is_installed);

CREATE TABLE IF NOT EXISTS book_editions (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    edition_label TEXT NOT NULL,
    publication_year TEXT NOT NULL DEFAULT '',
    publisher_or_repo TEXT NOT NULL DEFAULT '',
    translator_or_editor TEXT NOT NULL DEFAULT '',
    notation_system TEXT NOT NULL DEFAULT 'algebraic' CHECK (notation_system IN (
        'algebraic', 'descriptive_en', 'descriptive_pt'
    )),
    total_printed_pages INTEGER NOT NULL DEFAULT 0,
    is_primary_edition INTEGER NOT NULL DEFAULT 1,
    edition_notes TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_book_editions_book ON book_editions (book_id);

CREATE TABLE IF NOT EXISTS book_sources (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    source_kind TEXT NOT NULL CHECK (source_kind IN (
        'original_chessforge_pack',
        'public_domain_verified',
        'authorized_pack',
        'private_user_pdf',
        'bibliographic_reference'
    )),
    origin_label TEXT NOT NULL,
    source_url_or_ref TEXT NOT NULL DEFAULT '',
    private_pdf_id TEXT,
    imported_at_ms INTEGER NOT NULL,
    jurisdiction_note TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_book_sources_book ON book_sources (book_id);

CREATE TABLE IF NOT EXISTS content_permissions (
    id TEXT PRIMARY KEY,
    scope_kind TEXT NOT NULL CHECK (scope_kind IN (
        'book', 'package', 'unit', 'position', 'annotation'
    )),
    scope_id TEXT NOT NULL,
    permission_level TEXT NOT NULL CHECK (permission_level IN (
        'public_open',
        'public_with_attribution',
        'licensed_local_pack',
        'reference_metadata_only',
        'private_local_only',
        'restricted_no_redistribution'
    )),
    license_label TEXT NOT NULL,
    allow_public_export INTEGER NOT NULL DEFAULT 0,
    allow_author_quote INTEGER NOT NULL DEFAULT 0,
    copyright_holder TEXT NOT NULL DEFAULT '',
    verification_note TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (scope_kind, scope_id)
);

CREATE INDEX IF NOT EXISTS idx_content_permissions_scope ON content_permissions (scope_kind, scope_id);

CREATE TABLE IF NOT EXISTS content_validation (
    id TEXT PRIMARY KEY,
    target_kind TEXT NOT NULL CHECK (target_kind IN (
        'book_pack', 'position', 'unit', 'exercise', 'import_job'
    )),
    target_id TEXT NOT NULL,
    validator_layer TEXT NOT NULL CHECK (validator_layer IN (
        'cozy_chess_and_chessjs', 'cozy_chess', 'stockfish_uci', 'syzygy', 'human_review'
    )),
    validation_status TEXT NOT NULL CHECK (validation_status IN (
        'verified', 'partial_metadata', 'needs_human_review', 'rejected'
    )),
    confidence_level TEXT NOT NULL CHECK (confidence_level IN (
        'exact', 'high', 'medium', 'inferred_partial'
    )),
    missing_fen_fields_json TEXT NOT NULL DEFAULT '[]',
    checksum_sha256 TEXT NOT NULL DEFAULT '',
    validation_notes TEXT NOT NULL DEFAULT '',
    validated_at_ms INTEGER NOT NULL,
    UNIQUE (target_kind, target_id)
);

CREATE INDEX IF NOT EXISTS idx_content_validation_target ON content_validation (target_kind, target_id);

CREATE TABLE IF NOT EXISTS book_sections (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    parent_section_id TEXT,
    section_number TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    printed_page_start TEXT NOT NULL DEFAULT '',
    printed_page_end TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_book_sections_book ON book_sections (book_id, sort_order);

CREATE TABLE IF NOT EXISTS book_study_units (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    section_id TEXT NOT NULL REFERENCES book_sections(id) ON DELETE CASCADE,
    unit_code TEXT NOT NULL,
    title TEXT NOT NULL,
    unit_type TEXT NOT NULL CHECK (unit_type IN (
        'conceptual_intro',
        'theoretical_explanation',
        'position_showcase',
        'step_by_step_demo',
        'full_game_analysis',
        'variation_exploration',
        'pattern_recognition',
        'move_choice',
        'plan_choice',
        'threat_identification',
        'blind_calculation',
        'positional_evaluation',
        'engine_practice',
        'winning_endgame_conversion',
        'drawn_endgame_defense',
        'unsound_sacrifice_detection',
        'guess_master_move',
        'content_review',
        'mastery_assessment',
        'unseen_transfer_exercise'
    )),
    conceptual_explanation_original TEXT NOT NULL,
    author_commentary_authorized TEXT NOT NULL DEFAULT '',
    author_quote_source_page TEXT NOT NULL DEFAULT '',
    engine_analysis_summary TEXT NOT NULL DEFAULT '',
    concepts_json TEXT NOT NULL DEFAULT '[]',
    cross_links_json TEXT NOT NULL DEFAULT '[]',
    sort_order INTEGER NOT NULL DEFAULT 1,
    estimated_minutes INTEGER NOT NULL DEFAULT 8
);

CREATE INDEX IF NOT EXISTS idx_book_units_book ON book_study_units (book_id, sort_order);

CREATE TABLE IF NOT EXISTS book_positions (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    unit_id TEXT NOT NULL REFERENCES book_study_units(id) ON DELETE CASCADE,
    position_code TEXT NOT NULL,
    title TEXT NOT NULL,
    original_fen TEXT NOT NULL,
    fen_has_explicit_castling INTEGER NOT NULL DEFAULT 1,
    fen_has_explicit_ep INTEGER NOT NULL DEFAULT 1,
    fen_has_explicit_clocks INTEGER NOT NULL DEFAULT 1,
    known_move_history_uci TEXT NOT NULL DEFAULT '',
    side_to_move TEXT NOT NULL CHECK (side_to_move IN ('w', 'b')),
    board_orientation TEXT NOT NULL DEFAULT 'white' CHECK (board_orientation IN ('white', 'black')),
    mainline_uci_json TEXT NOT NULL DEFAULT '[]',
    mainline_san_json TEXT NOT NULL DEFAULT '[]',
    variations_json TEXT NOT NULL DEFAULT '[]',
    arrows_json TEXT NOT NULL DEFAULT '[]',
    highlights_json TEXT NOT NULL DEFAULT '[]',
    piece_callouts_json TEXT NOT NULL DEFAULT '[]',
    move_comments_json TEXT NOT NULL DEFAULT '[]',
    origin_label TEXT NOT NULL DEFAULT '',
    physical_pdf_page INTEGER,
    printed_page TEXT NOT NULL DEFAULT '',
    diagram_identifier TEXT NOT NULL DEFAULT '',
    solution_uci_json TEXT NOT NULL DEFAULT '[]',
    alternatives_uci_json TEXT NOT NULL DEFAULT '[]',
    confidence_level TEXT NOT NULL DEFAULT 'exact' CHECK (confidence_level IN (
        'exact', 'high', 'medium', 'inferred_partial'
    )),
    validation_status TEXT NOT NULL DEFAULT 'verified' CHECK (validation_status IN (
        'verified', 'partial_metadata', 'needs_human_review', 'rejected'
    )),
    permission_level TEXT NOT NULL DEFAULT 'public_with_attribution',
    reuse_library_game_id TEXT,
    reuse_catalog_game_id INTEGER
);

CREATE INDEX IF NOT EXISTS idx_book_positions_unit ON book_positions (unit_id);
CREATE INDEX IF NOT EXISTS idx_book_positions_book ON book_positions (book_id);

CREATE TABLE IF NOT EXISTS book_page_references (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    edition_id TEXT,
    private_pdf_id TEXT,
    physical_pdf_page INTEGER,
    printed_page_label TEXT NOT NULL DEFAULT '',
    section_id TEXT,
    diagram_identifier TEXT NOT NULL DEFAULT '',
    excerpt_reference_note TEXT NOT NULL DEFAULT '',
    linked_position_id TEXT,
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_book_page_refs_book ON book_page_references (book_id, physical_pdf_page);

CREATE TABLE IF NOT EXISTS book_game_references (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    unit_id TEXT NOT NULL REFERENCES book_study_units(id) ON DELETE CASCADE,
    library_game_id TEXT,
    catalog_game_id INTEGER,
    reference_role TEXT NOT NULL CHECK (reference_role IN (
        'model_game', 'player_own_game', 'variation_parallel', 'historical_stem'
    )),
    critical_ply INTEGER NOT NULL DEFAULT 0,
    note_original TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_book_game_refs_book ON book_game_references (book_id, unit_id);

-- Sem ON DELETE CASCADE para preservar notas pessoais e variantes próprias mesmo após reinstalar/atualizar pacotes
CREATE TABLE IF NOT EXISTS book_annotations (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    unit_id TEXT NOT NULL DEFAULT '',
    position_id TEXT NOT NULL DEFAULT '',
    ply INTEGER NOT NULL DEFAULT 0,
    annotation_layer TEXT NOT NULL CHECK (annotation_layer IN (
        'author_authorized',
        'page_reference',
        'chessforge_editorial',
        'engine_analysis',
        'personal_note',
        'personal_variation'
    )),
    author_label TEXT NOT NULL,
    body TEXT NOT NULL,
    personal_variation_uci TEXT NOT NULL DEFAULT '',
    personal_variation_san TEXT NOT NULL DEFAULT '',
    physical_pdf_page INTEGER,
    printed_page TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_book_annotations_lookup ON book_annotations (book_id, unit_id, position_id, ply);

CREATE TABLE IF NOT EXISTS book_exercises (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    unit_id TEXT NOT NULL REFERENCES book_study_units(id) ON DELETE CASCADE,
    position_id TEXT NOT NULL REFERENCES book_positions(id) ON DELETE CASCADE,
    exercise_code TEXT NOT NULL,
    activity_type TEXT NOT NULL CHECK (activity_type IN (
        'comprehension_question',
        'pattern_recognition',
        'move_choice',
        'plan_choice',
        'threat_identification',
        'blind_calculation',
        'positional_evaluation',
        'engine_practice',
        'winning_endgame_conversion',
        'drawn_endgame_defense',
        'unsound_sacrifice_detection',
        'guess_master_move',
        'content_review',
        'mastery_assessment',
        'unseen_transfer_exercise'
    )),
    prompt_text TEXT NOT NULL,
    evaluation_criteria_json TEXT NOT NULL DEFAULT '{}',
    options_json TEXT NOT NULL DEFAULT '[]',
    expected_moves_uci_json TEXT NOT NULL DEFAULT '[]',
    accepted_alternatives_uci_json TEXT NOT NULL DEFAULT '[]',
    refutation_line_san TEXT NOT NULL DEFAULT '',
    progressive_hints_json TEXT NOT NULL DEFAULT '[]',
    solution_explanation_original TEXT NOT NULL,
    is_unseen_transfer INTEGER NOT NULL DEFAULT 0,
    difficulty INTEGER NOT NULL DEFAULT 1400,
    sort_order INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_book_exercises_unit ON book_exercises (unit_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_book_exercises_book ON book_exercises (book_id, is_unseen_transfer);

CREATE TABLE IF NOT EXISTS book_training_methods (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description_pt TEXT NOT NULL,
    recommended_modes_json TEXT NOT NULL DEFAULT '[]',
    config_json TEXT NOT NULL DEFAULT '{}'
);

-- Sem ON DELETE CASCADE para preservar todo o histórico e domínio do usuário ao atualizar/desinstalar livros
CREATE TABLE IF NOT EXISTS book_progress (
    book_id TEXT PRIMARY KEY,
    read_units_json TEXT NOT NULL DEFAULT '[]',
    completed_unit_ids_json TEXT NOT NULL DEFAULT '[]',
    read_pct REAL NOT NULL DEFAULT 0.0,
    activities_completed_pct REAL NOT NULL DEFAULT 0.0,
    demonstrated_mastery_pct REAL NOT NULL DEFAULT 0.0,
    retention_pct REAL NOT NULL DEFAULT 0.0,
    accuracy_pct REAL NOT NULL DEFAULT 0.0,
    avg_solve_ms INTEGER NOT NULL DEFAULT 0,
    total_study_time_sec INTEGER NOT NULL DEFAULT 0,
    attempts_count INTEGER NOT NULL DEFAULT 0,
    hints_used_count INTEGER NOT NULL DEFAULT 0,
    mastered_concepts_json TEXT NOT NULL DEFAULT '[]',
    deficient_concepts_json TEXT NOT NULL DEFAULT '[]',
    mastery_status TEXT NOT NULL DEFAULT 'not_started' CHECK (mastery_status IN (
        'not_started',
        'reading',
        'practicing',
        'needs_transfer_or_retention',
        'mastered'
    )),
    last_mode TEXT NOT NULL DEFAULT 'interactive_course' CHECK (last_mode IN (
        'companion_reading', 'interactive_course', 'training', 'review'
    )),
    last_unit_id TEXT NOT NULL DEFAULT '',
    last_position_id TEXT NOT NULL DEFAULT '',
    last_ply INTEGER NOT NULL DEFAULT 0,
    last_physical_pdf_page INTEGER NOT NULL DEFAULT 1,
    last_printed_page TEXT NOT NULL DEFAULT '',
    last_activity_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS book_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    book_id TEXT NOT NULL,
    unit_id TEXT NOT NULL,
    exercise_id TEXT NOT NULL,
    study_mode TEXT NOT NULL CHECK (study_mode IN (
        'companion_reading', 'interactive_course', 'training', 'review'
    )),
    activity_type TEXT NOT NULL,
    submitted_move_uci TEXT NOT NULL DEFAULT '',
    submitted_line_san TEXT NOT NULL DEFAULT '',
    submitted_choice TEXT NOT NULL DEFAULT '',
    submitted_reasoning TEXT NOT NULL DEFAULT '',
    passed INTEGER NOT NULL DEFAULT 0,
    score_pct REAL NOT NULL DEFAULT 0.0,
    hints_used INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    is_unseen_transfer INTEGER NOT NULL DEFAULT 0,
    feedback_verdict TEXT NOT NULL DEFAULT '',
    attempted_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_book_attempts_book ON book_attempts (book_id, attempted_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_book_attempts_exercise ON book_attempts (exercise_id);

CREATE TABLE IF NOT EXISTS book_review_schedule (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    unit_id TEXT NOT NULL,
    exercise_id TEXT NOT NULL,
    concept_tag TEXT NOT NULL DEFAULT '',
    source_reason TEXT NOT NULL CHECK (source_reason IN (
        'forgotten_exercise',
        'unmastered_concept',
        'previous_error',
        'player_game_weakness'
    )),
    srs_state TEXT NOT NULL DEFAULT 'new',
    srs_stability REAL NOT NULL DEFAULT 0.0,
    srs_difficulty REAL NOT NULL DEFAULT 5.0,
    srs_reps INTEGER NOT NULL DEFAULT 0,
    srs_lapses INTEGER NOT NULL DEFAULT 0,
    srs_due_at_ms INTEGER NOT NULL DEFAULT 0,
    srs_last_review_ms INTEGER,
    srs_scheduled_days REAL NOT NULL DEFAULT 0.0,
    srs_algo_version TEXT NOT NULL DEFAULT 'fsrs-5-v1',
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (book_id, exercise_id)
);

CREATE INDEX IF NOT EXISTS idx_book_review_due ON book_review_schedule (srs_due_at_ms ASC, book_id);

CREATE TABLE IF NOT EXISTS book_import_jobs (
    id TEXT PRIMARY KEY,
    job_code TEXT NOT NULL,
    source_kind TEXT NOT NULL CHECK (source_kind IN (
        'cf_book_pack_json', 'private_pdf_link', 'pgn_chapter_import'
    )),
    source_label TEXT NOT NULL,
    target_book_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (status IN (
        'queued', 'validating', 'completed', 'blocked', 'failed'
    )),
    items_processed INTEGER NOT NULL DEFAULT 0,
    items_validated INTEGER NOT NULL DEFAULT 0,
    items_rejected INTEGER NOT NULL DEFAULT 0,
    warnings_json TEXT NOT NULL DEFAULT '[]',
    blocker_reason TEXT NOT NULL DEFAULT '',
    manifest_sha256 TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    finished_at_ms INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_book_import_jobs_created ON book_import_jobs (created_at_ms DESC);
