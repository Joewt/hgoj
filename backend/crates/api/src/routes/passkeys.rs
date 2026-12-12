use crate::audit::{
    actor_from_user, auth_result_summary, record_auth_result, record_auth_success, AuditedActor,
    AuthAuditSpec,
};
use crate::auth_extract::{
    build_session_cookie, client_ip, load_session_context, require_admin, require_user,
    session_meta_from_headers, verify_csrf,
};
use crate::error::ApiResult;
use crate::mail::otp::OtpVerifyError;
use crate::mail::EmailPurpose;
use crate::passkey::config::WebAuthnService;
use crate::passkey::metadata::{
    default_passkey_name, extract_aaguid_from_registration_json, lookup_provider_name,
    parse_user_agent,
};
use crate::passkey::store::PASSKEY_TICKET_TTL_SECS;
use crate::routes::auth::{load_site_settings, AuthMeResponse, UserInfo};
use crate::security::verify_password;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Utc};
use hgoj_db::models::{SiteSettings, UserPasskeyRow};
use hgoj_db::passkeys::{
    count_user_passkeys, create_passkey, delete_all_user_passkeys, delete_user_passkey,
    find_passkey_by_credential_id, list_user_passkeys, rename_user_passkey,
    update_passkey_after_auth, CreatePasskeyInput,
};
use hgoj_db::sessions::rotate_session_for_user_with_meta;
use hgoj_db::users::{find_by_id, touch_last_login};
use hgoj_domain::AppError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use utoipa::ToSchema;
use webauthn_rs::prelude::{
    Credential, CredentialID, Passkey, PublicKeyCredential, RegisterPublicKeyCredential,
};

pub const MAX_PASSKEYS_PER_USER: usize = 10;

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyItem {
    pub id: i64,
    pub name: String,
    pub provider_name: String,
    pub aaguid: Option<String>,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub transports: Vec<String>,
    pub device_os: String,
    pub device_browser: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

impl From<UserPasskeyRow> for PasskeyItem {
    fn from(r: UserPasskeyRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            provider_name: r.provider_name,
            aaguid: r.aaguid,
            backup_eligible: r.backup_eligible,
            backup_state: r.backup_state,
            transports: r.transports,
            device_os: r.device_os,
            device_browser: r.device_browser,
            created_at: r.created_at,
            last_used_at: r.last_used_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyBindTicketRequest {
    pub password: String,
    pub email_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyBindTicketResponse {
    pub bind_ticket: String,
    pub expires_in_seconds: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyRegisterStartRequest {
    pub bind_ticket: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyChallengeResponse {
    pub challenge_id: String,
    /// WebAuthn PublicKeyCredentialCreationOptions / PublicKeyCredentialRequestOptions envelope.
    pub options: serde_json::Value,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyRegisterFinishRequest {
    pub bind_ticket: String,
    pub challenge_id: String,
    pub name: Option<String>,
    /// WebAuthn registration credential JSON returned by the browser authenticator.
    pub credential: serde_json::Value,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyLoginFinishRequest {
    pub challenge_id: String,
    /// WebAuthn assertion credential JSON returned by the browser authenticator.
    pub credential: serde_json::Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyListResponse {
    pub items: Vec<PasskeyItem>,
    pub max_count: usize,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RenamePasskeyRequest {
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminUserPasskeysResponse {
    pub items: Vec<PasskeyItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminClearPasskeysResponse {
    pub deleted: u64,
}

async fn require_passkey_active(
    state: &AppState,
) -> Result<(&WebAuthnService, SiteSettings), AppError> {
    let site = load_site_settings(state).await?;
    if !site.passkey_active {
        return Err(AppError::bad_request(
            "passkey_not_enabled",
            "当前站点未启用通行密钥功能",
        ));
    }
    let svc = state.passkey.as_deref().ok_or_else(|| {
        AppError::bad_request(
            "passkey_not_configured",
            "服务端尚未配置通行密钥域名（WEBAUTHN_RP_ID / WEBAUTHN_RP_ORIGINS）",
        )
    })?;
    Ok((svc, site))
}

fn require_email_verified_for_passkey(email_verified: bool) -> Result<(), AppError> {
    if !email_verified {
        return Err(AppError::forbidden(
            "email_not_verified_for_passkey",
            "请先完成邮箱验证后再添加通行密钥",
        ));
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/bind-ticket",
    tag = "Passkeys",
    request_body = PasskeyBindTicketRequest,
    responses((status = 200, body = PasskeyBindTicketResponse))
)]
pub async fn create_passkey_bind_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasskeyBindTicketRequest>,
) -> ApiResult<Json<PasskeyBindTicketResponse>> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(
            &format!("passkey_ticket_ip:{ip}"),
            20,
            Duration::from_secs(60),
        )
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    state
        .rate_limiter
        .check(
            &format!("passkey_ticket_user:{}", user.id),
            10,
            Duration::from_secs(60),
        )
        .await?;

    let _ = require_passkey_active(&state).await?;
    require_email_verified_for_passkey(user.email_verified)?;

    // Verify password before consuming email OTP so a typo doesn't burn the code.
    if !verify_password(&req.password, &user.password_hash) {
        return Err(AppError::bad_request("invalid_credentials", "当前密码不正确").into());
    }

    state
        .email_otp
        .verify_and_consume(EmailPurpose::AddPasskey, &user.email, &req.email_code)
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

    let bind_ticket = state
        .passkey_store
        .issue_bind_ticket(user.id, &session.id)
        .await;

    Ok(Json(PasskeyBindTicketResponse {
        bind_ticket,
        expires_in_seconds: PASSKEY_TICKET_TTL_SECS as u32,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/register/start",
    tag = "Passkeys",
    request_body = PasskeyRegisterStartRequest,
    responses((status = 200, body = PasskeyChallengeResponse))
)]
pub async fn start_passkey_register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasskeyRegisterStartRequest>,
) -> ApiResult<Json<PasskeyChallengeResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let (svc, _site) = require_passkey_active(&state).await?;
    require_email_verified_for_passkey(user.email_verified)?;

    if !state
        .passkey_store
        .verify_bind_ticket(&req.bind_ticket, user.id, &session.id)
        .await
    {
        return Err(AppError::bad_request(
            "passkey_bind_ticket_invalid",
            "绑定授权已过期或无效，请重新验证密码与邮箱验证码",
        )
        .into());
    }

    let existing = list_user_passkeys(&state.pool, user.id).await?;
    if existing.len() >= MAX_PASSKEYS_PER_USER {
        return Err(AppError::bad_request(
            "passkey_limit_reached",
            "每个账号最多绑定 10 个通行密钥，请先删除不再使用的密钥",
        )
        .into());
    }

    let exclude_ids: Vec<CredentialID> = existing
        .iter()
        .filter_map(|p| {
            URL_SAFE_NO_PAD
                .decode(p.credential_id.trim_end_matches('='))
                .ok()
        })
        .collect();
    let exclude = (!exclude_ids.is_empty()).then_some(exclude_ids);

    let display_name = if user.nickname.trim().is_empty() {
        user.username.as_str()
    } else {
        user.nickname.as_str()
    };

    let (ccr, reg_state) = svc
        .start_passkey_registration(user.webauthn_user_id, &user.username, display_name, exclude)
        .map_err(|e| AppError::Internal(format!("start_passkey_registration: {e}")))?;

    let challenge_id = state
        .passkey_store
        .save_reg_challenge(user.id, &reg_state)
        .await;
    let options = serde_json::to_value(&ccr)
        .map_err(|e| AppError::Internal(format!("serialize passkey reg options: {e}")))?;

    Ok(Json(PasskeyChallengeResponse {
        challenge_id,
        options,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/register/finish",
    tag = "Passkeys",
    request_body = PasskeyRegisterFinishRequest,
    responses((status = 201, body = PasskeyItem))
)]
pub async fn finish_passkey_register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasskeyRegisterFinishRequest>,
) -> ApiResult<(StatusCode, Json<PasskeyItem>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let (svc, _site) = require_passkey_active(&state).await?;
    require_email_verified_for_passkey(user.email_verified)?;

    if !state
        .passkey_store
        .verify_bind_ticket(&req.bind_ticket, user.id, &session.id)
        .await
    {
        return Err(AppError::bad_request(
            "passkey_bind_ticket_invalid",
            "绑定授权已过期或无效，请重新验证密码与邮箱验证码",
        )
        .into());
    }

    let custom_name = match req.name.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => {
            if s.chars().count() > 64 {
                return Err(AppError::validation("通行密钥名称不能超过 64 个字符", None).into());
            }
            Some(s.to_string())
        }
        _ => None,
    };

    let current_count = count_user_passkeys(&state.pool, user.id).await?;
    if current_count >= MAX_PASSKEYS_PER_USER as i64 {
        return Err(AppError::bad_request(
            "passkey_limit_reached",
            "每个账号最多绑定 10 个通行密钥，请先删除不再使用的密钥",
        )
        .into());
    }

    let reg_state = state
        .passkey_store
        .take_reg_challenge(&req.challenge_id, user.id)
        .await
        .ok_or_else(|| {
            AppError::bad_request(
                "passkey_challenge_expired",
                "通行密钥验证已超时或失效，请重试",
            )
        })?;

    let reg_cred: RegisterPublicKeyCredential = serde_json::from_value(req.credential.clone())
        .map_err(|_| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试".into(),
        })?;

    let passkey = svc
        .finish_passkey_registration(&reg_cred, &reg_state)
        .map_err(|_| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试".into(),
        })?;

    let credential_id = URL_SAFE_NO_PAD.encode(passkey.cred_id().as_slice());
    let passkey_json = serde_json::to_value(&passkey)
        .map_err(|e| AppError::Internal(format!("serialize passkey: {e}")))?;

    let cred_internals = Credential::from(passkey);
    let backup_eligible = cred_internals.backup_eligible;
    let backup_state = cred_internals.backup_state;
    let transports: Vec<String> = cred_internals
        .transports
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| {
            serde_json::to_value(t)
                .ok()?
                .as_str()
                .map(ToOwned::to_owned)
        })
        .collect();

    let aaguid = extract_aaguid_from_registration_json(&req.credential);
    let provider_name = lookup_provider_name(aaguid.as_deref());
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    let (device_os, device_browser) = parse_user_agent(ua);
    let final_name = custom_name
        .unwrap_or_else(|| default_passkey_name(&provider_name, &device_os, &device_browser));

    let ip = client_ip(&headers);
    let parsed_ip = ip
        .parse::<std::net::IpAddr>()
        .ok()
        .map(|addr| addr.to_string());

    let row = create_passkey(
        &state.pool,
        CreatePasskeyInput {
            user_id: user.id,
            credential_id: &credential_id,
            passkey_json: &passkey_json,
            name: &final_name,
            aaguid: aaguid.as_deref(),
            provider_name: &provider_name,
            backup_eligible,
            backup_state,
            transports: &transports,
            device_os: &device_os,
            device_browser: &device_browser,
            created_ip: parsed_ip.as_deref(),
        },
    )
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => AppError::Conflict {
            code: "passkey_already_registered",
            message: "该通行密钥已绑定，请勿重复添加".into(),
        },
        _ => AppError::from(e),
    })?;

    // Destroy bind_ticket once the passkey is persisted.
    let _ = state
        .passkey_store
        .consume_bind_ticket(&req.bind_ticket, user.id, &session.id)
        .await;

    record_auth_success(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_passkey_register",
            operation: "passkey_register",
            route: "/api/v1/auth/passkeys/register/finish",
        },
        actor_from_user(user),
        201,
        json!({ "passkey_id": row.id }),
    )
    .await;

    Ok((StatusCode::CREATED, Json(PasskeyItem::from(row))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/login/start",
    tag = "Passkeys",
    responses((status = 200, body = PasskeyChallengeResponse))
)]
pub async fn start_passkey_login(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<PasskeyChallengeResponse>> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(
            &format!("passkey_login_start:{ip}"),
            20,
            Duration::from_secs(60),
        )
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let (svc, _site) = require_passkey_active(&state).await?;
    let (rcr, auth_state) = svc
        .start_discoverable_authentication()
        .map_err(|e| AppError::Internal(format!("start_discoverable_authentication: {e}")))?;

    let challenge_id = state.passkey_store.save_auth_challenge(&auth_state).await;
    let options = serde_json::to_value(&rcr)
        .map_err(|e| AppError::Internal(format!("serialize passkey auth options: {e}")))?;

    Ok(Json(PasskeyChallengeResponse {
        challenge_id,
        options,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/login/finish",
    tag = "Passkeys",
    request_body = PasskeyLoginFinishRequest,
    responses((status = 200, body = AuthMeResponse))
)]
pub async fn finish_passkey_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasskeyLoginFinishRequest>,
) -> ApiResult<Response> {
    let result = finish_passkey_login_inner(state.clone(), headers.clone(), req).await;
    let (status_code, reason, response_actor) = auth_result_summary(&result);
    record_auth_result(
        &state,
        &headers,
        AuthAuditSpec {
            method: "POST",
            action: "auth_passkey_login",
            operation: "passkey_login",
            route: "/api/v1/auth/passkeys/login/finish",
        },
        None,
        json!({}),
        status_code,
        reason,
        response_actor,
    )
    .await;
    result
}

async fn finish_passkey_login_inner(
    state: AppState,
    headers: HeaderMap,
    req: PasskeyLoginFinishRequest,
) -> ApiResult<Response> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(
            &format!("passkey_login_finish:{ip}"),
            15,
            Duration::from_secs(60),
        )
        .await?;

    let ctx = load_session_context(&state, &headers).await?;
    let session = ctx
        .session
        .as_ref()
        .ok_or_else(|| AppError::forbidden("csrf_invalid", "缺少有效会话，请刷新页面"))?;
    verify_csrf(&headers, session)?;

    let (svc, site) = require_passkey_active(&state).await?;

    let auth_state = state
        .passkey_store
        .take_auth_challenge(&req.challenge_id)
        .await
        .ok_or_else(|| {
            AppError::bad_request(
                "passkey_challenge_expired",
                "通行密钥验证已超时或失效，请重试",
            )
        })?;

    let cred: PublicKeyCredential =
        serde_json::from_value(req.credential).map_err(|_| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试或改用账号密码登录".into(),
        })?;

    let (user_unique_id, raw_cred_id) =
        svc.identify_discoverable_authentication(&cred)
            .map_err(|_| AppError::Unauthorized {
                code: "passkey_verification_failed",
                message: "通行密钥校验失败，请重试或改用账号密码登录".into(),
            })?;

    let cred_id_b64 = URL_SAFE_NO_PAD.encode(raw_cred_id);
    let passkey_row = find_passkey_by_credential_id(&state.pool, &cred_id_b64)
        .await?
        .ok_or_else(|| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试或改用账号密码登录".into(),
        })?;

    let user = find_by_id(&state.pool, passkey_row.user_id)
        .await?
        .filter(|u| u.webauthn_user_id == user_unique_id)
        .ok_or_else(|| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试或改用账号密码登录".into(),
        })?;

    let mut stored_passkey: Passkey = serde_json::from_value(passkey_row.passkey_json.0.clone())
        .map_err(|e| AppError::Internal(format!("deserialize stored passkey: {e}")))?;

    let auth_result = svc
        .finish_discoverable_authentication(&cred, auth_state, &stored_passkey)
        .map_err(|_| AppError::Unauthorized {
            code: "passkey_verification_failed",
            message: "通行密钥校验失败，请重试或改用账号密码登录".into(),
        })?;

    if !user.is_active {
        return Err(AppError::forbidden("account_disabled", "账号已被禁用").into());
    }

    stored_passkey.update_credential(&auth_result);
    let updated_json = serde_json::to_value(&stored_passkey)
        .map_err(|e| AppError::Internal(format!("serialize updated passkey: {e}")))?;

    update_passkey_after_auth(
        &state.pool,
        passkey_row.id,
        &updated_json,
        auth_result.backup_eligible(),
        auth_result.backup_state(),
    )
    .await?;

    touch_last_login(&state.pool, user.id).await?;
    let meta = session_meta_from_headers(&headers, "passkey", false);
    let new_session =
        rotate_session_for_user_with_meta(&state.pool, Some(&session.id), user.id, &meta).await?;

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
    get,
    path = "/api/v1/auth/passkeys",
    tag = "Passkeys",
    responses((status = 200, body = PasskeyListResponse))
)]
pub async fn list_my_passkeys(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<PasskeyListResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, true)?;

    let rows = list_user_passkeys(&state.pool, user.id).await?;
    Ok(Json(PasskeyListResponse {
        items: rows.into_iter().map(PasskeyItem::from).collect(),
        max_count: MAX_PASSKEYS_PER_USER,
    }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/auth/passkeys/{id}",
    tag = "Passkeys",
    params(("id" = i64, Path, description = "Passkey ID")),
    request_body = RenamePasskeyRequest,
    responses((status = 200, body = PasskeyItem))
)]
pub async fn rename_my_passkey(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<RenamePasskeyRequest>,
) -> ApiResult<Json<PasskeyItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(AppError::validation("通行密钥名称长度须为 1-64 个字符", None).into());
    }

    let updated = rename_user_passkey(&state.pool, id, user.id, name)
        .await?
        .ok_or_else(|| AppError::not_found("通行密钥不存在"))?;

    Ok(Json(PasskeyItem::from(updated)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/passkeys/{id}",
    tag = "Passkeys",
    params(("id" = i64, Path, description = "Passkey ID")),
    responses((status = 204))
)]
pub async fn delete_my_passkey(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_user_passkey(&state.pool, id, user.id).await?;
    if !deleted {
        return Err(AppError::not_found("通行密钥不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users/{id}/passkeys",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = AdminUserPasskeysResponse))
)]
pub async fn admin_list_user_passkeys(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AdminUserPasskeysResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;

    let _target = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    let rows = list_user_passkeys(&state.pool, id).await?;
    Ok(Json(AdminUserPasskeysResponse {
        items: rows.into_iter().map(PasskeyItem::from).collect(),
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{id}/passkeys/{passkey_id}",
    tag = "Admin",
    params(
        ("id" = i64, Path, description = "User ID"),
        ("passkey_id" = i64, Path, description = "Passkey ID")
    ),
    responses((status = 204))
)]
pub async fn admin_delete_user_passkey(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, passkey_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_user_passkey(&state.pool, passkey_id, id).await?;
    if !deleted {
        return Err(AppError::not_found("通行密钥不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{id}/passkeys",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = AdminClearPasskeysResponse))
)]
pub async fn admin_clear_user_passkeys(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AdminClearPasskeysResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let _target = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    let deleted = delete_all_user_passkeys(&state.pool, id).await?;
    Ok(Json(AdminClearPasskeysResponse { deleted }))
}
