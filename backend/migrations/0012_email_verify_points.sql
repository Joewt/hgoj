-- HGOJ v3.9.2 migration: Add email_verified point ledger reason
-- Note: Intentionally does NOT backfill or modify existing users' email / email_verified rows.

ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'email_verified';
