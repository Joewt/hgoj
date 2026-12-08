//! 本机回环反代（加固版）：
//! - 所有上游会话 Cookie（hgoj_sid）只存于 Rust 进程内存，绝不回传 WebView；
//! - 转发前彻底剥离客户端 Cookie（含本地 hgoj_desktop_auth）、Origin、Referer、Host、
//!   Accept-Encoding 及 hop-by-hop 头，再注入上游 Cookie jar；
//! - 拒绝路径穿越（.. / %2e%2e / \），限制请求体 64 MB，支持流式 SSE 与大文件下载；
//! - 支持运行时热切换 upstream（自动清空旧会话）；
//! - 捕获 POST /api/v1/submissions 成功响应的 submission id 通知后台判题提醒器。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, HeaderValue, Request, Response, StatusCode, header};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, mpsc};

use crate::logging::DesktopLogger;
use crate::settings::validate_upstream;

pub const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024;
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

const HOP_BY_HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-connection",
    "transfer-encoding",
    "upgrade",
    "content-length",
    "te",
    "trailer",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckResult {
    pub ok: bool,
    pub upstream: String,
    pub site_version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubmissionDetailBrief {
    pub id: i64,
    pub problem_id: i64,
    #[serde(default)]
    pub problem_title: String,
    #[serde(default)]
    pub status: String,
    pub result: Option<String>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    #[serde(default)]
    pub is_masked: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContestBrief {
    pub id: i64,
    pub title: String,
    pub start_at: chrono::DateTime<chrono::Utc>,
    pub end_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Deserialize)]
struct ContestsPage {
    #[serde(default)]
    items: Vec<ContestBrief>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SseSubmissionEvent {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
    pub result: Option<String>,
}

pub struct Proxy {
    upstream: RwLock<String>,
    client: reqwest::Client,
    stream_client: reqwest::Client,
    cookies: Mutex<HashMap<String, String>>,
    logger: Arc<DesktopLogger>,
    submission_tx: RwLock<Option<mpsc::UnboundedSender<i64>>>,
}

impl Proxy {
    pub fn new(upstream: impl Into<String>, logger: Arc<DesktopLogger>) -> Arc<Self> {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("HGOJ-Desktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("reqwest client");
        let stream_client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("HGOJ-Desktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("reqwest stream client");

        Arc::new(Self {
            upstream: RwLock::new(upstream.into().trim_end_matches('/').to_string()),
            client,
            stream_client,
            cookies: Mutex::new(HashMap::new()),
            logger,
            submission_tx: RwLock::new(None),
        })
    }

    pub fn set_submission_notifier(&self, tx: mpsc::UnboundedSender<i64>) {
        *self.submission_tx.write().expect("submission_tx lock") = Some(tx);
    }

    pub fn upstream(&self) -> String {
        self.upstream.read().expect("upstream read").clone()
    }

    /// 热切换服务器地址并清空旧会话 Cookie（无需重启应用）。
    pub async fn set_upstream(&self, raw: &str) -> Result<String, String> {
        let valid = validate_upstream(raw)?;
        {
            let mut w = self.upstream.write().expect("upstream write");
            *w = valid.clone();
        }
        self.clear_session().await;
        self.logger
            .info("proxy", &format!("upstream switched upstream={valid}"));
        Ok(valid)
    }

    pub async fn clear_session(&self) {
        self.cookies.lock().await.clear();
    }

    pub async fn cookie_header(&self) -> Option<String> {
        let jar = self.cookies.lock().await;
        if jar.is_empty() {
            None
        } else {
            Some(
                jar.iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        }
    }

    async fn absorb(&self, headers: &HeaderMap) {
        let values: Vec<String> = headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
            .collect();
        if values.is_empty() {
            return;
        }
        let mut jar = self.cookies.lock().await;
        for raw in values {
            let pair = raw.split(';').next().unwrap_or("").trim();
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let lower = raw.to_ascii_lowercase();
            let expired = lower.contains("max-age=0")
                || value.is_empty()
                || lower.contains("expires=thu, 01 jan 1970");
            if expired {
                jar.remove(name.trim());
            } else {
                jar.insert(name.trim().to_string(), value.trim().to_string());
            }
        }
    }

    pub async fn forward_http(&self, req: Request<Body>) -> Response<Body> {
        let started = Instant::now();
        let method_str = req.method().to_string();
        let path_str = req
            .uri()
            .path_and_query()
            .map(|p| p.as_str().to_string())
            .unwrap_or_else(|| "/".to_string());

        if let Err(err) = validate_api_path(&path_str) {
            self.logger
                .warn("proxy", &format!("rejected path={path_str}: {err}"));
            return json_error(StatusCode::BAD_REQUEST, "bad_path", &err);
        }

        let is_submit_create =
            req.method() == axum::http::Method::POST && req.uri().path() == "/api/v1/submissions";

        match self.forward_inner(req, &path_str, is_submit_create).await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let ms = started.elapsed().as_millis();
                self.logger.debug(
                    "proxy",
                    &format!("method={method_str} path={path_str} status={status} ms={ms}"),
                );
                resp
            }
            Err(ProxyErr {
                status,
                code,
                message,
                detail,
            }) => {
                self.logger.warn(
                    "proxy",
                    &format!(
                        "method={method_str} path={path_str} status={} code={code} detail={detail}",
                        status.as_u16()
                    ),
                );
                json_error(status, code, &message)
            }
        }
    }

    async fn forward_inner(
        &self,
        req: Request<Body>,
        path_and_query: &str,
        is_submit_create: bool,
    ) -> Result<Response<Body>, ProxyErr> {
        let (parts, body) = req.into_parts();
        let method =
            reqwest::Method::from_bytes(parts.method.as_str().as_bytes()).map_err(|e| {
                ProxyErr::new(
                    StatusCode::BAD_REQUEST,
                    "bad_method",
                    "不支持的 HTTP 方法",
                    e.to_string(),
                )
            })?;

        let upstream = self.upstream();
        if validate_upstream(&upstream).is_err() {
            return Err(ProxyErr::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_upstream",
                "服务器地址配置非法",
                upstream,
            ));
        }
        let url = format!("{upstream}{path_and_query}");

        let bytes = to_bytes(body, MAX_UPLOAD_BYTES).await.map_err(|e| {
            ProxyErr::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "body_too_large",
                "请求体超过 64 MB 限制",
                e.to_string(),
            )
        })?;

        let cookie = self.cookie_header().await;

        let mut out = self.client.request(method, &url);
        for (name, value) in parts.headers.iter() {
            let name_lower = name.as_str().to_ascii_lowercase();
            if matches!(
                name_lower.as_str(),
                "host" | "origin" | "referer" | "cookie" | "accept-encoding" | "x-hgoj-desktop"
            ) || HOP_BY_HOP.contains(&name_lower.as_str())
            {
                continue;
            }
            out = out.header(name.as_str(), value.as_bytes());
        }
        if let Some(c) = cookie {
            out = out.header(reqwest::header::COOKIE, c);
        }
        if !bytes.is_empty() {
            out = out.body(bytes.to_vec());
        }

        // Large multipart uploads may take longer than 30 s before receiving first response byte.
        let is_large_upload = bytes.len() > 1024 * 1024;
        let send_fut = out.send();
        let resp = if is_large_upload {
            send_fut.await.map_err(classify_reqwest_error)?
        } else {
            tokio::time::timeout(FIRST_BYTE_TIMEOUT, send_fut)
                .await
                .map_err(|_| {
                    ProxyErr::new(
                        StatusCode::GATEWAY_TIMEOUT,
                        "upstream_timeout",
                        "上游服务器响应超时",
                        "first-byte timeout (30s)".to_string(),
                    )
                })?
                .map_err(classify_reqwest_error)?
        };

        let status = resp.status();
        let resp_headers = resp.headers().clone();
        self.absorb(&resp_headers).await;

        let mut builder = Response::builder().status(status);
        for (name, value) in resp_headers.iter() {
            let name_lower = name.as_str().to_ascii_lowercase();
            if name_lower == "set-cookie" || HOP_BY_HOP.contains(&name_lower.as_str()) {
                continue;
            }
            if let Ok(hv) = HeaderValue::from_bytes(value.as_bytes()) {
                builder = builder.header(name.as_str(), hv);
            }
        }

        if is_submit_create && status.is_success() {
            let payload = resp.bytes().await.map_err(classify_reqwest_error)?;
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&payload)
                && let Some(sub_id) = val.get("id").and_then(|v| v.as_i64())
                && let Some(tx) = self.submission_tx.read().expect("submission_tx").as_ref()
            {
                let _ = tx.send(sub_id);
            }
            return builder.body(Body::from(payload)).map_err(|e| {
                ProxyErr::new(
                    StatusCode::BAD_GATEWAY,
                    "upstream_unreachable",
                    "响应装配失败",
                    e.to_string(),
                )
            });
        }

        let stream = resp.bytes_stream();
        let body = Body::from_stream(
            stream.map(|chunk| chunk.map_err(|e| std::io::Error::other(e.to_string()))),
        );
        builder.body(body).map_err(|e| {
            ProxyErr::new(
                StatusCode::BAD_GATEWAY,
                "upstream_unreachable",
                "响应流构建失败",
                e.to_string(),
            )
        })
    }

    /// 校验候选服务器地址（5 s 超时，/api/v1/health 必须返回 status == ok），并探测站点版本。
    pub async fn check_upstream_health(&self, raw_upstream: &str) -> HealthCheckResult {
        let upstream = match validate_upstream(raw_upstream) {
            Ok(u) => u,
            Err(msg) => {
                return HealthCheckResult {
                    ok: false,
                    upstream: raw_upstream.to_string(),
                    site_version: None,
                    message: msg,
                };
            }
        };

        let health_url = format!("{upstream}/api/v1/health");
        let resp =
            match tokio::time::timeout(Duration::from_secs(5), self.client.get(&health_url).send())
                .await
            {
                Ok(Ok(r)) => r,
                Ok(Err(e)) => {
                    return HealthCheckResult {
                        ok: false,
                        upstream,
                        site_version: None,
                        message: format!("无法连接服务器: {e}"),
                    };
                }
                Err(_) => {
                    return HealthCheckResult {
                        ok: false,
                        upstream,
                        site_version: None,
                        message: "连接服务器超时（5 秒）".to_string(),
                    };
                }
            };

        if !resp.status().is_success() {
            return HealthCheckResult {
                ok: false,
                upstream,
                site_version: None,
                message: format!("健康检查失败（HTTP {}）", resp.status().as_u16()),
            };
        }

        let Ok(body) = resp.json::<serde_json::Value>().await else {
            return HealthCheckResult {
                ok: false,
                upstream,
                site_version: None,
                message: "服务器健康检查返回的不是有效 JSON".to_string(),
            };
        };

        if body.get("status").and_then(|v| v.as_str()) != Some("ok") {
            return HealthCheckResult {
                ok: false,
                upstream,
                site_version: None,
                message: "服务器健康状态非 ok".to_string(),
            };
        }

        let site_version = self.fetch_site_version_for(&upstream).await;
        HealthCheckResult {
            ok: true,
            upstream,
            site_version,
            message: "连接成功".to_string(),
        }
    }

    pub async fn fetch_site_version(&self) -> Option<String> {
        let upstream = self.upstream();
        self.fetch_site_version_for(&upstream).await
    }

    async fn fetch_site_version_for(&self, upstream: &str) -> Option<String> {
        let url = format!("{upstream}/api/openapi.json");
        let resp = tokio::time::timeout(Duration::from_secs(5), self.client.get(&url).send())
            .await
            .ok()?
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let doc: serde_json::Value = resp.json().await.ok()?;
        doc.get("info")
            .and_then(|i| i.get("version"))
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned)
    }

    pub async fn fetch_submission_detail(&self, id: i64) -> Option<SubmissionDetailBrief> {
        let url = format!("{}/api/v1/submissions/{id}", self.upstream());
        let mut req = self.client.get(&url);
        if let Some(c) = self.cookie_header().await {
            req = req.header(reqwest::header::COOKIE, c);
        }
        let resp = tokio::time::timeout(Duration::from_secs(8), req.send())
            .await
            .ok()?
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<SubmissionDetailBrief>().await.ok()
    }

    pub async fn fetch_contests_page(&self) -> Vec<ContestBrief> {
        let url = format!("{}/api/v1/contests?page=1&page_size=50", self.upstream());
        let mut req = self.client.get(&url);
        if let Some(c) = self.cookie_header().await {
            req = req.header(reqwest::header::COOKIE, c);
        }
        let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_secs(8), req.send()).await else {
            return Vec::new();
        };
        if !resp.status().is_success() {
            return Vec::new();
        }
        resp.json::<ContestsPage>()
            .await
            .map(|p| p.items)
            .unwrap_or_default()
    }

    /// 后台订阅单次提交 SSE（最多 10 分钟，指数退避重试 ≤ 3 次），结束后返回终态事件。
    pub async fn wait_submission_finished(&self, id: i64) -> Option<SseSubmissionEvent> {
        let deadline = Instant::now() + Duration::from_secs(600);
        for attempt in 0..=3u32 {
            if Instant::now() >= deadline {
                return None;
            }
            if attempt > 0 {
                let backoff = Duration::from_secs(1u64 << attempt.min(3));
                tokio::time::sleep(backoff).await;
            }

            let url = format!("{}/api/v1/submissions/{id}/events", self.upstream());
            let mut req = self.stream_client.get(&url);
            if let Some(c) = self.cookie_header().await {
                req = req.header(reqwest::header::COOKIE, c);
            }
            let Ok(resp) = req.send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }

            let mut stream = resp.bytes_stream();
            let mut buf = String::new();
            while let Ok(Some(item)) = tokio::time::timeout(
                deadline.saturating_duration_since(Instant::now()),
                stream.next(),
            )
            .await
            {
                let Ok(chunk) = item else {
                    break;
                };
                buf.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(pos) = buf.find("\n\n") {
                    let block: String = buf.drain(..pos + 2).collect();
                    for line in block.lines() {
                        let Some(data) = line.strip_prefix("data:") else {
                            continue;
                        };
                        let Ok(ev) = serde_json::from_str::<SseSubmissionEvent>(data.trim()) else {
                            continue;
                        };
                        if ev.status == "finished" || ev.status == "failed" {
                            return Some(ev);
                        }
                    }
                }
            }

            // Fallback poll once on disconnect in case finished happened during reconnect
            if let Some(detail) = self.fetch_submission_detail(id).await
                && (detail.status == "finished" || detail.status == "failed")
            {
                return Some(SseSubmissionEvent {
                    id: detail.id,
                    status: detail.status,
                    result: detail.result,
                });
            }
        }
        None
    }

    /// 接管同源 `/api/v1/...` 导出下载，流式写入本地下载目录（自动防重名）。
    pub async fn download_api_to_dir(
        &self,
        api_path_and_query: &str,
        target_dir: &Path,
    ) -> Result<PathBuf, String> {
        validate_api_path(api_path_and_query)?;
        tokio::fs::create_dir_all(target_dir)
            .await
            .map_err(|e| format!("创建下载目录失败: {e}"))?;

        let url = format!("{}{}", self.upstream(), api_path_and_query);
        let mut req = self.stream_client.get(&url);
        if let Some(c) = self.cookie_header().await {
            req = req.header(reqwest::header::COOKIE, c);
        }
        let resp = req.send().await.map_err(|e| format!("下载请求失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("下载失败（HTTP {}）", resp.status().as_u16()));
        }

        let filename = extract_filename(resp.headers(), api_path_and_query);
        let dest = unique_file_path(target_dir, &filename);
        let mut file = tokio::fs::File::create(&dest)
            .await
            .map_err(|e| format!("创建目标文件失败: {e}"))?;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| format!("下载流中断: {e}"))?;
            file.write_all(&bytes)
                .await
                .map_err(|e| format!("写入文件失败: {e}"))?;
        }
        file.flush()
            .await
            .map_err(|e| format!("刷新文件失败: {e}"))?;
        Ok(dest)
    }
}

struct ProxyErr {
    status: StatusCode,
    code: &'static str,
    message: String,
    detail: String,
}

impl ProxyErr {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: impl Into<String>,
        detail: String,
    ) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            detail,
        }
    }
}

fn classify_reqwest_error(err: reqwest::Error) -> ProxyErr {
    if err.is_timeout() {
        ProxyErr::new(
            StatusCode::GATEWAY_TIMEOUT,
            "upstream_timeout",
            "上游服务器响应超时",
            err.to_string(),
        )
    } else {
        ProxyErr::new(
            StatusCode::BAD_GATEWAY,
            "upstream_unreachable",
            "无法连接到目标 HGOJ 服务器，请检查网络或服务器地址",
            err.to_string(),
        )
    }
}

pub fn json_error(status: StatusCode, code: &str, message: &str) -> Response<Body> {
    let body = serde_json::json!({
        "error": { "code": code, "message": message }
    });
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(Body::from(body.to_string()))
        .expect("json error response")
}

/// 严格拦截 `/api/*` 路径穿越或反斜杠注入。
pub fn validate_api_path(path_and_query: &str) -> Result<(), String> {
    let path = path_and_query.split('?').next().unwrap_or(path_and_query);
    if !path.starts_with("/api/") {
        return Err("仅允许转发 /api/ 路径".to_string());
    }
    let lower = path.to_ascii_lowercase();
    if path.contains('\\')
        || lower.contains("%5c")
        || lower.contains("%2e%2e")
        || path.split('/').any(|seg| seg == "..")
    {
        return Err("检测到非法路径穿越字符".to_string());
    }
    Ok(())
}

fn extract_filename(headers: &HeaderMap, path_and_query: &str) -> String {
    if let Some(cd) = headers
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
    {
        for part in cd.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed
                .strip_prefix("filename=")
                .or_else(|| trimmed.strip_prefix("FILENAME="))
            {
                let cleaned = sanitize_filename(val.trim_matches('"').trim_matches('\''));
                if !cleaned.is_empty() {
                    return cleaned;
                }
            }
        }
    }
    let path = path_and_query.split('?').next().unwrap_or("download");
    let fallback = path
        .rsplit('/')
        .find(|s| !s.is_empty())
        .unwrap_or("hgoj-download");
    sanitize_filename(fallback)
}

fn sanitize_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .collect();
    let trimmed = clean.trim().trim_matches('.');
    if trimmed.is_empty() {
        "hgoj-download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn unique_file_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("hgoj-download");
    let ext = path.extension().and_then(|s| s.to_str());
    for idx in 1..1000 {
        let next_name = match ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let next = dir.join(next_name);
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}-{}.bin", chrono::Utc::now().timestamp()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_api_path_blocks_traversal_and_non_api_paths() {
        assert!(validate_api_path("/api/v1/problems?page=1").is_ok());
        assert!(validate_api_path("/api/openapi.json").is_ok());
        assert!(validate_api_path("/api/v1/../../etc/passwd").is_err());
        assert!(validate_api_path("/api/v1/%2e%2e/secret").is_err());
        assert!(validate_api_path("/api/v1\\foo").is_err());
        assert!(validate_api_path("/etc/passwd").is_err());
    }

    #[test]
    fn sanitize_filename_strips_dangerous_chars() {
        assert_eq!(sanitize_filename("../scoreboard.csv"), "scoreboard.csv");
        assert_eq!(sanitize_filename("a/b\\c:d.zip"), "abcd.zip");
        assert_eq!(sanitize_filename("..."), "hgoj-download.bin");
    }
}
