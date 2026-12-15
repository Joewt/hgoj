use crate::models::{LanguageRow, SiteSettings};
use hgoj_domain::{AvatarProvider, CaptchaProvider, ThemeId};
use sqlx::PgPool;

pub async fn list_languages(
    pool: &PgPool,
    only_enabled: bool,
) -> Result<Vec<LanguageRow>, sqlx::Error> {
    sqlx::query_as::<_, LanguageRow>(
        r#"
        SELECT id, code, name, extension, enabled, sort_order
        FROM languages
        WHERE (NOT $1 OR enabled = true)
        ORDER BY sort_order ASC, id ASC
        "#,
    )
    .bind(only_enabled)
    .fetch_all(pool)
    .await
}

pub async fn get_language_by_id(
    pool: &PgPool,
    id: i16,
) -> Result<Option<LanguageRow>, sqlx::Error> {
    sqlx::query_as::<_, LanguageRow>(
        "SELECT id, code, name, extension, enabled, sort_order FROM languages WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn update_language(
    pool: &PgPool,
    id: i16,
    enabled: Option<bool>,
    sort_order: Option<i32>,
) -> Result<Option<LanguageRow>, sqlx::Error> {
    sqlx::query_as::<_, LanguageRow>(
        r#"
        UPDATE languages
        SET
            enabled = COALESCE($2, enabled),
            sort_order = COALESCE($3, sort_order)
        WHERE id = $1
        RETURNING id, code, name, extension, enabled, sort_order
        "#,
    )
    .bind(id)
    .bind(enabled)
    .bind(sort_order)
    .fetch_optional(pool)
    .await
}

/// Resolve effective `CaptchaProvider` from stored `site.captcha_provider` and legacy `site.captcha_enabled`.
///
/// Normal API updates keep `site.captcha_enabled == (site.captcha_provider != None)`.
/// When external/legacy scripts toggle `site.captcha_enabled` directly in SQL, this resolution
/// honors the SQL toggle seamlessly without losing the previously selected provider on re-enable.
pub fn resolve_captcha_provider(
    raw_provider: Option<CaptchaProvider>,
    raw_enabled: Option<bool>,
) -> CaptchaProvider {
    match (raw_provider, raw_enabled) {
        (_, Some(false)) => CaptchaProvider::None,
        (Some(CaptchaProvider::None), Some(true)) => CaptchaProvider::Image,
        (Some(provider), _) => provider,
        (None, Some(true)) | (None, None) => CaptchaProvider::Image,
    }
}

pub async fn get_site_settings(pool: &PgPool) -> Result<SiteSettings, sqlx::Error> {
    let rows: Vec<(String, serde_json::Value)> = sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(pool)
        .await?;

    let mut cfg = SiteSettings::default();
    let mut raw_captcha_enabled: Option<bool> = None;
    let mut raw_captcha_provider: Option<CaptchaProvider> = None;

    for (k, v) in rows {
        match k.as_str() {
            "site.name" => {
                if let Some(s) = v.as_str() {
                    cfg.name = s.to_string();
                }
            }
            "site.registration_enabled" => {
                if let Some(b) = v.as_bool() {
                    cfg.registration_enabled = b;
                }
            }
            "site.captcha_enabled" => {
                if let Some(b) = v.as_bool() {
                    raw_captcha_enabled = Some(b);
                }
            }
            "site.captcha_provider" => {
                if let Some(s) = v.as_str().and_then(CaptchaProvider::parse) {
                    raw_captcha_provider = Some(s);
                }
            }
            "site.email_verification_required" => {
                if let Some(b) = v.as_bool() {
                    cfg.email_verification_required = b;
                }
            }
            "site.ranklist_exclude_staff" => {
                if let Some(b) = v.as_bool() {
                    cfg.ranklist_exclude_staff = b;
                }
            }
            "site.avatar_provider" => {
                if let Some(p) = v.as_str().and_then(AvatarProvider::parse) {
                    cfg.avatar_provider = p;
                }
            }
            "site.passkey_enabled" => {
                if let Some(b) = v.as_bool() {
                    cfg.passkey_enabled = b;
                }
            }
            "site.default_theme" => {
                if let Some(t) = v.as_str().and_then(ThemeId::parse) {
                    cfg.default_theme = t;
                }
            }
            _ => {}
        }
    }

    let provider = resolve_captcha_provider(raw_captcha_provider, raw_captcha_enabled);
    cfg.captcha_provider = provider;
    cfg.captcha_enabled = provider.is_enabled();
    Ok(cfg)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_site_settings(
    pool: &PgPool,
    name: Option<&str>,
    registration_enabled: Option<bool>,
    captcha_provider: Option<CaptchaProvider>,
    email_verification_required: Option<bool>,
    ranklist_exclude_staff: Option<bool>,
    avatar_provider: Option<AvatarProvider>,
    passkey_enabled: Option<bool>,
    default_theme: Option<ThemeId>,
) -> Result<SiteSettings, sqlx::Error> {
    if let Some(p) = avatar_provider {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.avatar_provider', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(p.as_str()))
        .execute(pool)
        .await?;
    }
    if let Some(n) = name {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.name', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(n))
        .execute(pool)
        .await?;
    }
    if let Some(r) = registration_enabled {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.registration_enabled', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(r))
        .execute(pool)
        .await?;
    }
    if let Some(provider) = captcha_provider {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.captcha_provider', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(provider.as_str()))
        .execute(pool)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.captcha_enabled', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(provider.is_enabled()))
        .execute(pool)
        .await?;
    }
    if let Some(ev) = email_verification_required {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.email_verification_required', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(ev))
        .execute(pool)
        .await?;
    }
    if let Some(ex) = ranklist_exclude_staff {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.ranklist_exclude_staff', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(ex))
        .execute(pool)
        .await?;
    }
    if let Some(pk) = passkey_enabled {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.passkey_enabled', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(pk))
        .execute(pool)
        .await?;
    }
    if let Some(theme) = default_theme {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES ('site.default_theme', $1, now())
            ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
            "#,
        )
        .bind(serde_json::json!(theme.as_str()))
        .execute(pool)
        .await?;
    }
    get_site_settings(pool).await
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct StatsOverview {
    pub today_submissions: i64,
    pub today_accepted: i64,
    pub total_problems: i64,
    pub total_users: i64,
    pub total_submissions: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct DailySubmissionStat {
    pub date: String,
    pub total: i64,
    pub accepted: i64,
}

pub async fn get_stats_overview(pool: &PgPool) -> Result<StatsOverview, sqlx::Error> {
    let (today_submissions, today_accepted, total_submissions): (i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE queued_at >= date_trunc('day', now())),
            COUNT(*) FILTER (WHERE queued_at >= date_trunc('day', now()) AND result = 'accepted'),
            COUNT(*)
        FROM submissions
        WHERE virtual_round_id IS NULL
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (total_problems,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM problems WHERE is_visible = true")
            .fetch_one(pool)
            .await?;

    let (total_users,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;

    Ok(StatsOverview {
        today_submissions,
        today_accepted,
        total_problems,
        total_users,
        total_submissions,
    })
}

pub async fn get_submission_trend(
    pool: &PgPool,
    days: i32,
) -> Result<Vec<DailySubmissionStat>, sqlx::Error> {
    let clamped = days.clamp(1, 90);
    sqlx::query_as::<_, DailySubmissionStat>(
        r#"
        WITH dates AS (
            SELECT generate_series(
                current_date - ($1::int - 1),
                current_date,
                interval '1 day'
            )::date AS d
        )
        SELECT
            to_char(dates.d, 'YYYY-MM-DD') AS date,
            COUNT(s.id) AS total,
            COUNT(s.id) FILTER (WHERE s.result = 'accepted') AS accepted
        FROM dates
        LEFT JOIN submissions s ON s.queued_at::date = dates.d AND s.virtual_round_id IS NULL
        GROUP BY dates.d
        ORDER BY dates.d ASC
        "#,
    )
    .bind(clamped)
    .fetch_all(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_captcha_provider_normal_and_legacy_compat() {
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::None), Some(false)),
            CaptchaProvider::None
        );
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::Image), Some(true)),
            CaptchaProvider::Image
        );
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::Turnstile), Some(true)),
            CaptchaProvider::Turnstile
        );
        // Legacy SQL override disabling captcha temporarily
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::Image), Some(false)),
            CaptchaProvider::None
        );
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::Turnstile), Some(false)),
            CaptchaProvider::None
        );
        // Legacy SQL override re-enabling captcha when previously none
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::None), Some(true)),
            CaptchaProvider::Image
        );
        // Pre-0007 databases without site.captcha_provider
        assert_eq!(
            resolve_captcha_provider(None, Some(false)),
            CaptchaProvider::None
        );
        assert_eq!(
            resolve_captcha_provider(None, Some(true)),
            CaptchaProvider::Image
        );
        assert_eq!(resolve_captcha_provider(None, None), CaptchaProvider::Image);
        assert_eq!(
            resolve_captcha_provider(Some(CaptchaProvider::Turnstile), None),
            CaptchaProvider::Turnstile
        );
    }
}
