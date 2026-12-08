-- HGOJ v3.15.0: System-browser device authorization flow for desktop clients
-- Enables full compatibility with Cloudflare Turnstile and Passkeys (WebAuthn)
-- without exposing credentials to embedded loopback WebViews.

CREATE TABLE IF NOT EXISTS device_auth_requests (
    id               BIGSERIAL PRIMARY KEY,
    device_code_hash CHAR(64) NOT NULL UNIQUE,
    user_code        VARCHAR(16) NOT NULL UNIQUE,
    status           VARCHAR(16) NOT NULL DEFAULT 'pending',
    user_id          BIGINT REFERENCES users(id) ON DELETE CASCADE,
    client_name      VARCHAR(128) NOT NULL DEFAULT 'HGOJ Desktop',
    ip_address       VARCHAR(64) NOT NULL DEFAULT '',
    expires_at       TIMESTAMPTZ NOT NULL,
    approved_at      TIMESTAMPTZ,
    consumed_at      TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_device_auth_status
        CHECK (status IN ('pending', 'approved', 'consumed', 'expired'))
);

CREATE INDEX IF NOT EXISTS idx_device_auth_expires_at
    ON device_auth_requests (expires_at)
    WHERE status IN ('pending', 'approved');
