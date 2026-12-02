-- HGOJ v3.10.0 migration: WebAuthn / Passkey credentials & site toggle

-- 1. Stable opaque WebAuthn user handle per user (never expose username/email as handle)
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS webauthn_user_id UUID;

UPDATE users
SET webauthn_user_id = gen_random_uuid()
WHERE webauthn_user_id IS NULL;

ALTER TABLE users
    ALTER COLUMN webauthn_user_id SET DEFAULT gen_random_uuid(),
    ALTER COLUMN webauthn_user_id SET NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS users_webauthn_user_id_uidx
    ON users (webauthn_user_id);

-- 2. User Passkeys table
CREATE TABLE IF NOT EXISTS user_passkeys (
    id              BIGSERIAL PRIMARY KEY,
    user_id         BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    credential_id   TEXT NOT NULL UNIQUE,
    passkey_json    JSONB NOT NULL,
    name            VARCHAR(64) NOT NULL,
    aaguid          VARCHAR(36),
    provider_name   VARCHAR(64) NOT NULL DEFAULT '',
    backup_eligible BOOLEAN NOT NULL DEFAULT false,
    backup_state    BOOLEAN NOT NULL DEFAULT false,
    transports      TEXT[] NOT NULL DEFAULT '{}',
    device_os       VARCHAR(32) NOT NULL DEFAULT '',
    device_browser  VARCHAR(32) NOT NULL DEFAULT '',
    created_ip      INET,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at    TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS user_passkeys_user_id_created_idx
    ON user_passkeys (user_id, created_at DESC);

-- 3. Default site toggle (only takes effect when WEBAUTHN_RP_ID & WEBAUTHN_RP_ORIGINS are configured)
INSERT INTO settings (key, value)
VALUES ('site.passkey_enabled', 'true'::jsonb)
ON CONFLICT (key) DO NOTHING;
