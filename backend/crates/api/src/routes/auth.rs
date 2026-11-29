use crate::auth_extract::{
    build_clear_cookie, build_session_cookie, client_ip, ensure_session, load_session_context,
    require_user, verify_csrf,
};
use crate::error::ApiResult;
use crate::security::{
    generate_captcha_png, hash_password, validate_password_strength, verify_password,
};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Duration as ChronoDuration, Utc};
use hgoj_db::models::{LanguageRow, SiteSettings, UserRow};
use hgoj_db::sessions::{
    consume_captcha, delete_all_user_sessions, delete_session, rotate_session_for_user,
    save_captcha, StoredCaptcha,
};
use hgoj_db::settings::{get_site_settings, list_languages};
use hgoj_db::users::{
    create_user, find_by_login, touch_last_login, update_password, CreateUserInput,
};
use hgoj_domain::{AppError, UserRole};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub database: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserInfo {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub must_change_password: bool,
}

impl From<&UserRow> for UserInfo {
    fn from(u: &UserRow) -> Self {
        Self {
            id: u.id,
            username: u.username.clone(),
            email: u.email.clone(),
            nickname: u.nickname.clone(),
            school: u.school.clone(),
            role: u.role,
            must_change_password: u.must_change_password,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthMeResponse {
    pub user: Option<UserInfo>,
    pub csrf_token: String,
    pub site: SiteSettings,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CaptchaResponse {
    pub captcha_id: String,
    pub png_base64: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub nickname: String,
    pub school: Option<String>,
    pub captcha_id: Option<String>,
    pub captcha_code: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    /// Username or email
    pub identifier: String,
    pub password: String,
    pub captcha_id: Option<String>,
    pub captcha_code: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "System",
    responses((status = 200, body = HealthResponse))
)]
pub async fn health(State(state): State<AppState>) -> ApiResult<Json<HealthResponse>> {
    sqlx::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(HealthResponse {
        status: "ok".into(),
        database: "ok".into(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/site",
    tag = "System",
    responses((status = 200, body = SiteSettings))
)]
pub async fn get_site(State(state): State<AppState>) -> ApiResult<Json<SiteSettings>> {
    let site = get_site_settings(&state.pool).await?;
    Ok(Json(site))
}

#[utoipa::path(
    get,
    path = "/api/v1/languages",
    tag = "System",
    responses((status = 200, body = [LanguageRow]))
)]
pub async fn get_languages(State(state): State<AppState>) -> ApiResult<Json<Vec<LanguageRow>>> {
    let langs = list_languages(&state.pool, true).await?;
    Ok(Json(langs))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    responses((status = 200, body = AuthMeResponse))
)]
pub async fn auth_me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let (session, user, created) = ensure_session(&state, &headers).await?;
    let site = get_site_settings(&state.pool).await?;

    let body = AuthMeResponse {
        user: user.as_ref().map(UserInfo::from),
        csrf_token: session.csrf_token.clone(),
        site,
    };

    let mut resp = Json(body).into_response();
    if created {
        resp.headers_mut().insert(
            header::SET_COOKIE,
            build_session_cookie(&session.id, state.cookie_secure),
        );
    }
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/captcha",
    tag = "Auth",
    responses((status = 200, body = CaptchaResponse))
)]
pub async fn create_captcha(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(&format!("captcha:{}", ip), 20, Duration::from_secs(60))
        .await?;

    let (session, _user, created) = ensure_session(&state, &headers).await?;
    let (answer, png_base64) = generate_captcha_png()?;

    let mut id_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut id_bytes);
    let captcha_id = hex::encode(id_bytes);

    let stored = StoredCaptcha {
        captcha_id: captcha_id.clone(),
        answer,
        expires_at: Utc::now() + ChronoDuration::minutes(5),
    };
    save_captcha(&state.pool, &session.id, &stored).await?;

    let mut resp = Json(CaptchaResponse {
        captcha_id,
        png_base64,
    })
    .into_response();
    if created {
        resp.headers_mut().insert(
            header::SET_COOKIE,
            build_session_cookie(&session.id, state.cookie_secure),
        );
    }
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "Auth",
    request_body = RegisterRequest,
    responses((status = 201, body = AuthMeResponse))
)]
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<Response> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(&format!("register:{}", ip), 5, Duration::from_secs(60))
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let site = get_site_settings(&state.pool).await?;
    if !site.registration_enabled {
        return Err(AppError::forbidden("forbidden", "当前站点未开放注册").into());
    }

    if site.captcha_enabled {
        verify_captcha(
            &state,
            &session.id,
            req.captcha_id.as_deref(),
            req.captcha_code.as_deref(),
        )
        .await?;
    }

    let username = req.username.trim();
    let email = req.email.trim();
    let nickname = req.nickname.trim();
    if username.len() < 3
        || username.len() > 32
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            AppError::validation("用户名需为 3-32 位字母、数字、下划线或连字符", None).into(),
        );
    }
    if !email.contains('@') || email.len() > 128 {
        return Err(AppError::validation("邮箱格式不正确", None).into());
    }
    if nickname.is_empty() || nickname.chars().count() > 64 {
        return Err(AppError::validation("昵称不能为空且不超过 64 字符", None).into());
    }
    validate_password_strength(&req.password)?;

    let password_hash = hash_password(&req.password)?;
    let user = create_user(
        &state.pool,
        CreateUserInput {
            username,
            email,
            password_hash: &password_hash,
            nickname,
            school: req
                .school
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            role: UserRole::User,
        },
    )
    .await?;

    let new_session = rotate_session_for_user(&state.pool, Some(&session.id), user.id).await?;
    let body = AuthMeResponse {
        user: Some(UserInfo::from(&user)),
        csrf_token: new_session.csrf_token.clone(),
        site,
    };

    let mut resp = (StatusCode::CREATED, Json(body)).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        build_session_cookie(&new_session.id, state.cookie_secure),
    );
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses((status = 200, body = AuthMeResponse))
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Response> {
    let ip = client_ip(&headers);
    let identifier = req.identifier.trim();
    state
        .rate_limiter
        .check(
            &format!("login:{}:{}", ip, identifier.to_lowercase()),
            5,
            Duration::from_secs(60),
        )
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let site = get_site_settings(&state.pool).await?;
    if site.captcha_enabled {
        verify_captcha(
            &state,
            &session.id,
            req.captcha_id.as_deref(),
            req.captcha_code.as_deref(),
        )
        .await?;
    }

    let user = find_by_login(&state.pool, identifier)
        .await?
        .ok_or_else(|| AppError::Unauthorized {
            code: "invalid_credentials",
            message: "用户名/邮箱或密码错误".into(),
        })?;

    if !verify_password(&req.password, &user.password_hash) {
        return Err(AppError::Unauthorized {
            code: "invalid_credentials",
            message: "用户名/邮箱或密码错误".into(),
        }
        .into());
    }

    if !user.is_active {
        return Err(AppError::forbidden("account_disabled", "账号已被禁用").into());
    }

    touch_last_login(&state.pool, user.id).await?;
    let new_session = rotate_session_for_user(&state.pool, Some(&session.id), user.id).await?;

    let body = AuthMeResponse {
        user: Some(UserInfo::from(&user)),
        csrf_token: new_session.csrf_token.clone(),
        site,
    };

    let mut resp = Json(body).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        build_session_cookie(&new_session.id, state.cookie_secure),
    );
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    responses((status = 204))
)]
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;
    delete_session(&state.pool, &session.id).await?;

    let mut resp = StatusCode::NO_CONTENT.into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, build_clear_cookie(state.cookie_secure));
    Ok(resp)
}

#[utoipa::path(
    patch,
    path = "/api/v1/auth/password",
    tag = "Auth",
    request_body = ChangePasswordRequest,
    responses((status = 200, body = AuthMeResponse))
)]
pub async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    if !verify_password(&req.old_password, &user.password_hash) {
        return Err(AppError::bad_request("invalid_credentials", "原密码不正确").into());
    }
    validate_password_strength(&req.new_password)?;

    let new_hash = hash_password(&req.new_password)?;
    update_password(&state.pool, user.id, &new_hash, false).await?;

    // Revoke all old sessions and issue a fresh session
    delete_all_user_sessions(&state.pool, user.id).await?;
    let new_session = rotate_session_for_user(&state.pool, None, user.id).await?;
    let site = get_site_settings(&state.pool).await?;

    let mut updated_user = user.clone();
    updated_user.must_change_password = false;

    let body = AuthMeResponse {
        user: Some(UserInfo::from(&updated_user)),
        csrf_token: new_session.csrf_token.clone(),
        site,
    };
    let mut resp = Json(body).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        build_session_cookie(&new_session.id, state.cookie_secure),
    );
    Ok(resp)
}

async fn verify_captcha(
    state: &AppState,
    session_id: &str,
    captcha_id: Option<&str>,
    captcha_code: Option<&str>,
) -> Result<(), AppError> {
    let stored = consume_captcha(&state.pool, session_id).await?;
    let Some(stored) = stored else {
        return Err(AppError::bad_request(
            "captcha_invalid",
            "验证码已失效，请重新获取",
        ));
    };
    if stored.expires_at <= Utc::now() {
        return Err(AppError::bad_request(
            "captcha_invalid",
            "验证码已过期，请重新获取",
        ));
    }
    let id_ok = captcha_id == Some(stored.captcha_id.as_str());
    let code_ok = captcha_code
        .map(|c| c.trim().eq_ignore_ascii_case(&stored.answer))
        .unwrap_or(false);
    if !id_ok || !code_ok {
        return Err(AppError::bad_request("captcha_invalid", "验证码错误"));
    }
    Ok(())
}
