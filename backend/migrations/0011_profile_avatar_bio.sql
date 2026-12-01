-- HGOJ v3.9.0 migration: profile bio, avatar provider, activity heatmap index

-- 1. Personal bio shown on the public user home page (<= 160 chars, validated in API).
ALTER TABLE users ADD COLUMN IF NOT EXISTS bio varchar(160);

-- 2. Email-hash avatar provider: cravatar (default, reachable in mainland China) | gravatar | none.
INSERT INTO settings (key, value)
VALUES ('site.avatar_provider', '"cravatar"'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- 3. Per-user activity heatmap aggregates submissions by (user_id, queued_at) range.
CREATE INDEX IF NOT EXISTS submissions_user_queued_idx
  ON submissions (user_id, queued_at);
