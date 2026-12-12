use crate::audit::{actor_from_user, record_auth_success, AuthAuditSpec};
use crate::auth_extract::{
    build_session_cookie, client_ip, load_session_context, require_user, session_meta_from_headers,
    verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::auth::{load_site_settings, UserInfo};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration as ChronoDuration, Utc};
use hgoj_db::device_auth::{
    approve_device_auth_request, create_device_auth_request, poll_and_consume_device_auth,
    purge_stale_device_auth_requests, ApproveDeviceAuthOutcome, ConsumeDeviceAuthOutcome,
    CreateDeviceAuthInput,
};
use hgoj_db::models::SiteSettings;
use hgoj_db::sessions::rotate_session_for_user_with_meta;
use hgoj_db::users::{find_by_id, touch_last_login};
use hgoj_domain::{AppError, ErrorBody, ErrorEnvelope};
use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tracing::warn;
use utoipa::ToSchema;

/// Device authorization request lifetime (10 minutes).
pub const DEVICE_AUTH_TTL_SECS: i64 = 600;
/// Recommended client polling interval in seconds.
pub const DEVICE_AUTH_POLL_INTERVAL_SECS: u32 = 3;

const USER_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeviceAuthStartRequest {
    /// Human-readable client label shown on the confirmation page (e.g. `HGOJ Desktop (macOS)`).
    pub client_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceAuthStartResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_path: String,
    pub expires_in: i64,
    pub interval: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeviceAuthApproveRequest {
    pub user_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceAuthApproveResponse {
    pub status: String,
    pub client_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeviceAuthTokenRequest {
    pub device_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceAuthTokenResponse {
    /// `"authorization_pending"` (HTTP 202) or `"approved"` (HTTP 200).
    pub status: String,
    pub user: Option<UserInfo>,
    pub csrf_token: Option<String>,
    pub site: Option<SiteSettings>,
}

pub fn sanitize_client_name(raw: Option<&str>) -> String {
    let cleaned: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        return "HGOJ Desktop".to_string();
    }
    let mut out = String::new();
    for ch in cleaned.chars() {
        if out.len() + ch.len_utf8() > 120 {
            break;
        }
        out.push(ch);
    }
    out
}

pub fn normalize_user_code(raw: &str) -> Option<String> {
    let stripped: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if stripped.len() != 8 || !stripped.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(format!("{}-{}", &stripped[..4], &stripped[4..]))
}

pub fn hash_device_code(device_code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(device_code.as_bytes());
    hex::encode(hasher.finalize())
}

fn generate_device_code() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn generate_user_code() -> String {
    let mut rng = rand::rng();
    let mut raw = [0u8; 8];
    for slot in &mut raw {
        let idx = rng.random_range(0..USER_CODE_ALPHABET.len());
        *slot = USER_CODE_ALPHABET[idx];
    }
    let s = std::str::from_utf8(&raw).expect("ascii alphabet");
    format!("{}-{}", &s[..4], &s[4..])
}

fn error_response(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code: code.to_string(),
                message: message.to_string(),
                details: None,
            },
        }),
    )
        .into_response()
}

/// Start a system-browser device authorization flow for desktop clients.
#[utoipa::path(
    post,
    path = "/api/v1/auth/device/start",
    tag = "Auth",
    request_body = DeviceAuthStartRequest,
    responses((status = 200, body = DeviceAuthStartResponse))
)]
pub async fn start_device_auth(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DeviceAuthStartRequest>,
) -> ApiResult<Json<DeviceAuthStartResponse>> {
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(&format!("device_start:{ip}"), 10, Duration::from_secs(60))
        .await?;

    // Best-effort cleanup of stale records without blocking the request path.
    if let Err(err) = purge_stale_device_auth_requests(&state.pool).await {
        warn!(error = %err, "failed to purge stale device_auth_requests");
    }

    let client_name = sanitize_client_name(req.client_name.as_deref());
    let expires_at = Utc::now() + ChronoDuration::seconds(DEVICE_AUTH_TTL_SECS);

    for _ in 0..5 {
        let device_code = generate_device_code();
        let device_code_hash = hash_device_code(&device_code);
        let user_code = generate_user_code();

        let input = CreateDeviceAuthInput {
            device_code_hash,
            user_code: user_code.clone(),
            client_name: client_name.clone(),
            ip_address: ip.clone(),
            expires_at,
        };

        match create_device_auth_request(&state.pool, &input).await {
            Ok(_) => {
                let verification_path = format!("/device-auth?code={user_code}");
                return Ok(Json(DeviceAuthStartResponse {
                    device_code,
                    user_code,
                    verification_path,
                    expires_in: DEVICE_AUTH_TTL_SECS,
                    interval: DEVICE_AUTH_POLL_INTERVAL_SECS,
                }));
            }
            Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => continue,
            Err(err) => return Err(AppError::from(err).into()),
        }
    }

    Err(AppError::Internal("failed to allocate unique device user_code".into()).into())
}

/// Approve a pending device authorization request from an authenticated browser session.
#[utoipa::path(
    post,
    path = "/api/v1/auth/device/approve",
    tag = "Auth",
    request_body = DeviceAuthApproveRequest,
    responses((status = 200, body = DeviceAuthApproveResponse))
)]
pub async fn approve_device_auth(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DeviceAuthApproveRequest>,
) -> ApiResult<Json<DeviceAuthApproveResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(
            &format!("device_approve:{}:{}", user.id, ip),
            20,
            Duration::from_secs(60),
        )
        .await?;

    let Some(user_code) = normalize_user_code(&req.user_code) else {
        return Err(
            AppError::bad_request("device_code_invalid", "授权码格式不正确，请核对后重试").into(),
        );
    };

    match approve_device_auth_request(&state.pool, &user_code, user.id).await? {
        ApproveDeviceAuthOutcome::Approved(row) => {
            record_auth_success(
                &state,
                &headers,
                AuthAuditSpec {
                    method: "POST",
                    action: "auth_device_approve",
                    operation: "device_approve",
                    route: "/api/v1/auth/device/approve",
                },
                actor_from_user(user),
                200,
                json!({ "client_name": &row.client_name }),
            )
            .await;
            Ok(Json(DeviceAuthApproveResponse {
                status: "approved".to_string(),
                client_name: row.client_name,
            }))
        }
        ApproveDeviceAuthOutcome::Expired => Err(AppError::bad_request(
            "device_code_expired",
            "授权码已过期，请在桌面端重新发起",
        )
        .into()),
        ApproveDeviceAuthOutcome::NotFound | ApproveDeviceAuthOutcome::AlreadyProcessed => {
            Err(AppError::bad_request("device_code_invalid", "授权码无效或已被使用").into())
        }
    }
}

/// Poll device authorization status and exchange an approved device code for a fresh session cookie.
#[utoipa::path(
    post,
    path = "/api/v1/auth/device/token",
    tag = "Auth",
    request_body = DeviceAuthTokenRequest,
    responses(
        (status = 200, description = "Approved and exchanged for a new desktop session", body = DeviceAuthTokenResponse),
        (status = 202, description = "Waiting for user confirmation in browser", body = DeviceAuthTokenResponse),
        (status = 400, description = "Invalid or already consumed device code", body = ErrorEnvelope),
        (status = 410, description = "Device code expired", body = ErrorEnvelope),
        (status = 429, description = "Polling too fast", body = ErrorEnvelope)
    )
)]
pub async fn exchange_device_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DeviceAuthTokenRequest>,
) -> ApiResult<Response> {
    let device_code = req.device_code.trim();
    if device_code.len() < 16 || device_code.len() > 256 {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "device_code_invalid",
            "设备授权凭证无效",
        ));
    }

    let hash = hash_device_code(device_code);
    let poll_key = format!("device_token:{}", &hash[..24]);
    if state
        .rate_limiter
        .check(&poll_key, 8, Duration::from_secs(15))
        .await
        .is_err()
    {
        return Ok(error_response(
            StatusCode::TOO_MANY_REQUESTS,
            "slow_down",
            "轮询过于频繁，请稍候再试",
        ));
    }

    // Secondary IP guard to prevent brute-forcing random device codes.
    let ip = client_ip(&headers);
    state
        .rate_limiter
        .check(
            &format!("device_token_ip:{ip}"),
            60,
            Duration::from_secs(60),
        )
        .await?;

    match poll_and_consume_device_auth(&state.pool, &hash).await? {
        ConsumeDeviceAuthOutcome::Pending => Ok((
            StatusCode::ACCEPTED,
            Json(DeviceAuthTokenResponse {
                status: "authorization_pending".to_string(),
                user: None,
                csrf_token: None,
                site: None,
            }),
        )
            .into_response()),
        ConsumeDeviceAuthOutcome::Expired => Ok(error_response(
            StatusCode::GONE,
            "device_code_expired",
            "授权已超时过期，请重新发起登录",
        )),
        ConsumeDeviceAuthOutcome::NotFound | ConsumeDeviceAuthOutcome::AlreadyConsumed => {
            Ok(error_response(
                StatusCode::BAD_REQUEST,
                "device_code_invalid",
                "授权凭证无效或已被使用",
            ))
        }
        ConsumeDeviceAuthOutcome::Consumed(row) => {
            let Some(user_id) = row.user_id else {
                return Err(
                    AppError::Internal("approved device auth missing user_id".into()).into(),
                );
            };
            let Some(user) = find_by_id(&state.pool, user_id).await? else {
                return Err(AppError::unauthorized("账号不存在或已失效").into());
            };
            if !user.is_active {
                return Err(AppError::forbidden("account_disabled", "账号已被禁用").into());
            }

            touch_last_login(&state.pool, user.id).await?;
            // Issue a brand-new independent session for the desktop client (do not touch browser session).
            let meta = session_meta_from_headers(&headers, "device_auth", true);
            let new_session =
                rotate_session_for_user_with_meta(&state.pool, None, user.id, &meta).await?;
            let site = load_site_settings(&state).await?;

            let body = DeviceAuthTokenResponse {
                status: "approved".to_string(),
                user: Some(UserInfo::with_site(&user, &site)),
                csrf_token: Some(new_session.csrf_token.clone()),
                site: Some(site),
            };

            let mut resp = (StatusCode::OK, Json(body)).into_response();
            resp.headers_mut().insert(
                header::SET_COOKIE,
                build_session_cookie(&new_session.id, state.cookie_secure),
            );
            Ok(resp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_client_name_cleans_controls_and_truncates() {
        assert_eq!(sanitize_client_name(None), "HGOJ Desktop");
        assert_eq!(sanitize_client_name(Some("   \n\t ")), "HGOJ Desktop");
        assert_eq!(
            sanitize_client_name(Some("HGOJ\r\n Desktop (macOS)")),
            "HGOJ Desktop (macOS)"
        );
        let long = "A".repeat(200);
        assert_eq!(sanitize_client_name(Some(&long)).len(), 120);
    }

    #[test]
    fn normalize_user_code_formats_and_rejects_invalid_inputs() {
        assert_eq!(
            normalize_user_code("abcd-efgh").as_deref(),
            Some("ABCD-EFGH")
        );
        assert_eq!(
            normalize_user_code("  ab cd ef gh ").as_deref(),
            Some("ABCD-EFGH")
        );
        assert_eq!(normalize_user_code("SHORT"), None);
        assert_eq!(normalize_user_code("ABCD-EFG!"), None);
        assert_eq!(normalize_user_code("ABCDEFGHI"), None);
    }

    #[test]
    fn generate_user_code_matches_format_and_alphabet() {
        for _ in 0..32 {
            let code = generate_user_code();
            assert_eq!(code.len(), 9);
            assert_eq!(&code[4..5], "-");
            let stripped: String = code.chars().filter(|&c| c != '-').collect();
            assert_eq!(stripped.len(), 8);
            assert!(stripped.bytes().all(|b| USER_CODE_ALPHABET.contains(&b)));
            assert_eq!(normalize_user_code(&code).as_deref(), Some(code.as_str()));
        }
    }

    #[test]
    fn hash_device_code_produces_64_hex_chars() {
        let h = hash_device_code("sample-device-code-1234567890");
        assert_eq!(h.len(), 64);
        assert!(h.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(h, hash_device_code("sample-device-code-1234567890"));
        assert_ne!(h, hash_device_code("sample-device-code-different"));
    }
}
