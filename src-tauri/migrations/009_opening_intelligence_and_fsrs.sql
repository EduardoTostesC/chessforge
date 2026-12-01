-- Migração v9: ChessForge Opening Intelligence — índice posicional de aberturas/transposições
-- sobre lichess-org/chess-openings (CC0-1.0), árvores persistentes de repertórios com variantes,
-- comentários, marcações e partidas de referência, e revisão espaçada FSRS-5.

CREATE TABLE game_opening_index (
    game_id INTEGER PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    eco TEXT NOT NULL DEFAULT '',
    opening_name TEXT NOT NULL DEFAULT '',
    variation TEXT NOT NULL DEFAULT '',
    subvariation TEXT NOT NULL DEFAULT '',
    full_name TEXT NOT NULL DEFAULT '',
    book_ply INTEGER NOT NULL DEFAULT 0,
    matched_by_transposition INTEGER NOT NULL DEFAULT 0 CHECK (matched_by_transposition IN (0, 1)),
    openings_version TEXT NOT NULL,
    indexed_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX game_opening_index_eco ON game_opening_index (eco, opening_name);

CREATE TABLE game_opening_positions (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    pos_key TEXT NOT NULL,
    move_uci TEXT NOT NULL,
    move_san TEXT NOT NULL,
    next_pos_key TEXT NOT NULL,
    PRIMARY KEY (game_id, ply)
) STRICT;

CREATE INDEX game_opening_pos_lookup ON game_opening_positions (pos_key, move_uci);
CREATE INDEX game_opening_next_lookup ON game_opening_positions (next_pos_key);

CREATE TABLE repertoires (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER REFERENCES player_profiles (id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    color TEXT NOT NULL CHECK (color IN ('white', 'black')),
    description TEXT NOT NULL DEFAULT '',
    root_fen TEXT NOT NULL DEFAULT 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE repertoire_nodes (
    repertoire_id INTEGER NOT NULL REFERENCES repertoires (id) ON DELETE CASCADE,
    pos_key TEXT NOT NULL,
    fen TEXT NOT NULL,
    comment TEXT NOT NULL DEFAULT '',
    markings_json TEXT NOT NULL DEFAULT '[]',
    eco TEXT NOT NULL DEFAULT '',
    opening_name TEXT NOT NULL DEFAULT '',
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (repertoire_id, pos_key)
) STRICT;

CREATE TABLE repertoire_edges (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repertoire_id INTEGER NOT NULL REFERENCES repertoires (id) ON DELETE CASCADE,
    parent_pos_key TEXT NOT NULL,
    move_uci TEXT NOT NULL,
    move_san TEXT NOT NULL,
    child_pos_key TEXT NOT NULL,
    is_mainline INTEGER NOT NULL DEFAULT 0 CHECK (is_mainline IN (0, 1)),
    is_preferred INTEGER NOT NULL DEFAULT 1 CHECK (is_preferred IN (0, 1)),
    priority_order INTEGER NOT NULL DEFAULT 0,
    comment TEXT NOT NULL DEFAULT '',
    nag TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    UNIQUE (repertoire_id, parent_pos_key, move_uci)
) STRICT;

CREATE INDEX repertoire_edges_parent ON repertoire_edges (repertoire_id, parent_pos_key, is_mainline DESC, priority_order ASC);
CREATE INDEX repertoire_edges_child ON repertoire_edges (repertoire_id, child_pos_key);

CREATE TABLE repertoire_reference_games (
    repertoire_id INTEGER NOT NULL REFERENCES repertoires (id) ON DELETE CASCADE,
    pos_key TEXT NOT NULL,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (repertoire_id, pos_key, game_id)
) STRICT;

CREATE TABLE srs_cards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repertoire_id INTEGER REFERENCES repertoires (id) ON DELETE CASCADE,
    pos_key TEXT NOT NULL,
    fen TEXT NOT NULL,
    color TEXT NOT NULL CHECK (color IN ('white', 'black')),
    expected_moves_json TEXT NOT NULL,
    explanation TEXT NOT NULL DEFAULT '',
    source_kind TEXT NOT NULL CHECK (source_kind IN ('repertoire', 'opening_error')),
    source_game_id INTEGER REFERENCES games (id) ON DELETE SET NULL,
    source_ply INTEGER,
    eco TEXT NOT NULL DEFAULT '',
    opening_name TEXT NOT NULL DEFAULT '',
    algo_version TEXT NOT NULL DEFAULT 'fsrs-5-v1',
    state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'learning', 'review', 'relearning')),
    stability REAL NOT NULL DEFAULT 0.0,
    difficulty REAL NOT NULL DEFAULT 0.0,
    elapsed_days REAL NOT NULL DEFAULT 0.0,
    scheduled_days REAL NOT NULL DEFAULT 0.0,
    reps INTEGER NOT NULL DEFAULT 0,
    lapses INTEGER NOT NULL DEFAULT 0,
    last_review_ms INTEGER,
    due_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (source_kind, repertoire_id, pos_key, color)
) STRICT;

CREATE INDEX srs_cards_due ON srs_cards (due_ms ASC, state);
CREATE INDEX srs_cards_pos ON srs_cards (pos_key, color);
CREATE UNIQUE INDEX srs_cards_opening_error_unique ON srs_cards (pos_key, color) WHERE source_kind = 'opening_error';

CREATE TABLE srs_review_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    card_id INTEGER NOT NULL REFERENCES srs_cards (id) ON DELETE CASCADE,
    rating INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 4),
    played_move_uci TEXT NOT NULL DEFAULT '',
    correct INTEGER NOT NULL CHECK (correct IN (0, 1)),
    response_time_ms INTEGER NOT NULL DEFAULT 0,
    state_before TEXT NOT NULL,
    stability_before REAL NOT NULL,
    difficulty_before REAL NOT NULL,
    stability_after REAL NOT NULL,
    difficulty_after REAL NOT NULL,
    scheduled_days REAL NOT NULL,
    algo_version TEXT NOT NULL,
    reviewed_at_ms INTEGER NOT NULL
) STRICT;

CREATE INDEX srs_review_logs_card ON srs_review_logs (card_id, reviewed_at_ms DESC);
