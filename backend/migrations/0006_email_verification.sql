-- HGOJ v3.3.0 migration: Email verification status & masked send audit logs

-- 1. Add email verification columns to users
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS email_verified BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN IF NOT EXISTS email_verified_at TIMESTAMPTZ;

-- 2. Backfill existing users as verified so upgrades do not block legacy accounts
UPDATE users
SET email_verified = true,
    email_verified_at = COALESCE(email_verified_at, created_at)
WHERE email_verified = false
  AND email_verified_at IS NULL;

-- 3. Default site setting (disabled by default to keep local dev & E2E compatible)
INSERT INTO settings (key, value)
VALUES ('site.email_verification_required', 'false'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- 4. Masked email delivery audit logs (never store plaintext OTP codes)
CREATE TABLE IF NOT EXISTS email_send_logs (
    id              BIGSERIAL PRIMARY KEY,
    email_masked    TEXT NOT NULL,
    email_domain    TEXT NOT NULL,
    purpose         TEXT NOT NULL,
    provider_id     TEXT NOT NULL,
    provider_kind   TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('sent', 'failed')),
    provider_msg_id TEXT,
    error_message   TEXT,
    client_ip       INET,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS email_send_logs_created_at_idx
    ON email_send_logs (created_at DESC);

CREATE INDEX IF NOT EXISTS email_send_logs_status_provider_idx
    ON email_send_logs (status, provider_id, created_at DESC);
