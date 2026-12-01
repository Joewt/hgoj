-- HGOJ v3.7.0 migration: Community comments, reports, sensitive words, user mutes, and anti-abuse controls

-- 1. Enums
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'comment_target_type') THEN
    CREATE TYPE comment_target_type AS ENUM ('problem', 'contest');
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'comment_status') THEN
    CREATE TYPE comment_status AS ENUM (
      'published',
      'pending_review',
      'hidden_by_reports',
      'deleted_by_author',
      'deleted_by_admin'
    );
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'comment_report_reason') THEN
    CREATE TYPE comment_report_reason AS ENUM (
      'spam',
      'abuse',
      'illegal',
      'spoiler',
      'off_topic',
      'other'
    );
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'comment_report_status') THEN
    CREATE TYPE comment_report_status AS ENUM ('open', 'resolved', 'dismissed');
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'sensitive_word_action') THEN
    CREATE TYPE sensitive_word_action AS ENUM ('block', 'review', 'mask');
  END IF;
END $$;

-- 2. Extend users, problems, contests
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS comment_muted_until timestamptz,
  ADD COLUMN IF NOT EXISTS comment_mute_reason text NOT NULL DEFAULT '';

ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS comments_locked boolean NOT NULL DEFAULT false;

ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS comments_locked boolean NOT NULL DEFAULT false;

-- 3. Polymorphic two-level comments table
CREATE TABLE IF NOT EXISTS comments (
  id                bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  target_type       comment_target_type NOT NULL,
  target_id         bigint NOT NULL,
  root_id           bigint REFERENCES comments(id) ON DELETE CASCADE,
  parent_id         bigint REFERENCES comments(id) ON DELETE SET NULL,
  reply_to_user_id  bigint REFERENCES users(id) ON DELETE SET NULL,
  author_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  content_md        text   NOT NULL,
  content_hash      text   NOT NULL,
  contains_spoiler  boolean NOT NULL DEFAULT false,
  is_pinned         boolean NOT NULL DEFAULT false,
  status            comment_status NOT NULL DEFAULT 'published',
  like_count        int    NOT NULL DEFAULT 0 CHECK (like_count >= 0),
  reply_count       int    NOT NULL DEFAULT 0 CHECK (reply_count >= 0),
  report_count      int    NOT NULL DEFAULT 0 CHECK (report_count >= 0),
  client_ip         text   NOT NULL DEFAULT '',
  matched_rules     jsonb  NOT NULL DEFAULT '[]'::jsonb,
  moderated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  moderation_reason text   NOT NULL DEFAULT '',
  moderated_at      timestamptz,
  edited_at         timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS comments_target_root_idx
  ON comments (target_type, target_id, is_pinned DESC, created_at DESC)
  WHERE root_id IS NULL;

CREATE INDEX IF NOT EXISTS comments_root_created_idx
  ON comments (root_id, created_at ASC)
  WHERE root_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS comments_status_created_idx
  ON comments (status, created_at DESC);

CREATE INDEX IF NOT EXISTS comments_author_created_idx
  ON comments (author_id, created_at DESC);

CREATE INDEX IF NOT EXISTS comments_hash_created_idx
  ON comments (content_hash, created_at DESC);

CREATE INDEX IF NOT EXISTS comments_ip_created_idx
  ON comments (client_ip, created_at DESC);

-- 4. Idempotent comment likes
CREATE TABLE IF NOT EXISTS comment_likes (
  comment_id bigint NOT NULL REFERENCES comments(id) ON DELETE CASCADE,
  user_id    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (comment_id, user_id)
);

-- 5. Comment reports
CREATE TABLE IF NOT EXISTS comment_reports (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  comment_id   bigint NOT NULL REFERENCES comments(id) ON DELETE CASCADE,
  reporter_id  bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  reason       comment_report_reason NOT NULL,
  detail       text   NOT NULL DEFAULT '',
  status       comment_report_status NOT NULL DEFAULT 'open',
  handled_by   bigint REFERENCES users(id) ON DELETE SET NULL,
  handled_note text   NOT NULL DEFAULT '',
  handled_at   timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now(),
  UNIQUE (comment_id, reporter_id)
);

CREATE INDEX IF NOT EXISTS comment_reports_status_created_idx
  ON comment_reports (status, created_at DESC);

CREATE INDEX IF NOT EXISTS comment_reports_comment_idx
  ON comment_reports (comment_id);

-- 6. Sensitive words dictionary (hot-managed by Admin)
CREATE TABLE IF NOT EXISTS sensitive_words (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  word        text NOT NULL,
  normalized  text NOT NULL,
  action      sensitive_word_action NOT NULL DEFAULT 'block',
  category    text NOT NULL DEFAULT 'general',
  is_enabled  boolean NOT NULL DEFAULT true,
  created_by  bigint REFERENCES users(id) ON DELETE SET NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (normalized)
);

-- 7. Seed default site.comment_config (idempotent)
INSERT INTO settings (key, value) VALUES
  ('site.comment_config', '{}'::jsonb)
ON CONFLICT (key) DO NOTHING;
