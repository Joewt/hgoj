use crate::audit::{
    actor_from_user, auth_result_summary, record_auth_result, record_auth_success, sanitize_text,
    AuditedActor, AuthAuditSpec,
};
use crate::auth_extract::{
    build_clear_cookie, build_session_cookie, client_ip, ensure_session, load_session_context,
    require_user, verify_csrf,
};
use crate::error::ApiResult;
use crate::mail::otp::{OtpVerifyError, OTP_COOLDOWN_SECS, OTP_TTL_SECS};
use crate::mail::templates::render_verification_email;
use crate::mail::{extract_email_domain, mask_email, EmailPurpose};
use crate::security::{
    generate_captcha_png, hash_password, validate_password_strength, verify_password,
};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Duration as ChronoDuration, Utc};
use hgoj_db::email_logs::{insert_email_send_log, InsertEmailSendLog};
use hgoj_db::models::{LanguageRow, SiteSettings, UserRow};
use hgoj_db::points::{apply_ledger_entry_tx, get_points_config, LedgerEntryInput};
use hgoj_db::sessions::{
    consume_captcha, delete_all_user_sessions, delete_session, rotate_session_for_user,
    save_captcha, StoredCaptcha,
};
use hgoj_db::settings::{get_site_settings, list_languages};
use hgoj_db::users::{
    create_user, exists_by_email, exists_by_username, find_by_email, find_by_id, find_by_login,
    mark_email_verified_tx, touch_last_login, update_password, CreateUserInput,
};
use hgoj_domain::{AppError, CaptchaProvider, PointReason, UserRole};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use tracing::warn;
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
    pub email_verified: bool,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub must_change_password: bool,
    pub points_balance: i32,
    pub lifetime_points: i32,
    /// Gravatar-compatible avatar URL (`d=404`); `null` when the site avatar provider is `none`.
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
}

impl UserInfo {
    /// Build user info with `avatar_url` resolved from the site avatar provider.
    pub fn with_site(u: &UserRow, site: &SiteSettings) -> Self {
        let mut info = Self::from(u);
        info.avatar_url = hgoj_domain::avatar_url(site.avatar_provider, &u.email);
        info
    }
}

impl From<&UserRow> for UserInfo {
    fn from(u: &UserRow) -> Self {
        Self {
            id: u.id,
            username: u.username.clone(),
            email: u.email.clone(),
            email_verified: u.email_verified,
            nickname: u.nickname.clone(),
            school: u.school.clone(),
            role: u.role,
            must_change_password: u.must_change_password,
            points_balance: u.points_balance,
            lifetime_points: u.lifetime_points,
            avatar_url: None,
            bio: u.bio.clone(),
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
pub struct SendEmailCodeRequest {
    /// Required for `reset_password`; optional for `verify_email` (server uses authenticated user's email).
    pub email: Option<String>,
    pub purpose: EmailPurpose,
    pub captcha_id: Option<String>,
    pub captcha_code: Option<String>,
    pub turnstile_token: Option<String>,
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SendEmailCodeResponse {
    pub cooldown_seconds: u32,
    pub expires_in_seconds: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyEmailRequest {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VerifyEmailResponse {
    pub user: UserInfo,
    pub points_awarded: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConfirmPasswordResetRequest {
    pub email: String,
    pub code: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConfirmPasswordResetResponse {
    pub ok: bool,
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
    pub turnstile_token: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    /// Username or email
    pub identifier: String,
    pub password: String,
    pub captcha_id: Option<String>,
    pub captcha_code: Option<String>,
    pub turnstile_token: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}

pub fn enrich_site_settings(state: &AppState, mut site: SiteSettings) -> SiteSettings {
    site.mail_configured = state.mailer.has_external_provider();
    site.turnstile_configured = state.turnstile.is_configured();
    site.turnstile_site_key = state.turnstile.site_key().map(ToOwned::to_owned);
    site.passkey_configured = state.passkey.is_some();
    site.passkey_active = site.passkey_configured && site.passkey_enabled;
    site
}

pub async fn load_site_settings(state: &AppState) -> Result<SiteSettings, sqlx::Error> {
    let site = get_site_settings(&state.pool).await?;
    Ok(enrich_site_settings(state, site))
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
    let site = load_site_settings(&state).await?;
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
    let site = load_site_settings(&state).await?;

    let body = AuthMeResponse {
        user: user.as_ref().map(|u| UserInfo::with_site(u, &site)),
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
    rand::rng().fill_bytes(&mut id_bytes);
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
    path = "/api/v1/auth/email-code",
    tag = "Auth",
    request_body = SendEmailCodeRequest,
    responses((status = 200, body = SendEmailCodeResponse))
)]
pub async fn send_email_code(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SendEmailCodeRequest>,
) -> ApiResult<Json<SendEmailCodeResponse>> {
    let ip = client_ip(&headers);

    // Layer 1 IP rate limits: 3/min, 20/day
    state
        .rate_limiter
        .check(&format!("email_ip_min:{}", ip), 3, Duration::from_secs(60))
        .await
        .map_err(|_| AppError::TooManyRequests {
            code: "email_code_rate_limited",
            message: "验证码发送过于频繁，请稍后再试".into(),
        })?;
    state
        .rate_limiter
        .check(
            &format!("email_ip_day:{}", ip),
            20,
            Duration::from_secs(86400),
        )
        .await
        .map_err(|_| AppError::TooManyRequests {
            code: "email_code_rate_limited",
            message: "今日发送验证码次数已达上限，请明天再试".into(),
        })?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let site = load_site_settings(&state).await?;

    verify_human_verification(
        &state,
        &site,
        &session.id,
        &ip,
        "email_code",
        req.captcha_id.as_deref(),
        req.captcha_code.as_deref(),
        req.turnstile_token.as_deref(),
    )
    .await?;

    let (target_email, domain) = match req.purpose {
        EmailPurpose::VerifyEmail => {
            let (_sess, user) = require_user(&ctx, true)?;
            if user.email_verified {
                return Err(AppError::Conflict {
                    code: "email_already_verified",
                    message: "当前邮箱已完成验证，无需重复验证".into(),
                }
                .into());
            }
            if let Some(raw) = req
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if !raw.eq_ignore_ascii_case(&user.email) {
                    return Err(AppError::validation("邮箱与当前账号绑定邮箱不一致", None).into());
                }
            }
            let target = user.email.trim().to_string();
            let Some(domain) = extract_email_domain(&target) else {
                return Err(
                    AppError::validation("当前账号邮箱格式不正确，请联系管理员修改", None).into(),
                );
            };
            (target, domain)
        }
        EmailPurpose::ResetPassword => {
            let raw = req.email.as_deref().map(str::trim).unwrap_or("");
            let Some(raw_domain) = extract_email_domain(raw) else {
                return Err(AppError::validation("邮箱格式不正确", None).into());
            };
            if raw.len() > 128 {
                return Err(AppError::validation("邮箱长度不能超过 128 个字符", None).into());
            }
            let user = find_by_email(&state.pool, raw).await?.ok_or_else(|| {
                AppError::bad_request("password_reset_unavailable", "未找到该邮箱对应的可用账号")
            })?;
            if !user.is_active {
                return Err(AppError::bad_request(
                    "password_reset_unavailable",
                    "未找到该邮箱对应的可用账号",
                )
                .into());
            }
            if !user.email_verified {
                return Err(AppError::bad_request(
                    "email_not_verified",
                    "该邮箱尚未验证，无法用于找回密码，请联系管理员重置",
                )
                .into());
            }
            let domain = extract_email_domain(&user.email).unwrap_or(raw_domain);
            (user.email, domain)
        }
        EmailPurpose::AddPasskey => {
            let (_sess, user) = require_user(&ctx, true)?;
            if !site.passkey_active {
                return Err(AppError::bad_request(
                    "passkey_not_enabled",
                    "当前站点未启用通行密钥功能",
                )
                .into());
            }
            if !user.email_verified {
                return Err(AppError::forbidden(
                    "email_not_verified_for_passkey",
                    "请先完成邮箱验证后再添加通行密钥",
                )
                .into());
            }
            let target = user.email.trim().to_string();
            let Some(domain) = extract_email_domain(&target) else {
                return Err(
                    AppError::validation("当前账号邮箱格式不正确，请联系管理员修改", None).into(),
                );
            };
            (target, domain)
        }
    };
    let email = target_email.as_str();

    // Layer 2 & 3 per-email cooldown (60s) and daily cap (5/day)
    if !state.email_otp.acquire_cooldown(req.purpose, email).await {
        return Err(AppError::TooManyRequests {
            code: "email_code_rate_limited",
            message: "验证码发送过于频繁，请 60 秒后再试".into(),
        }
        .into());
    }

    let email_lower = email.to_ascii_lowercase();
    if state
        .rate_limiter
        .check(
            &format!("email_day:{}", email_lower),
            5,
            Duration::from_secs(86400),
        )
        .await
        .is_err()
    {
        state.email_otp.clear_cooldown(req.purpose, email).await;
        return Err(AppError::TooManyRequests {
            code: "email_code_rate_limited",
            message: "该邮箱今日发送次数已达上限，请明天再试".into(),
        }
        .into());
    }

    let code = state.email_otp.issue_code(req.purpose, email).await;
    let locale = req.locale.as_deref().or_else(|| {
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
    });
    let message = render_verification_email(
        &site.name,
        email,
        &code,
        (OTP_TTL_SECS / 60) as u32,
        locale,
        req.purpose,
    );

    let masked = mask_email(email);
    let parsed_ip = ip
        .parse::<std::net::IpAddr>()
        .ok()
        .map(|addr| addr.to_string());
    let ip_opt = parsed_ip.as_deref();

    match state.mailer.send(&message).await {
        Ok(receipt) => {
            if let Err(e) = insert_email_send_log(
                &state.pool,
                InsertEmailSendLog {
                    email_masked: &masked,
                    email_domain: &domain,
                    purpose: req.purpose.as_str(),
                    provider_id: &receipt.provider_id,
                    provider_kind: receipt.provider_kind,
                    status: "sent",
                    provider_msg_id: receipt.message_id.as_deref(),
                    error_message: None,
                    client_ip: ip_opt,
                },
            )
            .await
            {
                warn!(error = %e, "Failed to record email_send_logs entry");
            }
            Ok(Json(SendEmailCodeResponse {
                cooldown_seconds: OTP_COOLDOWN_SECS as u32,
                expires_in_seconds: OTP_TTL_SECS as u32,
            }))
        }
        Err(err) => {
            state.email_otp.clear_cooldown(req.purpose, email).await;
            let (provider_id, provider_kind) = err.provider_info();
            let err_str: String = err.to_string().chars().take(500).collect();
            let _ = insert_email_send_log(
                &state.pool,
                InsertEmailSendLog {
                    email_masked: &masked,
                    email_domain: &domain,
                    purpose: req.purpose.as_str(),
                    provider_id,
                    provider_kind,
                    status: "failed",
                    provider_msg_id: None,
                    error_message: Some(&err_str),
                    client_ip: ip_opt,
                },
            )
            .await;
            warn!(error = %err, domain = %domain, "Failed to deliver verification email");
            Err(AppError::BadGateway {
                code: "mail_send_failed",
                message: "邮件发送服务暂时不可用，请稍后重试".into(),
            }
            .into())
        }
    }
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
    let username = req.username.trim().to_string();
    let details = json!({ "username": sanitize_text(&username, 64) });
    let result = register_inner(state.clone(), headers.clone(), req).await;
    let (status_code, reason, response_actor) = auth_result_summary(&result);
    record_auth_result(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_register",
            operation: "register",
            route: "/api/v1/auth/register",
        },
        None,
        details,
        status_code,
        reason,
        response_actor,
    )
    .await;
    result
}

async fn register_inner(
    state: AppState,
    headers: HeaderMap,
    req: RegisterRequest,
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

    let site = load_site_settings(&state).await?;
    if !site.registration_enabled {
        return Err(AppError::forbidden("forbidden", "当前站点未开放注册").into());
    }

    verify_human_verification(
        &state,
        &site,
        &session.id,
        &ip,
        "register",
        req.captcha_id.as_deref(),
        req.captcha_code.as_deref(),
        req.turnstile_token.as_deref(),
    )
    .await?;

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

    if exists_by_username(&state.pool, username).await? {
        return Err(AppError::conflict("用户名已被占用").into());
    }
    if exists_by_email(&state.pool, email).await? {
        return Err(AppError::Conflict {
            code: "email_already_registered",
            message: "该邮箱已被注册".into(),
        }
        .into());
    }

    let password_hash = hash_password(&req.password)?;
    let user = create_user(
        &state.pool,
        CreateUserInput {
            username,
            email,
            email_verified: false,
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
        user: Some(UserInfo::with_site(&user, &site)),
        csrf_token: new_session.csrf_token.clone(),
        site,
    };

    let mut resp = (StatusCode::CREATED, Json(body)).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        build_session_cookie(&new_session.id, state.cookie_secure),
    );
    resp.extensions_mut()
        .insert(AuditedActor::new(actor_from_user(&user)));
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
    let raw_identifier = req.identifier.trim().to_string();
    let identifier = if raw_identifier.contains('@') {
        mask_email(&raw_identifier)
    } else {
        sanitize_text(&raw_identifier, 64)
    };
    let details = json!({ "identifier": identifier });
    let result = login_inner(state.clone(), headers.clone(), req).await;
    let (status_code, reason, response_actor) = auth_result_summary(&result);
    record_auth_result(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_login",
            operation: "login",
            route: "/api/v1/auth/login",
        },
        None,
        details,
        status_code,
        reason,
        response_actor,
    )
    .await;
    result
}

async fn login_inner(
    state: AppState,
    headers: HeaderMap,
    req: LoginRequest,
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

    let site = load_site_settings(&state).await?;
    verify_human_verification(
        &state,
        &site,
        &session.id,
        &ip,
        "login",
        req.captcha_id.as_deref(),
        req.captcha_code.as_deref(),
        req.turnstile_token.as_deref(),
    )
    .await?;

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
        user: Some(UserInfo::with_site(&user, &site)),
        csrf_token: new_session.csrf_token.clone(),
        site,
    };

    let mut resp = Json(body).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        build_session_cookie(&new_session.id, state.cookie_secure),
    );
    resp.extensions_mut()
        .insert(AuditedActor::new(actor_from_user(&user)));
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    responses((status = 204))
)]
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let fallback = load_session_context(&state, &headers)
        .await
        .ok()
        .and_then(|ctx| ctx.user)
        .map(|user| actor_from_user(&user));
    let result = logout_inner(state.clone(), headers.clone()).await;
    let (status_code, reason, response_actor) = auth_result_summary(&result);
    record_auth_result(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_logout",
            operation: "logout",
            route: "/api/v1/auth/logout",
        },
        fallback,
        json!({}),
        status_code,
        reason,
        response_actor,
    )
    .await;
    result
}

async fn logout_inner(state: AppState, headers: HeaderMap) -> ApiResult<Response> {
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
    let fallback = load_session_context(&state, &headers)
        .await
        .ok()
        .and_then(|ctx| ctx.user)
        .map(|user| actor_from_user(&user));
    let result = change_password_inner(state.clone(), headers.clone(), req).await;
    let (status_code, reason, response_actor) = auth_result_summary(&result);
    record_auth_result(
        &state,
        &headers,
        AuthAuditSpec {
            method: "PATCH",
            action: "auth_password_change",
            operation: "password_change",
            route: "/api/v1/auth/password",
        },
        fallback,
        json!({}),
        status_code,
        reason,
        response_actor,
    )
    .await;
    result
}

async fn change_password_inner(
    state: AppState,
    headers: HeaderMap,
    req: ChangePasswordRequest,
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
    let site = load_site_settings(&state).await?;

    let mut updated_user = user.clone();
    updated_user.must_change_password = false;

    let body = AuthMeResponse {
        user: Some(UserInfo::with_site(&updated_user, &site)),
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
    path = "/api/v1/auth/verify-email",
    tag = "Auth",
    request_body = VerifyEmailRequest,
    responses((status = 200, body = VerifyEmailResponse))
)]
pub async fn verify_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VerifyEmailRequest>,
) -> ApiResult<Json<VerifyEmailResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    if user.email_verified {
        return Err(AppError::Conflict {
            code: "email_already_verified",
            message: "当前邮箱已完成验证，无需重复验证".into(),
        }
        .into());
    }

    state
        .email_otp
        .verify_and_consume(EmailPurpose::VerifyEmail, &user.email, &req.code)
        .await
        .map_err(|e| match e {
            OtpVerifyError::InvalidCode => {
                AppError::bad_request("email_code_invalid", "邮箱验证码不正确")
            }
            OtpVerifyError::ExpiredOrMissing => AppError::bad_request(
                "email_code_expired",
                "邮箱验证码已过期或错误次数过多，请重新获取",
            ),
        })?;

    let points_cfg = get_points_config(&state.pool).await?;
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("verify email tx begin: {e}")))?;

    let marked = mark_email_verified_tx(&mut tx, user.id).await?;
    let mut points_awarded = 0;
    if marked.is_some() && points_cfg.enabled && points_cfg.email_verified_bonus > 0 {
        let idem_key = format!("email_verify:{}", user.id);
        if let Some(applied) = apply_ledger_entry_tx(
            &mut tx,
            LedgerEntryInput {
                user_id: user.id,
                delta_balance: points_cfg.email_verified_bonus,
                delta_lifetime: points_cfg.email_verified_bonus,
                reason: PointReason::EmailVerified,
                ref_type: Some("user"),
                ref_id: Some(user.id),
                idempotency_key: Some(&idem_key),
                operator_id: None,
                note: "",
                strict_balance_check: false,
            },
        )
        .await?
        {
            points_awarded = applied.delta_balance;
        }
    }

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("verify email tx commit: {e}")))?;

    let fresh = find_by_id(&state.pool, user.id)
        .await?
        .unwrap_or_else(|| user.clone());
    let site = load_site_settings(&state).await?;

    record_auth_success(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_email_verify",
            operation: "email_verify",
            route: "/api/v1/auth/verify-email",
        },
        actor_from_user(&fresh),
        200,
        json!({ "points_awarded": points_awarded }),
    )
    .await;

    Ok(Json(VerifyEmailResponse {
        user: UserInfo::with_site(&fresh, &site),
        points_awarded,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset",
    tag = "Auth",
    request_body = ConfirmPasswordResetRequest,
    responses((status = 200, body = ConfirmPasswordResetResponse))
)]
pub async fn confirm_password_reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ConfirmPasswordResetRequest>,
) -> ApiResult<Json<ConfirmPasswordResetResponse>> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(&format!("pwd_reset_ip:{}", ip), 5, Duration::from_secs(60))
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let email = req.email.trim();
    if email.len() > 128 || extract_email_domain(email).is_none() {
        return Err(AppError::validation("邮箱格式不正确", None).into());
    }

    state
        .rate_limiter
        .check(
            &format!("pwd_reset_email:{}", email.to_ascii_lowercase()),
            5,
            Duration::from_secs(60),
        )
        .await?;

    // Validate new password strength before consuming OTP so users don't burn a valid code on typo.
    validate_password_strength(&req.new_password)?;

    let user = find_by_email(&state.pool, email).await?.ok_or_else(|| {
        AppError::bad_request("password_reset_unavailable", "未找到该邮箱对应的可用账号")
    })?;
    if !user.is_active {
        return Err(AppError::bad_request(
            "password_reset_unavailable",
            "未找到该邮箱对应的可用账号",
        )
        .into());
    }
    if !user.email_verified {
        return Err(AppError::bad_request(
            "email_not_verified",
            "该邮箱尚未验证，无法用于找回密码，请联系管理员重置",
        )
        .into());
    }

    state
        .email_otp
        .verify_and_consume(EmailPurpose::ResetPassword, &user.email, &req.code)
        .await
        .map_err(|e| match e {
            OtpVerifyError::InvalidCode => {
                AppError::bad_request("email_code_invalid", "邮箱验证码不正确")
            }
            OtpVerifyError::ExpiredOrMissing => AppError::bad_request(
                "email_code_expired",
                "邮箱验证码已过期或错误次数过多，请重新获取",
            ),
        })?;

    let new_hash = hash_password(&req.new_password)?;
    update_password(&state.pool, user.id, &new_hash, false).await?;
    delete_all_user_sessions(&state.pool, user.id).await?;

    record_auth_success(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_password_reset",
            operation: "password_reset",
            route: "/api/v1/auth/password-reset",
        },
        actor_from_user(&user),
        200,
        json!({}),
    )
    .await;

    Ok(Json(ConfirmPasswordResetResponse { ok: true }))
}

#[allow(clippy::too_many_arguments)]
async fn verify_human_verification(
    state: &AppState,
    site: &SiteSettings,
    session_id: &str,
    client_ip: &str,
    expected_action: &str,
    captcha_id: Option<&str>,
    captcha_code: Option<&str>,
    turnstile_token: Option<&str>,
) -> Result<(), AppError> {
    match site.captcha_provider {
        CaptchaProvider::None => Ok(()),
        CaptchaProvider::Image => verify_captcha(state, session_id, captcha_id, captcha_code).await,
        CaptchaProvider::Turnstile => {
            state
                .turnstile
                .verify(turnstile_token, Some(client_ip), expected_action)
                .await
        }
    }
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
