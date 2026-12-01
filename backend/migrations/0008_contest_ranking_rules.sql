-- HGOJ v3.5.0 migration: Configurable contest ranking rules, LeetCode mode,
-- per-problem weights & balloon colors, manual unfreeze, starred/DQ participants,
-- global practice ranklist indexes, and contest Rating system.

-- 1. Extend scoring_rule enum with 'leetcode' (PostgreSQL 12+ supports transactional ADD VALUE)
ALTER TYPE scoring_rule ADD VALUE IF NOT EXISTS 'leetcode';

-- 2. Extend contests with structured rule_config JSONB, manual unfreeze & rating metadata
ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS rule_config jsonb NOT NULL DEFAULT '{}'::jsonb,
  ADD COLUMN IF NOT EXISTS unfrozen_at timestamptz,
  ADD COLUMN IF NOT EXISTS is_rated boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS rating_calculated_at timestamptz;

-- 3. Extend contest_problems with per-problem score weight and optional balloon color
ALTER TABLE contest_problems
  ADD COLUMN IF NOT EXISTS score int NOT NULL DEFAULT 100
    CHECK (score >= 0 AND score <= 10000),
  ADD COLUMN IF NOT EXISTS balloon_color text
    CHECK (balloon_color IS NULL OR balloon_color ~ '^#[0-9A-Fa-f]{6}$');

-- 4. Optional participant override table (starred / disqualified)
-- Normal contestants do NOT need a row here; only overrides are stored.
CREATE TABLE IF NOT EXISTS contest_participants (
  contest_id      bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  user_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  is_starred      boolean NOT NULL DEFAULT false,
  is_disqualified boolean NOT NULL DEFAULT false,
  remark          text NOT NULL DEFAULT '',
  updated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  updated_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (contest_id, user_id)
);
CREATE INDEX IF NOT EXISTS contest_participants_contest_idx
  ON contest_participants (contest_id);

-- 5. Global Contest Rating columns on users & per-contest rating history
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS rating int NOT NULL DEFAULT 1500,
  ADD COLUMN IF NOT EXISTS max_rating int NOT NULL DEFAULT 1500,
  ADD COLUMN IF NOT EXISTS rated_contest_count int NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS users_rating_rank_idx
  ON users (rating DESC, rated_contest_count DESC, id ASC)
  WHERE is_active = true AND rated_contest_count > 0;

CREATE TABLE IF NOT EXISTS user_rating_history (
  contest_id    bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  user_id       bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  rank          int    NOT NULL,
  old_rating    int    NOT NULL,
  new_rating    int    NOT NULL,
  delta         int    NOT NULL,
  calculated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (contest_id, user_id)
);
CREATE INDEX IF NOT EXISTS user_rating_history_user_idx
  ON user_rating_history (user_id, calculated_at DESC, contest_id DESC);

-- 6. Composite indexes accelerating contest scoreboard & global practice ranklist
CREATE INDEX IF NOT EXISTS submissions_contest_scoreboard_idx
  ON submissions (contest_id, queued_at ASC, id ASC)
  WHERE contest_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS user_problem_status_solved_first_ac_idx
  ON user_problem_status (first_ac_at DESC, user_id)
  WHERE status = 'solved' AND first_ac_at IS NOT NULL;

-- 7. Site setting for global ranklist staff filtering (default false for compatibility)
INSERT INTO settings (key, value) VALUES
  ('site.ranklist_exclude_staff', 'false'::jsonb)
ON CONFLICT (key) DO NOTHING;
