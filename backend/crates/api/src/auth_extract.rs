use crate::security::constant_time_eq;
use crate::state::AppState;
use axum::http::{header, HeaderMap, HeaderValue};
use chrono::{Duration, Utc};
use hgoj_db::models::{SessionRow, SiteSettings, UserRow};
use hgoj_db::sessions::{
    create_session, find_valid_session, touch_session_activity, SESSION_TTL_DAYS,
};
use hgoj_db::users::find_by_id;
use hgoj_domain::{AppError, SessionMeta};

pub const SESSION_COOKIE_NAME: &str = "hgoj_sid";

#[derive(Debug, Clone)]
pub struct SessionContext {
    pub session: Option<SessionRow>,
    pub user: Option<UserRow>,
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

pub fn build_session_cookie(session_id: &str, secure: bool) -> HeaderValue {
    let max_age = SESSION_TTL_DAYS * 86_400;
    let cookie = if secure {
        format!(
            "{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}; Secure",
            SESSION_COOKIE_NAME, session_id, max_age
        )
    } else {
        format!(
            "{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
            SESSION_COOKIE_NAME, session_id, max_age
        )
    };
    HeaderValue::from_str(&cookie).unwrap()
}

pub fn build_clear_cookie(secure: bool) -> HeaderValue {
    let cookie = if secure {
        format!(
            "{}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0; Secure",
            SESSION_COOKIE_NAME
        )
    } else {
        format!(
            "{}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
            SESSION_COOKIE_NAME
        )
    };
    HeaderValue::from_str(&cookie).unwrap()
}

pub async fn load_session_context(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<SessionContext, AppError> {
    let Some(sid) = extract_cookie(headers, SESSION_COOKIE_NAME) else {
        return Ok(SessionContext {
            session: None,
            user: None,
        });
    };

    let Some(session) = find_valid_session(&state.pool, &sid).await? else {
        return Ok(SessionContext {
            session: None,
            user: None,
        });
    };

    let user = if let Some(uid) = session.user_id {
        match find_by_id(&state.pool, uid).await? {
            Some(u) if u.is_active => Some(u),
            _ => None,
        }
    } else {
        None
    };

    if user.is_some() && Utc::now() - session.last_seen_at > Duration::minutes(5) {
        let pool = state.pool.clone();
        let sid_owned = session.id.clone();
        let ip_owned = client_ip(headers);
        tokio::spawn(async move {
            let _ = touch_session_activity(&pool, &sid_owned, Some(&ip_owned)).await;
        });
    }

    Ok(SessionContext {
        session: Some(session),
        user,
    })
}

/// Build session metadata (client IP, User-Agent, auth method, device label) from HTTP headers.
pub fn session_meta_from_headers(
    headers: &HeaderMap,
    auth_method: &str,
    force_desktop: bool,
) -> SessionMeta {
    let ip = client_ip(headers);
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    SessionMeta::from_request(Some(&ip), ua, auth_method, force_desktop)
}

/// Ensure the request has a valid session (creating an anonymous one if needed).
pub async fn ensure_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(SessionRow, Option<UserRow>, bool), AppError> {
    let ctx = load_session_context(state, headers).await?;
    if let Some(session) = ctx.session {
        return Ok((session, ctx.user, false));
    }
    let new_session = create_session(&state.pool, None).await?;
    Ok((new_session, None, true))
}

/// Validate CSRF header `X-CSRF-Token` (constant-time) and same-origin `Origin` header if present.
pub fn verify_csrf(headers: &HeaderMap, session: &SessionRow) -> Result<(), AppError> {
    // Origin check when sent by browsers
    if let (Some(origin), Some(host)) = (
        headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()),
        headers.get(header::HOST).and_then(|v| v.to_str().ok()),
    ) {
        let origin_host = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
            .unwrap_or(origin)
            .split('/')
            .next()
            .unwrap_or("");
        if !origin_host.eq_ignore_ascii_case(host) {
            return Err(AppError::forbidden("csrf_invalid", "非法跨域请求来源"));
        }
    }

    let provided = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if provided.is_empty() || !constant_time_eq(provided, &session.csrf_token) {
        return Err(AppError::forbidden(
            "csrf_invalid",
            "CSRF 校验失败，请刷新页面后重试",
        ));
    }

    Ok(())
}

/// Require an authenticated active user (and enforce `must_change_password` unless explicitly exempted).
pub fn require_user(
    ctx: &SessionContext,
    allow_must_change_password: bool,
) -> Result<(&SessionRow, &UserRow), AppError> {
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;

    if !user.is_active {
        return Err(AppError::forbidden("account_disabled", "账号已被禁用"));
    }
    if user.must_change_password && !allow_must_change_password {
        return Err(AppError::forbidden(
            "password_change_required",
            "请先修改初始或重置密码",
        ));
    }
    Ok((session, user))
}

pub fn require_admin(ctx: &SessionContext) -> Result<(&SessionRow, &UserRow), AppError> {
    let (session, user) = require_user(ctx, false)?;
    if !user.role.is_admin() {
        return Err(AppError::forbidden("forbidden", "仅管理员可执行此操作"));
    }
    Ok((session, user))
}

pub fn require_teacher_or_admin(ctx: &SessionContext) -> Result<(&SessionRow, &UserRow), AppError> {
    let (session, user) = require_user(ctx, false)?;
    if !user.role.is_teacher_or_admin() {
        return Err(AppError::forbidden(
            "forbidden",
            "仅教师或管理员可执行此操作",
        ));
    }
    Ok((session, user))
}

/// Enforce verified-email restriction for regular users when `site.email_verification_required` is enabled.
/// Teachers and Admins are always exempted.
pub fn require_verified_email(user: &UserRow, site: &SiteSettings) -> Result<(), AppError> {
    if site.email_verification_required && !user.email_verified && !user.role.is_teacher_or_admin()
    {
        return Err(AppError::forbidden(
            "email_verification_required",
            "请先在个人中心验证邮箱后再执行此操作",
        ));
    }
    Ok(())
}

pub fn client_ip(headers: &HeaderMap) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = xri.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "127.0.0.1".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use hgoj_domain::UserRole;

    fn sample_user(role: UserRole, email_verified: bool) -> UserRow {
        UserRow {
            id: 1,
            webauthn_user_id: uuid::Uuid::new_v4(),
            username: "tester".to_string(),
            email: "tester@hgoj.ac".to_string(),
            email_verified,
            email_verified_at: email_verified.then(Utc::now),
            password_hash: String::new(),
            nickname: "Tester".to_string(),
            school: None,
            role,
            is_active: true,
            must_change_password: false,
            rating: 1500,
            max_rating: 1500,
            rated_contest_count: 0,
            points_balance: 0,
            lifetime_points: 0,
            comment_muted_until: None,
            comment_mute_reason: String::new(),
            bio: None,
            avatar_asset_id: None,
            avatar_asset_public_id: None,
            created_at: Utc::now(),
            last_login_at: None,
        }
    }

    #[test]
    fn require_verified_email_respects_toggle_status_and_role() {
        let mut site = SiteSettings {
            email_verification_required: false,
            ..Default::default()
        };

        let unverified_user = sample_user(UserRole::User, false);
        assert!(require_verified_email(&unverified_user, &site).is_ok());

        site.email_verification_required = true;
        let err = require_verified_email(&unverified_user, &site).unwrap_err();
        match err {
            AppError::Forbidden { code, .. } => assert_eq!(code, "email_verification_required"),
            other => panic!("unexpected error: {other:?}"),
        }

        let verified_user = sample_user(UserRole::User, true);
        assert!(require_verified_email(&verified_user, &site).is_ok());

        let unverified_teacher = sample_user(UserRole::Teacher, false);
        assert!(require_verified_email(&unverified_teacher, &site).is_ok());

        let unverified_admin = sample_user(UserRole::Admin, false);
        assert!(require_verified_email(&unverified_admin, &site).is_ok());
    }

    fn sample_session() -> SessionRow {
        let now = Utc::now();
        SessionRow {
            id: "sid-123".into(),
            public_id: uuid::Uuid::new_v4(),
            user_id: Some(1),
            csrf_token: "csrf-secret-token".into(),
            data: serde_json::json!({}).into(),
            ip: "127.0.0.1".into(),
            user_agent: "TestAgent".into(),
            auth_method: "password".into(),
            client_type: "web".into(),
            device_label: "Web Browser".into(),
            last_seen_at: now,
            created_at: now,
            expires_at: now + chrono::Duration::days(7),
        }
    }

    #[test]
    fn cookie_extract_and_builders() {
        let mut headers = HeaderMap::new();
        assert_eq!(extract_cookie(&headers, SESSION_COOKIE_NAME), None);

        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=bar; hgoj_sid=abc-123; theme=dark"),
        );
        assert_eq!(
            extract_cookie(&headers, SESSION_COOKIE_NAME).as_deref(),
            Some("abc-123")
        );
        assert_eq!(extract_cookie(&headers, "missing"), None);

        let c_plain = build_session_cookie("sid1", false)
            .to_str()
            .unwrap()
            .to_string();
        assert!(c_plain.contains("hgoj_sid=sid1"));
        assert!(c_plain.contains("HttpOnly"));
        assert!(!c_plain.contains("Secure"));

        let c_sec = build_session_cookie("sid1", true)
            .to_str()
            .unwrap()
            .to_string();
        assert!(c_sec.contains("Secure"));

        let clear_plain = build_clear_cookie(false).to_str().unwrap().to_string();
        assert!(clear_plain.contains("Max-Age=0"));
        assert!(!clear_plain.contains("Secure"));
        assert!(build_clear_cookie(true)
            .to_str()
            .unwrap()
            .contains("Secure"));
    }

    #[test]
    fn verify_csrf_validates_token_and_origin() {
        let sess = sample_session();
        let mut headers = HeaderMap::new();

        // Missing token rejected
        assert_eq!(
            verify_csrf(&headers, &sess)
                .unwrap_err()
                .status_and_envelope()
                .0,
            403
        );

        // Wrong token rejected
        headers.insert("x-csrf-token", HeaderValue::from_static("wrong"));
        assert_eq!(
            verify_csrf(&headers, &sess)
                .unwrap_err()
                .status_and_envelope()
                .0,
            403
        );

        // Correct token without Origin succeeds
        headers.insert(
            "x-csrf-token",
            HeaderValue::from_static("csrf-secret-token"),
        );
        assert!(verify_csrf(&headers, &sess).is_ok());

        // Matching Origin + Host (case-insensitive) succeeds
        headers.insert(header::HOST, HeaderValue::from_static("oj.hgoj.ac:8080"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://OJ.HGOJ.AC:8080"),
        );
        assert!(verify_csrf(&headers, &sess).is_ok());

        // Cross-origin rejected even with valid CSRF token
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example.com"),
        );
        assert_eq!(
            verify_csrf(&headers, &sess)
                .unwrap_err()
                .status_and_envelope()
                .0,
            403
        );
    }

    #[test]
    fn role_and_user_guards_enforce_rbac_active_and_password_change() {
        let empty = SessionContext {
            session: None,
            user: None,
        };
        assert_eq!(
            require_user(&empty, false)
                .unwrap_err()
                .status_and_envelope()
                .0,
            401
        );

        let anon = SessionContext {
            session: Some(sample_session()),
            user: None,
        };
        assert_eq!(
            require_user(&anon, false)
                .unwrap_err()
                .status_and_envelope()
                .0,
            401
        );

        let mut disabled_user = sample_user(UserRole::User, true);
        disabled_user.is_active = false;
        let disabled_ctx = SessionContext {
            session: Some(sample_session()),
            user: Some(disabled_user),
        };
        assert_eq!(
            require_user(&disabled_ctx, true)
                .unwrap_err()
                .status_and_envelope()
                .1
                .error
                .code,
            "account_disabled"
        );

        let mut must_chg = sample_user(UserRole::User, true);
        must_chg.must_change_password = true;
        let must_chg_ctx = SessionContext {
            session: Some(sample_session()),
            user: Some(must_chg),
        };
        assert_eq!(
            require_user(&must_chg_ctx, false)
                .unwrap_err()
                .status_and_envelope()
                .1
                .error
                .code,
            "password_change_required"
        );
        assert!(require_user(&must_chg_ctx, true).is_ok());

        let user_ctx = SessionContext {
            session: Some(sample_session()),
            user: Some(sample_user(UserRole::User, true)),
        };
        assert!(require_user(&user_ctx, false).is_ok());
        assert!(require_teacher_or_admin(&user_ctx).is_err());
        assert!(require_admin(&user_ctx).is_err());

        let teacher_ctx = SessionContext {
            session: Some(sample_session()),
            user: Some(sample_user(UserRole::Teacher, true)),
        };
        assert!(require_teacher_or_admin(&teacher_ctx).is_ok());
        assert!(require_admin(&teacher_ctx).is_err());

        let admin_ctx = SessionContext {
            session: Some(sample_session()),
            user: Some(sample_user(UserRole::Admin, true)),
        };
        assert!(require_teacher_or_admin(&admin_ctx).is_ok());
        assert!(require_admin(&admin_ctx).is_ok());
    }

    #[test]
    fn client_ip_prefers_forwarded_headers_and_falls_back() {
        let mut h = HeaderMap::new();
        assert_eq!(client_ip(&h), "127.0.0.1");

        h.insert("x-real-ip", HeaderValue::from_static("10.0.0.2"));
        assert_eq!(client_ip(&h), "10.0.0.2");

        h.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.5, 10.0.0.1"),
        );
        assert_eq!(client_ip(&h), "203.0.113.5");
    }
}
