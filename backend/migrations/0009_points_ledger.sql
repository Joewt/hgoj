-- HGOJ v3.6.0 migration: Dual-track points ledger, growth level, and anti-abuse controls

-- 1. Point ledger reason enum (extensible for v3.7.0 community / bounty / shop)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'point_reason') THEN
    CREATE TYPE point_reason AS ENUM (
      'problem_first_ac',
      'daily_first_ac',
      'contest_participation',
      'contest_medal',
      'historical_backfill',
      'admin_grant',
      'admin_spend',
      'admin_penalty',
      'plagiarism_clawback',
      'contest_dq_clawback'
    );
  END IF;
END $$;

-- 2. Dual-track balances on users
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS points_balance int NOT NULL DEFAULT 0 CHECK (points_balance >= 0),
  ADD COLUMN IF NOT EXISTS lifetime_points int NOT NULL DEFAULT 0 CHECK (lifetime_points >= 0);

-- 3. Contest points settlement marker
ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS points_granted_at timestamptz;

-- 4. Append-only idempotent point ledger
CREATE TABLE IF NOT EXISTS point_ledger (
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  delta_balance   int    NOT NULL,
  delta_lifetime  int    NOT NULL,
  balance_after   int    NOT NULL CHECK (balance_after >= 0),
  lifetime_after  int    NOT NULL CHECK (lifetime_after >= 0),
  reason          point_reason NOT NULL,
  ref_type        text,
  ref_id          bigint,
  idempotency_key text UNIQUE,
  operator_id     bigint REFERENCES users(id) ON DELETE SET NULL,
  note            text   NOT NULL DEFAULT '',
  created_at      timestamptz NOT NULL DEFAULT now(),
  CHECK (delta_balance <> 0 OR delta_lifetime <> 0)
);

CREATE INDEX IF NOT EXISTS point_ledger_user_created_idx
  ON point_ledger (user_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS point_ledger_user_reason_created_idx
  ON point_ledger (user_id, reason, created_at DESC);

CREATE INDEX IF NOT EXISTS point_ledger_created_idx
  ON point_ledger (created_at DESC, id DESC);

-- 5. Seed default site.points_config (idempotent)
INSERT INTO settings (key, value) VALUES
  ('site.points_config', '{}'::jsonb)
ON CONFLICT (key) DO NOTHING;
