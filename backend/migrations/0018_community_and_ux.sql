-- HGOJ v3.18.0 migration: Problem solutions & point tipping, notifications, multi-samples, active sessions

-- 1. Extend point_reason enum for solution tipping
-- Note: Safe in PG12+ transaction as long as new enum values are not referenced in DML within this transaction.
ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'solution_tip_sent';
ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'solution_tip_received';

-- 2. Extend problems with solutions_locked and multi-samples JSONB
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS solutions_locked boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS samples jsonb NOT NULL DEFAULT '[]'::jsonb;

-- Idempotent backfill of legacy single sample into samples JSONB
UPDATE problems
SET samples = jsonb_build_array(
  jsonb_build_object(
    'input', sample_input,
    'output', sample_output,
    'explanation', ''
  )
)
WHERE samples = '[]'::jsonb
  AND (sample_input <> '' OR sample_output <> '');

-- 3. Problem solutions, likes, reports, and point tips
CREATE TABLE IF NOT EXISTS solutions (
  id                bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  problem_id        bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  author_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  language_id       smallint REFERENCES languages(id) ON DELETE SET NULL,
  title             text   NOT NULL CHECK (char_length(title) BETWEEN 4 AND 120),
  summary           text   NOT NULL DEFAULT '',
  content_md        text   NOT NULL,
  content_hash      text   NOT NULL,
  status            comment_status NOT NULL DEFAULT 'published',
  is_pinned         boolean NOT NULL DEFAULT false,
  is_featured       boolean NOT NULL DEFAULT false,
  like_count        int    NOT NULL DEFAULT 0 CHECK (like_count >= 0),
  report_count      int    NOT NULL DEFAULT 0 CHECK (report_count >= 0),
  tip_count         int    NOT NULL DEFAULT 0 CHECK (tip_count >= 0),
  tip_points_total  int    NOT NULL DEFAULT 0 CHECK (tip_points_total >= 0),
  client_ip         text   NOT NULL DEFAULT '',
  matched_rules     jsonb  NOT NULL DEFAULT '[]'::jsonb,
  moderated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  moderation_reason text   NOT NULL DEFAULT '',
  moderated_at      timestamptz,
  edited_at         timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS solutions_problem_rank_idx
  ON solutions (problem_id, is_pinned DESC, is_featured DESC, like_count DESC, created_at DESC)
  WHERE status = 'published';

CREATE INDEX IF NOT EXISTS solutions_problem_lang_idx
  ON solutions (problem_id, language_id, created_at DESC)
  WHERE status = 'published';

CREATE INDEX IF NOT EXISTS solutions_author_created_idx
  ON solutions (author_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solutions_status_created_idx
  ON solutions (status, created_at DESC);

CREATE TABLE IF NOT EXISTS solution_likes (
  solution_id bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  user_id     bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (solution_id, user_id)
);

CREATE TABLE IF NOT EXISTS solution_reports (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  solution_id  bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  reporter_id  bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  reason       comment_report_reason NOT NULL,
  detail       text   NOT NULL DEFAULT '',
  status       comment_report_status NOT NULL DEFAULT 'open',
  handled_by   bigint REFERENCES users(id) ON DELETE SET NULL,
  handled_note text   NOT NULL DEFAULT '',
  handled_at   timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now(),
  UNIQUE (solution_id, reporter_id)
);

CREATE INDEX IF NOT EXISTS solution_reports_status_idx
  ON solution_reports (status, created_at DESC);

CREATE INDEX IF NOT EXISTS solution_reports_solution_idx
  ON solution_reports (solution_id);

CREATE TABLE IF NOT EXISTS solution_tips (
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  solution_id     bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  tipper_id       bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  recipient_id    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  amount          int    NOT NULL CHECK (amount > 0),
  message         text   NOT NULL DEFAULT '',
  idempotency_key text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tipper_id, idempotency_key),
  CHECK (tipper_id <> recipient_id)
);

CREATE INDEX IF NOT EXISTS solution_tips_solution_idx
  ON solution_tips (solution_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solution_tips_tipper_created_idx
  ON solution_tips (tipper_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solution_tips_tipper_solution_idx
  ON solution_tips (tipper_id, solution_id);

INSERT INTO settings (key, value) VALUES
  ('site.solution_config', '{}'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- 4. Notifications center
CREATE TABLE IF NOT EXISTS notifications (
  id               bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id          bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind             text   NOT NULL,
  i18n_key         text   NOT NULL,
  payload          jsonb  NOT NULL DEFAULT '{}'::jsonb,
  actor_id         bigint REFERENCES users(id) ON DELETE SET NULL,
  actor_nickname   text   NOT NULL DEFAULT '',
  actor_avatar_url text,
  link_path        text,
  dedupe_key       text,
  is_read          boolean NOT NULL DEFAULT false,
  read_at          timestamptz,
  created_at       timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS notifications_user_read_created_idx
  ON notifications (user_id, is_read, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS notifications_user_kind_created_idx
  ON notifications (user_id, kind, created_at DESC, id DESC);

CREATE UNIQUE INDEX IF NOT EXISTS notifications_user_dedupe_uidx
  ON notifications (user_id, dedupe_key)
  WHERE dedupe_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS notifications_created_idx
  ON notifications (created_at);

-- 5. Active sessions metadata (two-step public_id backfill to avoid table rewrite lock)
ALTER TABLE sessions
  ADD COLUMN IF NOT EXISTS public_id    uuid,
  ADD COLUMN IF NOT EXISTS ip           text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS user_agent   text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS auth_method  text NOT NULL DEFAULT 'password',
  ADD COLUMN IF NOT EXISTS client_type  text NOT NULL DEFAULT 'web',
  ADD COLUMN IF NOT EXISTS device_label text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS last_seen_at timestamptz NOT NULL DEFAULT now();

UPDATE sessions SET public_id = gen_random_uuid() WHERE public_id IS NULL;
ALTER TABLE sessions ALTER COLUMN public_id SET DEFAULT gen_random_uuid();
ALTER TABLE sessions ALTER COLUMN public_id SET NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS sessions_public_id_uidx
  ON sessions (public_id);

CREATE INDEX IF NOT EXISTS sessions_user_active_idx
  ON sessions (user_id, last_seen_at DESC)
  WHERE user_id IS NOT NULL;
