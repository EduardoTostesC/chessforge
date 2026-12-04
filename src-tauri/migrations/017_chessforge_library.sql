-- Migração v17: ChessForge Library — biblioteca enxadrística profissional pesquisável
-- com coleções históricas, autores, jogadores, torneios, 14 livros de referência, estudos,
-- partidas comentadas, exercícios derivados, diagramas, referências cruzadas, favoritos,
-- progresso de estudo, Biblioteca Privada de PDFs locais (sem DRM/nuvem), conversor de
-- notação com revisão humana e pipeline editorial com bloqueio de vazamento privado.

CREATE TABLE IF NOT EXISTS library_collections (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN (
        'gm_historical', 'studies', 'reference_books', 'tournament', 'thematic', 'editorial_package'
    )),
    description TEXT NOT NULL DEFAULT '',
    target_games_goal INTEGER NOT NULL DEFAULT 0,
    player_slug TEXT,
    themes_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    edition TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    jurisdiction_note TEXT NOT NULL DEFAULT '',
    manifest_sha256 TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE IF NOT EXISTS library_authors (
    slug TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN (
        'historical_author', 'chessforge_editorial', 'translator', 'user'
    )),
    bio TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL,
    license TEXT NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    imported_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS library_players (
    slug TEXT PRIMARY KEY,
    full_name TEXT NOT NULL,
    era TEXT NOT NULL,
    nationality TEXT NOT NULL,
    peak_title TEXT NOT NULL DEFAULT 'GM',
    world_champion_years TEXT NOT NULL DEFAULT '',
    style_summary TEXT NOT NULL DEFAULT '',
    target_games_goal INTEGER NOT NULL DEFAULT 0,
    priority_rank INTEGER NOT NULL DEFAULT 100,
    origin TEXT NOT NULL,
    license TEXT NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    imported_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS library_tournaments (
    slug TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    location TEXT NOT NULL DEFAULT '',
    year TEXT NOT NULL DEFAULT '',
    format TEXT NOT NULL DEFAULT '',
    historical_context TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL,
    license TEXT NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    imported_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS library_reference_books (
    slug TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    author_name TEXT NOT NULL,
    translator_or_editor TEXT NOT NULL DEFAULT '',
    first_published_year TEXT NOT NULL DEFAULT '',
    edition TEXT NOT NULL DEFAULT '',
    isbn_or_ref TEXT NOT NULL DEFAULT '',
    open_source_url TEXT NOT NULL DEFAULT '',
    copyright_status TEXT NOT NULL CHECK (copyright_status IN (
        'copyrighted_metadata_only', 'public_domain_us_check_local', 'open_license'
    )),
    license TEXT NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    jurisdiction_note TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL,
    themes_json TEXT NOT NULL DEFAULT '[]',
    pedagogical_summary TEXT NOT NULL DEFAULT '',
    cross_academy_domains_json TEXT NOT NULL DEFAULT '[]',
    imported_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS library_games (
    id TEXT PRIMARY KEY,
    collection_id TEXT NOT NULL REFERENCES library_collections (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    white TEXT NOT NULL,
    black TEXT NOT NULL,
    white_slug TEXT,
    black_slug TEXT,
    tournament_slug TEXT,
    event TEXT NOT NULL,
    site TEXT NOT NULL DEFAULT '',
    date_str TEXT NOT NULL DEFAULT '',
    round TEXT NOT NULL DEFAULT '',
    result TEXT NOT NULL,
    eco TEXT NOT NULL DEFAULT '',
    opening_name TEXT NOT NULL DEFAULT '',
    pgn TEXT NOT NULL,
    initial_fen TEXT NOT NULL,
    moves_uci_json TEXT NOT NULL,
    ply_count INTEGER NOT NULL,
    historical_context TEXT NOT NULL DEFAULT '',
    commentary_author TEXT NOT NULL,
    plans_json TEXT NOT NULL DEFAULT '[]',
    critical_moments_json TEXT NOT NULL DEFAULT '[]',
    variations_json TEXT NOT NULL DEFAULT '[]',
    themes_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    edition TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    jurisdiction_note TEXT NOT NULL DEFAULT '',
    editorial_status TEXT NOT NULL DEFAULT 'published' CHECK (editorial_status IN (
        'draft', 'validated', 'reviewed', 'published', 'rejected'
    ))
) STRICT;

CREATE INDEX IF NOT EXISTS library_games_collection_idx ON library_games (collection_id);
CREATE INDEX IF NOT EXISTS library_games_players_idx ON library_games (white_slug, black_slug);
CREATE INDEX IF NOT EXISTS library_games_eco_idx ON library_games (eco);

CREATE TABLE IF NOT EXISTS library_studies (
    id TEXT PRIMARY KEY,
    collection_id TEXT NOT NULL REFERENCES library_collections (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    composer TEXT NOT NULL,
    year TEXT NOT NULL DEFAULT '',
    publication TEXT NOT NULL DEFAULT '',
    fen TEXT NOT NULL,
    goal TEXT NOT NULL CHECK (goal IN ('win', 'draw', 'mate')),
    solution_uci_json TEXT NOT NULL,
    solution_san_json TEXT NOT NULL,
    commentary_original TEXT NOT NULL,
    themes_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    edition TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    jurisdiction_note TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE IF NOT EXISTS library_diagrams (
    id TEXT PRIMARY KEY,
    source_kind TEXT NOT NULL CHECK (source_kind IN ('game', 'study', 'private_pdf', 'editorial')),
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    fen TEXT NOT NULL,
    caption TEXT NOT NULL DEFAULT '',
    themes_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    edition TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    ))
) STRICT;

CREATE TABLE IF NOT EXISTS library_exercises (
    id TEXT PRIMARY KEY,
    source_kind TEXT NOT NULL CHECK (source_kind IN ('game', 'study', 'private_pdf')),
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    fen TEXT NOT NULL,
    side_to_move TEXT NOT NULL CHECK (side_to_move IN ('white', 'black')),
    prompt TEXT NOT NULL,
    best_move_uci TEXT NOT NULL,
    best_move_san TEXT NOT NULL,
    acceptable_moves_uci_json TEXT NOT NULL DEFAULT '[]',
    explanation_original TEXT NOT NULL,
    themes_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    license TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    ))
) STRICT;

CREATE TABLE IF NOT EXISTS library_comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    item_kind TEXT NOT NULL CHECK (item_kind IN ('game', 'study', 'book', 'private_pdf')),
    item_id TEXT NOT NULL,
    ply INTEGER NOT NULL DEFAULT -1,
    author_label TEXT NOT NULL,
    is_user_comment INTEGER NOT NULL DEFAULT 0 CHECK (is_user_comment IN (0, 1)),
    body TEXT NOT NULL,
    variation_san TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS library_comments_item_idx ON library_comments (item_kind, item_id, ply);

CREATE TABLE IF NOT EXISTS library_cross_refs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    from_kind TEXT NOT NULL,
    from_id TEXT NOT NULL,
    to_kind TEXT NOT NULL,
    to_id TEXT NOT NULL,
    relation_label TEXT NOT NULL,
    UNIQUE (from_kind, from_id, to_kind, to_id)
) STRICT;

CREATE TABLE IF NOT EXISTS library_favorites (
    item_kind TEXT NOT NULL,
    item_id TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (item_kind, item_id)
) STRICT;

CREATE TABLE IF NOT EXISTS library_study_progress (
    item_kind TEXT NOT NULL,
    item_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'not_started' CHECK (status IN (
        'not_started', 'reading', 'studying', 'completed'
    )),
    progress_pct REAL NOT NULL DEFAULT 0.0,
    last_ply INTEGER NOT NULL DEFAULT 0,
    last_page INTEGER NOT NULL DEFAULT 1,
    guess_attempts INTEGER NOT NULL DEFAULT 0,
    guess_hits INTEGER NOT NULL DEFAULT 0,
    personal_notes TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (item_kind, item_id)
) STRICT;

-- Biblioteca Privada de PDFs fornecidos pelo usuário (100% local, sem envio externo, sem contorno de DRM)
CREATE TABLE IF NOT EXISTS library_private_pdfs (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    author_label TEXT NOT NULL DEFAULT '',
    edition TEXT NOT NULL DEFAULT '',
    file_name TEXT NOT NULL,
    local_storage_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    page_count INTEGER,
    has_drm_or_encryption INTEGER NOT NULL DEFAULT 0 CHECK (has_drm_or_encryption IN (0, 1)),
    is_private INTEGER NOT NULL DEFAULT 1 CHECK (is_private = 1),
    distribution_permission TEXT NOT NULL DEFAULT 'private_local_only'
        CHECK (distribution_permission = 'private_local_only'),
    current_page INTEGER NOT NULL DEFAULT 1,
    bookmarks_json TEXT NOT NULL DEFAULT '[]',
    personal_notes TEXT NOT NULL DEFAULT '',
    imported_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS library_private_pdf_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pdf_id TEXT NOT NULL REFERENCES library_private_pdfs (id) ON DELETE CASCADE,
    page_number INTEGER NOT NULL DEFAULT 1,
    link_kind TEXT NOT NULL CHECK (link_kind IN ('pgn', 'fen', 'exercise', 'note')),
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    validated INTEGER NOT NULL DEFAULT 0 CHECK (validated IN (0, 1)),
    created_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS library_pdf_links_idx ON library_private_pdf_links (pdf_id, page_number);

CREATE TABLE IF NOT EXISTS library_notation_conversions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pdf_id TEXT REFERENCES library_private_pdfs (id) ON DELETE SET NULL,
    page_number INTEGER,
    source_notation_kind TEXT NOT NULL CHECK (source_notation_kind IN (
        'algebraic_pgn', 'descriptive_english', 'descriptive_portuguese', 'mixed_text_extract'
    )),
    raw_input TEXT NOT NULL,
    converted_pgn TEXT NOT NULL,
    extracted_fens_json TEXT NOT NULL DEFAULT '[]',
    warnings_json TEXT NOT NULL DEFAULT '[]',
    human_reviewed INTEGER NOT NULL DEFAULT 0 CHECK (human_reviewed IN (0, 1)),
    reviewer_notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;

-- Pipeline Editorial & Manifestos de Procedência / Licença com bloqueio contra conteúdo privado
CREATE TABLE IF NOT EXISTS library_editorial_packages (
    package_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    version TEXT NOT NULL,
    origin TEXT NOT NULL,
    author TEXT NOT NULL,
    edition TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL,
    jurisdiction_note TEXT NOT NULL DEFAULT '',
    distribution_permission TEXT NOT NULL CHECK (distribution_permission IN (
        'public_open', 'public_with_attribution', 'reference_metadata_only',
        'private_local_only', 'restricted_no_redistribution'
    )),
    manifest_json TEXT NOT NULL,
    content_sha256 TEXT NOT NULL,
    items_count INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
        'draft', 'validated', 'reviewed', 'published', 'blocked'
    )),
    blocker_reason TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;
