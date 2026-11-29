-- HGOJ v2.3 migration: Decoupled WebSocket Judge Control Plane, Redis Multi-Replica Support, and Judge Monitoring

-- 1. Judge node status enum
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'judge_node_status') THEN
    CREATE TYPE judge_node_status AS ENUM ('online', 'draining', 'offline');
  END IF;
END $$;

-- 2. Dynamic judge access tokens (stored as SHA256 hash)
CREATE TABLE IF NOT EXISTS judge_tokens (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  name         text NOT NULL,
  token_prefix text NOT NULL,
  token_hash   text NOT NULL UNIQUE,
  created_by   bigint REFERENCES users(id) ON DELETE SET NULL,
  is_active    boolean NOT NULL DEFAULT true,
  last_used_at timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS judge_tokens_active_idx ON judge_tokens (is_active) WHERE is_active = true;

-- 3. Persistent judge node registry (low-frequency durable state; live telemetry lives in Redis)
CREATE TABLE IF NOT EXISTS judge_nodes (
  node_id             text PRIMARY KEY,
  display_name        text NOT NULL,
  hostname            text NOT NULL DEFAULT '',
  ip                  inet,
  version             text NOT NULL DEFAULT '',
  api_instance_id     text,
  status              judge_node_status NOT NULL DEFAULT 'offline',
  admin_draining      boolean NOT NULL DEFAULT false,
  max_concurrency     int NOT NULL DEFAULT 1,
  supported_languages smallint[] NOT NULL DEFAULT '{}',
  total_completed     bigint NOT NULL DEFAULT 0,
  total_failed        bigint NOT NULL DEFAULT 0,
  connected_at        timestamptz,
  last_seen_at        timestamptz,
  updated_at          timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS judge_nodes_status_idx ON judge_nodes (status, last_seen_at);

-- 4. Problem testdata deterministic SHA256 for HTTP cache validation & affinity scheduling
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS testdata_sha256 text;

-- 5. Fencing token & owning API replica on submissions
ALTER TABLE submissions
  ADD COLUMN IF NOT EXISTS dispatch_token text,
  ADD COLUMN IF NOT EXISTS api_instance_id text;
CREATE INDEX IF NOT EXISTS submissions_judging_api_idx
  ON submissions (api_instance_id, judge_started_at)
  WHERE status = 'judging';

-- 6. Fencing token, owning API replica & retry counter on custom_runs
ALTER TABLE custom_runs
  ADD COLUMN IF NOT EXISTS dispatch_token text,
  ADD COLUMN IF NOT EXISTS api_instance_id text,
  ADD COLUMN IF NOT EXISTS judge_attempts int NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS custom_runs_judging_idx
  ON custom_runs (started_at)
  WHERE status = 'judging';
