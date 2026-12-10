use std::sync::Arc;

use reqwest::cookie::Jar;
use reqwest::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use url::Url;

use crate::error::{DeployError, Result};
use crate::models::{CreatedToken, JudgeNodeInfo, JudgeOverview, JudgeTokenInfo};

const USER_AGENT: &str = "HGOJ-Deploy/0.1";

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

impl AdminClient {
    pub async fn connect(base_url: &str) -> Result<Self> {
        let base = Url::parse(base_url)
            .map_err(|error| DeployError::config(format!("主控端地址无效: {error}")))?;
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
        let base = Url::parse(base_url)
            .map_err(|error| DeployError::config(format!("主控端地址无效: {error}")))?;
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_str(cookie)
                .map_err(|error| DeployError::config(format!("Cookie 无效: {error}")))?,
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
        let base = Url::parse(base_url)
            .map_err(|error| DeployError::config(format!("主控端地址无效: {error}")))?;
        let http = Client::builder()
            .no_proxy()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let url = base
            .join("/api/v1/auth/device/start")
            .map_err(|error| DeployError::config(format!("API 路径无效: {error}")))?;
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
        let base = Url::parse(base_url)
            .map_err(|error| DeployError::config(format!("主控端地址无效: {error}")))?;
        let jar = Arc::new(Jar::default());
        let http = Client::builder()
            .no_proxy()
            .cookie_provider(jar)
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let url = base
            .join("/api/v1/auth/device/token")
            .map_err(|error| DeployError::config(format!("API 路径无效: {error}")))?;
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
            return Err(DeployError::other("设备授权成功但未返回会话 Cookie"));
        }
        Ok(DeviceLoginPoll::Approved(client))
    }

    fn endpoint(&self, path: &str) -> Result<Url> {
        self.base
            .join(path)
            .map_err(|error| DeployError::config(format!("API 路径无效: {error}")))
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
        let body = body.ok_or_else(|| DeployError::other("创建令牌返回空响应"))?;
        let raw_token = body
            .get("raw_token")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let token = parse_token(body.get("token").cloned().unwrap_or(Value::Null))?;
        if raw_token.is_empty() {
            return Err(DeployError::other("创建令牌响应缺少 raw_token"));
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

fn api_error(status: StatusCode, body: &Value) -> DeployError {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return DeployError::Api {
            code: "rate_limited".into(),
            message: "HGOJ API 请求过于频繁（429）。通常是登录重试次数过多，请等待约 1 分钟后重试；若持续，请确认管理员密码与现有实例一致。".into(),
        };
    }
    let code = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("http_error");
    let message = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_else(|| status.canonical_reason().unwrap_or("请求失败"));
    DeployError::Api {
        code: code.to_string(),
        message: message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_rate_limit_status() {
        let error = api_error(StatusCode::TOO_MANY_REQUESTS, &json!({}));
        match error {
            DeployError::Api { code, message } => {
                assert_eq!(code, "rate_limited");
                assert!(message.contains("429"));
            }
            other => panic!("unexpected error: {other}"),
        }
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
                "token": { "id": 7, "name": name, "token_prefix": "hgoj_j_123456", "is_active": true, "last_used_at": null, "created_at": "2026-12-08T00:00:00Z" },
                "raw_token": "hgoj_j_1234567890"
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
        let created = client.create_token("本机判题").await.expect("token");
        assert_eq!(created.raw_token, "hgoj_j_1234567890");
        client.revoke_token(7).await.expect("revoke");
        handle.abort();
    }
}
