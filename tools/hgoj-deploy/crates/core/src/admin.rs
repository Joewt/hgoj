use std::sync::Arc;

use reqwest::cookie::Jar;
use reqwest::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use url::Url;

use crate::error::{AppError, Result};
use crate::models::{CreatedToken, JudgeNodeInfo, JudgeOverview, JudgeTokenInfo};

const USER_AGENT: &str = "HGOJ-Deploy/0.3";

pub struct AdminClient {
    http: Client,
    base: Url,
    csrf: String,
    user: Option<String>,
    cookie: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLoginStart {
    #[serde(rename = "deviceCode", alias = "device_code")]
    pub device_code: String,
    #[serde(rename = "userCode", alias = "user_code")]
    pub user_code: String,
    #[serde(rename = "verificationPath", alias = "verification_path")]
    pub verification_path: String,
    #[serde(rename = "expiresIn", alias = "expires_in")]
    pub expires_in: i64,
    pub interval: u32,
}

pub enum DeviceLoginPoll {
    Pending,
    Approved(AdminClient),
}

fn parse_base(base_url: &str) -> Result<Url> {
    Url::parse(base_url).map_err(|error| {
        AppError::new("url.invalid", format!("Invalid master server URL: {error}"))
            .with_param("error", error.to_string())
            .with_detail(base_url.to_string())
    })
}

fn parse_endpoint(base: &Url, path: &str) -> Result<Url> {
    base.join(path).map_err(|error| {
        AppError::new("url.invalid_api_path", format!("Invalid API path: {error}"))
            .with_param("error", error.to_string())
            .with_param("path", path.to_string())
    })
}

impl AdminClient {
    pub async fn connect(base_url: &str) -> Result<Self> {
        let base = parse_base(base_url)?;
        let jar = Arc::new(Jar::default());
        let http = Client::builder()
            .no_proxy()
            .cookie_provider(jar)
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let mut client = Self {
            http,
            base,
            csrf: String::new(),
            user: None,
            cookie: None,
        };
        client.ensure_session().await?;
        Ok(client)
    }

    pub fn user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    pub fn csrf(&self) -> &str {
        &self.csrf
    }

    pub fn cookie(&self) -> Option<&str> {
        self.cookie.as_deref()
    }

    pub fn from_cookie(
        base_url: &str,
        cookie: &str,
        csrf: &str,
        user: Option<&str>,
    ) -> Result<Self> {
        let base = parse_base(base_url)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_str(cookie).map_err(|error| {
                AppError::new(
                    "auth.invalid_cookie",
                    format!("Invalid session cookie: {error}"),
                )
                .with_param("error", error.to_string())
            })?,
        );
        let http = Client::builder()
            .no_proxy()
            .default_headers(headers)
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        Ok(Self {
            http,
            base,
            csrf: csrf.to_string(),
            user: user.map(str::to_string),
            cookie: Some(cookie.to_string()),
        })
    }

    fn capture_cookie(&mut self, headers: &HeaderMap) {
        for value in headers.get_all(SET_COOKIE) {
            let Ok(raw) = value.to_str() else { continue };
            let Some(pair) = raw.split(';').next() else {
                continue;
            };
            if pair.starts_with("hgoj_sid=") {
                self.cookie = Some(pair.trim().to_string());
            }
        }
    }

    pub async fn device_start(base_url: &str, client_name: &str) -> Result<DeviceLoginStart> {
        let base = parse_base(base_url)?;
        let http = Client::builder()
            .no_proxy()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let url = parse_endpoint(&base, "/api/v1/auth/device/start")?;
        let response = http
            .post(url)
            .json(&json!({ "client_name": client_name }))
            .send()
            .await?;
        let status = response.status();
        let body: Value = response.json().await?;
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        let value: DeviceLoginStart = serde_json::from_value(body)?;
        Ok(value)
    }

    pub async fn device_poll(base_url: &str, device_code: &str) -> Result<DeviceLoginPoll> {
        let base = parse_base(base_url)?;
        let jar = Arc::new(Jar::default());
        let http = Client::builder()
            .no_proxy()
            .cookie_provider(jar)
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let url = parse_endpoint(&base, "/api/v1/auth/device/token")?;
        let response = http
            .post(url)
            .json(&json!({ "device_code": device_code }))
            .send()
            .await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body: Value = response.json().await?;
        if status == StatusCode::ACCEPTED {
            return Ok(DeviceLoginPoll::Pending);
        }
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        let mut client = Self {
            http,
            base,
            csrf: body
                .get("csrf_token")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            user: body
                .get("user")
                .and_then(|user| user.get("username"))
                .and_then(Value::as_str)
                .map(str::to_string),
            cookie: None,
        };
        client.capture_cookie(&headers);
        if client.cookie.is_none() {
            return Err(AppError::new(
                "admin.device_missing_cookie",
                "Device authorization succeeded but no session cookie was returned",
            ));
        }
        Ok(DeviceLoginPoll::Approved(client))
    }

    fn endpoint(&self, path: &str) -> Result<Url> {
        parse_endpoint(&self.base, path)
    }

    async fn ensure_session(&mut self) -> Result<()> {
        let response = self
            .http
            .get(self.endpoint("/api/v1/auth/me")?)
            .send()
            .await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body: Value = response.json().await?;
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        self.capture_cookie(&headers);
        self.csrf = body
            .get("csrf_token")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.user = body
            .get("user")
            .and_then(|user| user.get("username"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(())
    }

    pub async fn login(&mut self, identifier: &str, password: &str) -> Result<()> {
        let body = json!({ "identifier": identifier, "password": password });
        let response = self
            .http
            .post(self.endpoint("/api/v1/auth/login")?)
            .header("X-CSRF-Token", &self.csrf)
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body: Value = response.json().await?;
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        self.capture_cookie(&headers);
        self.csrf = body
            .get("csrf_token")
            .and_then(Value::as_str)
            .unwrap_or(&self.csrf)
            .to_string();
        self.user = body
            .get("user")
            .and_then(|user| user.get("username"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(())
    }

    async fn get_json(&self, path: &str) -> Result<Value> {
        let response = self.http.get(self.endpoint(path)?).send().await?;
        let status = response.status();
        let body: Value = response.json().await?;
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        Ok(body)
    }

    async fn send_json(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Option<Value>> {
        let mut request = self
            .http
            .request(method, self.endpoint(path)?)
            .header("X-CSRF-Token", &self.csrf);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await?;
        let status = response.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        let body: Value = response.json().await?;
        if !status.is_success() {
            return Err(api_error(status, &body));
        }
        Ok(Some(body))
    }

    pub async fn overview(&self) -> Result<JudgeOverview> {
        let body = self.get_json("/api/v1/admin/judges/overview").await?;
        let nodes: Vec<JudgeNodeInfo> = serde_json::from_value(
            body.get("nodes")
                .cloned()
                .unwrap_or(Value::Array(Vec::new())),
        )?;
        Ok(JudgeOverview {
            nodes_online: body
                .get("nodes_online")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            nodes_draining: body
                .get("nodes_draining")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            nodes_offline: body
                .get("nodes_offline")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            total_concurrency: body
                .get("total_concurrency")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
            active_slots: body
                .get("active_slots")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
            nodes,
            generated_at: body
                .get("generated_at")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }

    pub async fn list_tokens(&self) -> Result<Vec<JudgeTokenInfo>> {
        let body = self.get_json("/api/v1/admin/judge-tokens").await?;
        let rows: Vec<Value> = serde_json::from_value(body)?;
        rows.into_iter().map(parse_token).collect()
    }

    pub async fn create_token(&self, name: &str) -> Result<CreatedToken> {
        let body = self
            .send_json(
                reqwest::Method::POST,
                "/api/v1/admin/judge-tokens",
                Some(json!({ "name": name })),
            )
            .await?;
        let body = body.ok_or_else(|| {
            AppError::new(
                "admin.token_empty_response",
                "Creating a judge token returned an empty response",
            )
        })?;
        let raw_token = body
            .get("raw_token")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let token = parse_token(body.get("token").cloned().unwrap_or(Value::Null))?;
        if raw_token.is_empty() {
            return Err(AppError::new(
                "admin.token_missing_raw",
                "Creating a judge token response did not include raw_token",
            ));
        }
        Ok(CreatedToken { token, raw_token })
    }

    pub async fn revoke_token(&self, id: i64) -> Result<()> {
        self.send_json(
            reqwest::Method::DELETE,
            &format!("/api/v1/admin/judge-tokens/{id}"),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn disconnect_node(&self, node_id: &str, reason: &str) -> Result<()> {
        self.send_json(
            reqwest::Method::POST,
            &format!("/api/v1/admin/judges/{node_id}/disconnect"),
            Some(json!({ "reason": reason })),
        )
        .await?;
        Ok(())
    }
}

fn parse_token(value: Value) -> Result<JudgeTokenInfo> {
    let token = serde_json::from_value::<JudgeTokenInfo>(value)?;
    Ok(token)
}

fn api_error(status: StatusCode, body: &Value) -> AppError {
    let backend_code = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("http_error");
    let raw_message = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (code, fallback) = if status == StatusCode::TOO_MANY_REQUESTS {
        (
            "rate_limited".to_string(),
            "HGOJ API rate limit exceeded (429). Wait about 1 minute and retry; if it persists, verify the admin password matches the existing instance.".to_string(),
        )
    } else {
        let fallback = match backend_code {
            "captcha_invalid" => "Captcha verification is required".to_string(),
            "invalid_credentials" => "Invalid username or password".to_string(),
            "account_disabled" => "This account has been disabled".to_string(),
            "csrf_invalid" => "CSRF token is invalid or expired".to_string(),
            "forbidden" => "Permission denied".to_string(),
            "unauthorized" => "Authentication is required".to_string(),
            "http_error" => format!("HGOJ API request failed (HTTP {})", status.as_u16()),
            _ if !raw_message.is_empty() && raw_message.is_ascii() => raw_message.to_string(),
            _ => format!("HGOJ API request failed: {backend_code}"),
        };
        (backend_code.to_string(), fallback)
    };
    let mut error = AppError::api(code, fallback).with_param("status", status.as_u16());
    if !raw_message.is_empty() && raw_message != error.message() {
        error = error.with_detail(raw_message.to_string());
    }
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_rate_limit_status() {
        let error = api_error(StatusCode::TOO_MANY_REQUESTS, &json!({}));
        assert_eq!(error.code(), "api.rate_limited");
        assert_eq!(error.api_code(), Some("rate_limited"));
        assert!(error.message().contains("429"));
        assert_eq!(error.params()["status"], 429);
    }

    #[test]
    fn maps_backend_error_code_with_english_fallback() {
        let error = api_error(
            StatusCode::BAD_REQUEST,
            &json!({ "code": "captcha_invalid", "message": "\u{8bf7}\u{5b8c}\u{6210}\u{9a8c}\u{8bc1}\u{7801}" }),
        );
        assert_eq!(error.code(), "api.captcha_invalid");
        assert_eq!(error.message(), "Captcha verification is required");
        assert_eq!(
            error.detail(),
            Some("\u{8bf7}\u{5b8c}\u{6210}\u{9a8c}\u{8bc1}\u{7801}")
        );
    }

    use axum::http::HeaderMap;
    use axum::response::IntoResponse;
    use axum::{
        extract::State,
        routing::{delete, get, post},
        Json, Router,
    };
    use std::sync::Arc;

    #[derive(Clone, Default)]
    struct MockState {
        csrf: Arc<tokio::sync::Mutex<String>>,
    }

    async fn me(State(state): State<MockState>) -> impl axum::response::IntoResponse {
        let csrf = state.csrf.lock().await.clone();
        (
            [(
                axum::http::header::SET_COOKIE,
                "hgoj_sid=test-session; Path=/; HttpOnly",
            )],
            Json(json!({ "csrf_token": csrf, "user": null })),
        )
    }

    async fn login(
        State(state): State<MockState>,
        headers: HeaderMap,
    ) -> impl axum::response::IntoResponse {
        let provided = headers
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        let expected = state.csrf.lock().await.clone();
        if provided != expected {
            return (
                axum::http::StatusCode::FORBIDDEN,
                Json(json!({ "code": "csrf_invalid", "message": "bad csrf" })),
            )
                .into_response();
        }
        let next = "csrf-next".to_string();
        *state.csrf.lock().await = next.clone();
        Json(json!({ "csrf_token": next, "user": { "username": "admin" } })).into_response()
    }

    async fn create_token(Json(body): Json<Value>) -> impl axum::response::IntoResponse {
        let name = body.get("name").and_then(Value::as_str).unwrap_or("judge");
        (
            axum::http::StatusCode::CREATED,
            Json(json!({
                "token": { "id": 7, "name": name, "token_prefix": "hgoj_jt_abc", "is_active": true, "last_used_at": null, "created_at": "2026-12-08T00:00:00Z" },
                "raw_token": "raw-token-value"
            })),
        )
    }

    async fn revoke() -> axum::http::StatusCode {
        axum::http::StatusCode::NO_CONTENT
    }

    #[tokio::test]
    async fn login_and_create_token() {
        let state = MockState {
            csrf: Arc::new(tokio::sync::Mutex::new("csrf-first".into())),
        };
        let app = Router::new()
            .route("/api/v1/auth/me", get(me))
            .route("/api/v1/auth/login", post(login))
            .route("/api/v1/admin/judge-tokens", post(create_token))
            .route("/api/v1/admin/judge-tokens/{id}", delete(revoke))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");
        let handle = tokio::spawn(async move { axum::serve(listener, app).await.expect("serve") });
        let base = format!("http://{addr}");
        let mut client = AdminClient::connect(&base).await.expect("connect");
        client.login("admin", "password").await.expect("login");
        let created = client.create_token("local judge").await.expect("token");
        assert_eq!(created.raw_token, "raw-token-value");
        client.revoke_token(7).await.expect("revoke");
        handle.abort();
    }
}
