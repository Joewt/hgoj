-- HGOJ v3.2.0 migration: Trigram indexes for selector remote search (contests & users)
-- pg_trgm extension and problems_{title,source}_trgm_idx were already created in 0004.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS contests_title_trgm_idx
  ON contests USING gin (title gin_trgm_ops);

CREATE INDEX IF NOT EXISTS users_nickname_trgm_idx
  ON users USING gin (nickname gin_trgm_ops);

CREATE INDEX IF NOT EXISTS users_username_trgm_idx
  ON users USING gin ((username::text) gin_trgm_ops);
