-- HGOJ v3.20.0 migration: site-wide default visual theme.
-- Idempotent: existing installations keep their row untouched on re-run.
INSERT INTO settings (key, value)
VALUES ('site.default_theme', '"classic"')
ON CONFLICT (key) DO NOTHING;
