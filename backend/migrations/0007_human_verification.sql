-- HGOJ v3.4.0 migration: Mutually exclusive human verification provider (none | image | turnstile)

-- Derive initial site.captcha_provider from existing site.captcha_enabled for seamless upgrade.
-- Existing scripts that toggle site.captcha_enabled remain compatible via backend resolution logic.
INSERT INTO settings (key, value)
SELECT
    'site.captcha_provider',
    CASE
        WHEN COALESCE((SELECT value::text FROM settings WHERE key = 'site.captcha_enabled'), 'true') = 'false'
            THEN '"none"'::jsonb
        ELSE '"image"'::jsonb
    END
ON CONFLICT (key) DO NOTHING;
