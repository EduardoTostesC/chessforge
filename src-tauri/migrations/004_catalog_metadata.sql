ALTER TABLE games ADD COLUMN eco TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN white_elo INTEGER CHECK (white_elo IS NULL OR white_elo >= 0);
ALTER TABLE games ADD COLUMN black_elo INTEGER CHECK (black_elo IS NULL OR black_elo >= 0);
ALTER TABLE games ADD COLUMN time_control TEXT NOT NULL DEFAULT '';
ALTER TABLE games ADD COLUMN search_folded TEXT NOT NULL DEFAULT '';

CREATE INDEX games_played_on_id ON games (played_on DESC, id DESC);
