-- Migração 011: Banco Profissional (hashes posicionais, estrutura de peões, sequências, FTS5),
-- Preparação para Torneios, Preparação contra Adversários, Múltiplas Engines UCI e Syzygy local.

-- ============================================================================
-- 1. BANCO PROFISSIONAL: Indexação Posicional, Estrutura de Peões, Sequências e FTS5
-- ============================================================================

CREATE TABLE IF NOT EXISTS game_position_hashes (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    pos_hash INTEGER NOT NULL,
    pos_key TEXT NOT NULL,
    pawn_hash INTEGER NOT NULL,
    pawn_key TEXT NOT NULL,
    PRIMARY KEY (game_id, ply)
);

CREATE INDEX IF NOT EXISTS idx_gph_pos_hash
    ON game_position_hashes(pos_hash, game_id, ply);

CREATE INDEX IF NOT EXISTS idx_gph_pawn_hash
    ON game_position_hashes(pawn_hash, game_id, ply);

CREATE TABLE IF NOT EXISTS game_move_sequences (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    moves_uci TEXT NOT NULL,
    opening_pos_key TEXT NOT NULL DEFAULT '',
    opening_eco TEXT NOT NULL DEFAULT '',
    opening_name TEXT NOT NULL DEFAULT '',
    indexed_version INTEGER NOT NULL DEFAULT 1,
    indexed_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_gms_opening_eco
    ON game_move_sequences(opening_eco, game_id);

CREATE INDEX IF NOT EXISTS idx_gms_opening_pos_key
    ON game_move_sequences(opening_pos_key, game_id);

-- Índice textual SQLite FTS5 com remoção de diacríticos para busca textual rápida em bases grandes
CREATE VIRTUAL TABLE IF NOT EXISTS games_fts USING fts5(
    game_id UNINDEXED,
    white,
    black,
    event,
    site,
    eco,
    opening_name,
    time_control,
    tokenize='unicode61 remove_diacritics 2'
);

-- ============================================================================
-- 2. PREPARAÇÃO PARA TORNEIOS
-- ============================================================================

CREATE TABLE IF NOT EXISTS tournaments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL DEFAULT '',
    modality TEXT NOT NULL DEFAULT 'Classical',
    objectives TEXT NOT NULL DEFAULT '',
    rounds_count INTEGER NOT NULL DEFAULT 7,
    daily_training_minutes INTEGER NOT NULL DEFAULT 60,
    status TEXT NOT NULL DEFAULT 'upcoming',
    notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tournament_prep_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tournament_id INTEGER NOT NULL REFERENCES tournaments(id) ON DELETE CASCADE,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    target_minutes INTEGER NOT NULL DEFAULT 30,
    completed_minutes INTEGER NOT NULL DEFAULT 0,
    completed INTEGER NOT NULL DEFAULT 0,
    priority INTEGER NOT NULL DEFAULT 1,
    evidence_note TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tpi_tournament
    ON tournament_prep_items(tournament_id, priority, id);

CREATE TABLE IF NOT EXISTS tournament_rounds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tournament_id INTEGER NOT NULL REFERENCES tournaments(id) ON DELETE CASCADE,
    round_number INTEGER NOT NULL,
    opponent_name TEXT NOT NULL DEFAULT '',
    opponent_rating INTEGER,
    player_color TEXT NOT NULL DEFAULT 'white',
    result TEXT NOT NULL DEFAULT '*',
    game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
    time_management_note TEXT NOT NULL DEFAULT '',
    post_round_review TEXT NOT NULL DEFAULT '',
    key_takeaways TEXT NOT NULL DEFAULT '',
    reviewed INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (tournament_id, round_number)
);

CREATE INDEX IF NOT EXISTS idx_tr_tournament
    ON tournament_rounds(tournament_id, round_number);

-- ============================================================================
-- 3. PREPARAÇÃO CONTRA ADVERSÁRIOS (isolado das estatísticas pessoais)
-- ============================================================================

CREATE TABLE IF NOT EXISTS opponent_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    display_name TEXT NOT NULL,
    platform TEXT NOT NULL DEFAULT 'manual',
    username TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (platform, username, display_name)
);

CREATE TABLE IF NOT EXISTS opponent_game_links (
    opponent_id INTEGER NOT NULL REFERENCES opponent_profiles(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    opponent_color TEXT,
    PRIMARY KEY (opponent_id, game_id)
);

CREATE INDEX IF NOT EXISTS idx_ogl_game
    ON opponent_game_links(game_id);

-- ============================================================================
-- 4. MÚLTIPLAS ENGINES UCI E TABLEBASES SYZYGY LOCAIS (estritamente máquina-local)
-- ============================================================================

CREATE TABLE IF NOT EXISTS configured_engines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    executable_path TEXT NOT NULL,
    resource_profile TEXT NOT NULL DEFAULT 'equilibrado',
    threads INTEGER NOT NULL DEFAULT 2,
    hash_mb INTEGER NOT NULL DEFAULT 64,
    limit_strength INTEGER NOT NULL DEFAULT 0,
    uci_elo INTEGER,
    skill_level INTEGER,
    is_primary INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS syzygy_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    paths_json TEXT NOT NULL DEFAULT '[]',
    probe_limit INTEGER NOT NULL DEFAULT 5,
    fifty_move_rule INTEGER NOT NULL DEFAULT 1,
    updated_at_ms INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO syzygy_settings (id, paths_json, probe_limit, fifty_move_rule, updated_at_ms)
VALUES (1, '[]', 5, 1, 0);
