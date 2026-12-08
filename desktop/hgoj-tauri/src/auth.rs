//! 本地回环代理鉴权：
//! 1. 启动/建窗时签发 32B 一次性引导令牌（60 s 有效、用后即废）；
//! 2. WebView 首屏访问 `/__desktop_auth?t=<token>&next=<path>`，换取 `HttpOnly; SameSite=Strict`
//!    本地代理 Cookie `hgoj_desktop_auth` 并 302 跳转；
//! 3. `/api/*` 与 `/healthz` 强制常量时间校验该 Cookie + Origin / Sec-Fetch-Site；
//! 4. `fetch`、3 处 `EventSource`（SSE）与 3 处 `window.open` 下载天然携带该 Cookie，
//!    且代理转发至上游前会彻底剥离，永不泄露给远端站点。

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::http::{HeaderMap, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::Rng;
use subtle::ConstantTimeEq;

pub const DESKTOP_AUTH_COOKIE_NAME: &str = "hgoj_desktop_auth";
const BOOTSTRAP_TTL: Duration = Duration::from_secs(60);
const WS_TICKET_TTL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalAuthError {
    OriginRejected,
    TokenInvalid,
}

impl LocalAuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::OriginRejected => "origin_rejected",
            Self::TokenInvalid => "desktop_auth_invalid",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::OriginRejected => "非法的本地请求来源",
            Self::TokenInvalid => "本地桌面代理鉴权失败",
        }
    }
}

pub struct LocalAuthState {
    local_origin: String,
    cookie_secret: String,
    bootstrap_tokens: Mutex<HashMap<String, Instant>>,
    ws_tickets: Mutex<HashMap<String, Instant>>,
}

impl LocalAuthState {
    pub fn new(port: u16) -> Self {
        Self {
            local_origin: format!("http://127.0.0.1:{port}"),
            cookie_secret: generate_secret_32(),
            bootstrap_tokens: Mutex::new(HashMap::new()),
            ws_tickets: Mutex::new(HashMap::new()),
        }
    }

    pub fn local_origin(&self) -> &str {
        &self.local_origin
    }

    pub fn cookie_secret(&self) -> &str {
        &self.cookie_secret
    }

    /// 签发一次性引导令牌，供新建 WebView 窗口首屏建立本地代理 Cookie。
    pub fn issue_bootstrap_token(&self) -> String {
        let token = generate_secret_32();
        let now = Instant::now();
        let mut guard = self.bootstrap_tokens.lock().expect("bootstrap_tokens lock");
        guard.retain(|_, exp| *exp > now);
        guard.insert(token.clone(), now + BOOTSTRAP_TTL);
        token
    }

    /// 常量时间校验并立即作废一次性引导令牌。
    pub fn consume_bootstrap_token(&self, provided: &str) -> bool {
        if provided.is_empty() {
            return false;
        }
        let now = Instant::now();
        let mut guard = self.bootstrap_tokens.lock().expect("bootstrap_tokens lock");
        guard.retain(|_, exp| *exp > now);

        let mut matched_key: Option<String> = None;
        for key in guard.keys() {
            if constant_time_str_eq(key, provided) {
                matched_key = Some(key.clone());
            }
        }
        if let Some(k) = matched_key {
            guard.remove(&k);
            true
        } else {
            false
        }
    }

    pub fn build_set_cookie_header(&self) -> String {
        format!(
            "{}={}; HttpOnly; SameSite=Strict; Path=/",
            DESKTOP_AUTH_COOKIE_NAME, self.cookie_secret
        )
    }

    /// 签发一次性 WebSocket 握手票据（30s 有效、用后即废），
    /// 解决 macOS WKWebView 在 `ws://127.0.0.1` 升级时不携带 `SameSite=Strict` Cookie 的兼容性问题。
    pub fn issue_ws_ticket(&self) -> String {
        let ticket = generate_secret_32();
        let now = Instant::now();
        let mut guard = self.ws_tickets.lock().expect("ws_tickets lock");
        guard.retain(|_, exp| *exp > now);
        guard.insert(ticket.clone(), now + WS_TICKET_TTL);
        ticket
    }

    pub fn consume_ws_ticket(&self, provided: &str) -> bool {
        if provided.is_empty() {
            return false;
        }
        let now = Instant::now();
        let mut guard = self.ws_tickets.lock().expect("ws_tickets lock");
        guard.retain(|_, exp| *exp > now);

        let mut matched_key: Option<String> = None;
        for key in guard.keys() {
            if constant_time_str_eq(key, provided) {
                matched_key = Some(key.clone());
            }
        }
        if let Some(k) = matched_key {
            guard.remove(&k);
            true
        } else {
            false
        }
    }

    /// 校验本地 WebSocket 握手：强制 Origin / Sec-Fetch-Site，并通过一次性票据或本地代理 Cookie 鉴权。
    pub fn verify_ws_request(
        &self,
        headers: &HeaderMap,
        ticket: Option<&str>,
    ) -> Result<(), LocalAuthError> {
        self.verify_origin_headers(headers)?;
        if let Some(t) = ticket
            && self.consume_ws_ticket(t)
        {
            return Ok(());
        }
        let Some(cookie_val) = extract_cookie(headers, DESKTOP_AUTH_COOKIE_NAME) else {
            return Err(LocalAuthError::TokenInvalid);
        };
        if !constant_time_str_eq(&cookie_val, &self.cookie_secret) {
            return Err(LocalAuthError::TokenInvalid);
        }
        Ok(())
    }

    fn verify_origin_headers(&self, headers: &HeaderMap) -> Result<(), LocalAuthError> {
        if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
            && !origin.eq_ignore_ascii_case(&self.local_origin)
        {
            return Err(LocalAuthError::OriginRejected);
        }

        if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok())
            && !matches!(
                site.to_ascii_lowercase().as_str(),
                "same-origin" | "none" | ""
            )
        {
            return Err(LocalAuthError::OriginRejected);
        }
        Ok(())
    }

    /// 校验 `/api/*` 与 `/healthz` 请求是否来自本应用的 WebView。
    pub fn verify_api_request(&self, headers: &HeaderMap) -> Result<(), LocalAuthError> {
        self.verify_origin_headers(headers)?;

        let Some(cookie_val) = extract_cookie(headers, DESKTOP_AUTH_COOKIE_NAME) else {
            return Err(LocalAuthError::TokenInvalid);
        };
        if !constant_time_str_eq(&cookie_val, &self.cookie_secret) {
            return Err(LocalAuthError::TokenInvalid);
        }
        Ok(())
    }
}

pub fn generate_secret_32() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn constant_time_str_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all(header::COOKIE) {
        let Ok(raw) = val.to_str() else {
            continue;
        };
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some((k, v)) = trimmed.split_once('=')
                && k.trim() == name
            {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// 校验引导跳转 `next` 参数：只允许站内相对路径，防开放重定向与头注入。
pub fn sanitize_next_path(next: Option<&str>) -> String {
    let Some(raw) = next else {
        return "/".to_string();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed.starts_with('/')
        || trimmed.starts_with("//")
        || trimmed.contains('\\')
        || trimmed.contains('\r')
        || trimmed.contains('\n')
    {
        return "/".to_string();
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn bootstrap_token_is_single_use() {
        let auth = LocalAuthState::new(12345);
        let tok = auth.issue_bootstrap_token();
        assert!(auth.consume_bootstrap_token(&tok));
        assert!(!auth.consume_bootstrap_token(&tok));
        assert!(!auth.consume_bootstrap_token("wrong"));
    }

    #[test]
    fn verify_api_request_checks_cookie_origin_and_fetch_site() {
        let auth = LocalAuthState::new(43210);
        let mut headers = HeaderMap::new();
        assert_eq!(
            auth.verify_api_request(&headers),
            Err(LocalAuthError::TokenInvalid)
        );

        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "foo=bar; {}={}",
                DESKTOP_AUTH_COOKIE_NAME,
                auth.cookie_secret()
            ))
            .unwrap(),
        );
        assert_eq!(auth.verify_api_request(&headers), Ok(()));

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:43210"),
        );
        assert_eq!(auth.verify_api_request(&headers), Ok(()));

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example"),
        );
        assert_eq!(
            auth.verify_api_request(&headers),
            Err(LocalAuthError::OriginRejected)
        );

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:43210"),
        );
        headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        assert_eq!(
            auth.verify_api_request(&headers),
            Err(LocalAuthError::OriginRejected)
        );
    }

    #[test]
    fn sanitize_next_path_blocks_open_redirects() {
        assert_eq!(sanitize_next_path(None), "/");
        assert_eq!(sanitize_next_path(Some("/problems/1")), "/problems/1");
        assert_eq!(
            sanitize_next_path(Some("/discussions?channel=general#comment-5")),
            "/discussions?channel=general#comment-5"
        );
        assert_eq!(sanitize_next_path(Some("https://evil.example")), "/");
        assert_eq!(sanitize_next_path(Some("//evil.example")), "/");
        assert_eq!(sanitize_next_path(Some("/a\r\nSet-Cookie: x")), "/");
    }

    #[test]
    fn verify_ws_request_accepts_single_use_ticket_and_rejects_replay() {
        let auth = LocalAuthState::new(43210);
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:43210"),
        );

        let ticket = auth.issue_ws_ticket();
        assert_eq!(auth.verify_ws_request(&headers, Some(&ticket)), Ok(()));
        // Replay must fail when no cookie is present
        assert_eq!(
            auth.verify_ws_request(&headers, Some(&ticket)),
            Err(LocalAuthError::TokenInvalid)
        );

        // Wrong origin must still be rejected even with a fresh ticket
        let fresh = auth.issue_ws_ticket();
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example"),
        );
        assert_eq!(
            auth.verify_ws_request(&headers, Some(&fresh)),
            Err(LocalAuthError::OriginRejected)
        );
    }
}
