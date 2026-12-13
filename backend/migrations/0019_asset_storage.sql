-- HGOJ v3.19.0 migration: generic asset storage, asset library, migration jobs and user avatars
--
-- Public identity: every asset carries an external `public_id` (UUIDv4). The internal BIGSERIAL
-- `id` is only used for foreign keys, references, migration bookkeeping and logs. HTTP responses,
-- URLs and problem package manifests must never expose the internal id.

CREATE TABLE IF NOT EXISTS assets (
  id              BIGSERIAL PRIMARY KEY,
  public_id       UUID NOT NULL DEFAULT gen_random_uuid(),
  kind            TEXT NOT NULL,               -- image | attachment
  mime            TEXT NOT NULL,
  ext             TEXT NOT NULL,
  original_name   TEXT NOT NULL,
  object_key      TEXT NOT NULL,
  storage_backend TEXT NOT NULL,               -- local | s3
  size_bytes      BIGINT NOT NULL,
  width           INTEGER,
  height          INTEGER,
  sha256          TEXT NOT NULL,
  scope_type      TEXT NOT NULL,               -- unbound | global | problem | announcement | contest | avatar
  scope_id        BIGINT,
  review_status   TEXT NOT NULL DEFAULT 'approved', -- approved | pending | rejected | canceled
  reviewed_by     BIGINT REFERENCES users(id) ON DELETE SET NULL,
  reviewed_at     TIMESTAMPTZ,
  review_note     TEXT,
  uploaded_by     BIGINT REFERENCES users(id) ON DELETE SET NULL,
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  bound_at        TIMESTAMPTZ,
  deleted_at      TIMESTAMPTZ,
  deleted_by      BIGINT REFERENCES users(id) ON DELETE SET NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS assets_public_id_uidx ON assets (public_id);
CREATE UNIQUE INDEX IF NOT EXISTS assets_backend_key_uidx
  ON assets (storage_backend, object_key);
CREATE INDEX IF NOT EXISTS assets_scope_idx ON assets (scope_type, scope_id);
CREATE INDEX IF NOT EXISTS assets_uploader_idx ON assets (uploaded_by, created_at DESC);
CREATE INDEX IF NOT EXISTS assets_unbound_idx ON assets (created_at) WHERE scope_type = 'unbound' AND deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS assets_trash_idx ON assets (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS assets_review_idx ON assets (review_status, created_at) WHERE scope_type = 'avatar' AND deleted_at IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS assets_avatar_pending_uidx
  ON assets (scope_id)
  WHERE scope_type = 'avatar' AND review_status = 'pending' AND deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS asset_variants (
  asset_id        BIGINT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
  variant         TEXT NOT NULL,               -- thumb
  mime            TEXT NOT NULL,
  object_key      TEXT NOT NULL,
  storage_backend TEXT NOT NULL,
  size_bytes      BIGINT NOT NULL,
  width           INTEGER,
  height          INTEGER,
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (asset_id, variant)
);
CREATE UNIQUE INDEX IF NOT EXISTS asset_variants_backend_key_uidx
  ON asset_variants (storage_backend, object_key);

CREATE TABLE IF NOT EXISTS asset_references (
  asset_id   BIGINT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
  ref_type   TEXT NOT NULL,                     -- problem | announcement | contest | user
  ref_id     BIGINT NOT NULL,
  field      TEXT NOT NULL,                     -- statement_md / content_md / description_md / samples / avatar
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (asset_id, ref_type, ref_id, field)
);
CREATE INDEX IF NOT EXISTS asset_references_target_idx
  ON asset_references (ref_type, ref_id);

CREATE TABLE IF NOT EXISTS storage_migration_jobs (
  id             BIGSERIAL PRIMARY KEY,
  target_backend TEXT NOT NULL,                 -- local | s3
  status         TEXT NOT NULL,                 -- pending | running | completed | failed | canceled
  total_assets   BIGINT NOT NULL DEFAULT 0,
  done_assets    BIGINT NOT NULL DEFAULT 0,
  failed_assets  BIGINT NOT NULL DEFAULT 0,
  total_bytes    BIGINT NOT NULL DEFAULT 0,
  copied_bytes   BIGINT NOT NULL DEFAULT 0,
  last_error     TEXT,
  created_by     BIGINT REFERENCES users(id) ON DELETE SET NULL,
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at    TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS storage_migration_jobs_status_idx
  ON storage_migration_jobs (status, created_at);

ALTER TABLE users
  ADD COLUMN IF NOT EXISTS avatar_asset_id BIGINT REFERENCES assets(id) ON DELETE SET NULL,
  ADD COLUMN IF NOT EXISTS avatar_asset_public_id UUID;
CREATE INDEX IF NOT EXISTS users_avatar_asset_idx ON users (avatar_asset_id);
CREATE INDEX IF NOT EXISTS users_avatar_public_id_idx ON users (avatar_asset_public_id);

-- Storage & avatar settings (idempotent defaults; zero disables a limit where documented).
INSERT INTO settings (key, value) VALUES
  ('storage.backend', '"local"'::jsonb),
  ('storage.s3.provider', '"generic"'::jsonb),
  ('storage.s3.endpoint', '""'::jsonb),
  ('storage.s3.bucket', '""'::jsonb),
  ('storage.s3.region', '""'::jsonb),
  ('storage.s3.prefix', '"assets"'::jsonb),
  ('storage.s3.addressing_style', '"path"'::jsonb),
  ('storage.s3.disable_bulk_delete', 'true'::jsonb),
  ('storage.max_total_bytes', '53687091200'::jsonb),
  ('storage.warn_percent', '80'::jsonb),
  ('storage.min_free_bytes', '1073741824'::jsonb),
  ('storage.trash_retention_days', '30'::jsonb),
  ('storage.unbound_ttl_hours', '24'::jsonb),
  ('storage.upload_rate_per_min', '30'::jsonb),
  ('storage.package_max_bytes', '268435456'::jsonb),
  ('site.avatar_upload_enabled', 'true'::jsonb),
  ('site.avatar_review_required', 'true'::jsonb),
  ('site.avatar_pending_ttl_days', '7'::jsonb),
  ('site.avatar_upload_rate_per_day', '5'::jsonb)
ON CONFLICT (key) DO NOTHING;
