use crate::security::constant_time_eq;
use crate::state::AppState;
use axum::http::{header, HeaderMap, HeaderValue};
use hgoj_db::models::{SessionRow, UserRow};
use hgoj_db::sessions::{create_session, find_valid_session, SESSION_TTL_DAYS};
use hgoj_db::users::find_by_id;
use hgoj_domain::AppError;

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

    Ok(SessionContext {
        session: Some(session),
        user,
    })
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
pub fn require_user<'a>(
    ctx: &'a SessionContext,
    allow_must_change_password: bool,
) -> Result<(&'a SessionRow, &'a UserRow), AppError> {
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

pub fn require_admin<'a>(
    ctx: &'a SessionContext,
) -> Result<(&'a SessionRow, &'a UserRow), AppError> {
    let (session, user) = require_user(ctx, false)?;
    if !user.role.is_admin() {
        return Err(AppError::forbidden("forbidden", "仅管理员可执行此操作"));
    }
    Ok((session, user))
}

pub fn require_teacher_or_admin<'a>(
    ctx: &'a SessionContext,
) -> Result<(&'a SessionRow, &'a UserRow), AppError> {
    let (session, user) = require_user(ctx, false)?;
    if !user.role.is_teacher_or_admin() {
        return Err(AppError::forbidden(
            "forbidden",
            "仅教师或管理员可执行此操作",
        ));
    }
    Ok((session, user))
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
