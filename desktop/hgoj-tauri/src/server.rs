//! 进程内 axum 回环服务器装配：
//! - `/__desktop_auth`：校验一次性引导令牌，写入 HttpOnly 本地代理 Cookie 并 302；
//! - `/api/*`：本地代理 Cookie + Origin 校验后透传至 `Proxy`；
//! - `/healthz`：本地健康探针（受本地代理 Cookie 保护）；
//! - `/__desktop/{onboarding,settings}`：纯静态外壳页；
//! - `/__desktop_ipc/activate`：单实例二次拉起唤醒接口（独立 IPC 令牌校验）；
//! - 静态前端资源（`/assets/*` immutable、`index.html` 与 SPA fallback `no-cache`）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderValue, Request, Response, StatusCode, header};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use crate::auth::{LocalAuthState, constant_time_str_eq, sanitize_next_path};
use crate::logging::DesktopLogger;
use crate::proxy::{Proxy, json_error};
use crate::settings::SettingsStore;
use crate::toolchains::ToolchainManager;
use crate::workspace::WorkspaceManager;
use crate::ws::{ws_dap_handler, ws_lsp_handler, ws_pty_handler};

const ONBOARDING_HTML: &str = include_str!("../assets/onboarding.html");
const SETTINGS_HTML: &str = include_str!("../assets/settings.html");

#[derive(Clone)]
pub struct ServerState {
    pub auth: Arc<LocalAuthState>,
    pub proxy: Arc<Proxy>,
    pub logger: Arc<DesktopLogger>,
    pub toolchains: Arc<ToolchainManager>,
    pub workspaces: Arc<WorkspaceManager>,
    pub settings: Option<Arc<SettingsStore>>,
    pub dist_dir: PathBuf,
    pub ipc_secret: String,
    pub activate_tx: Option<mpsc::UnboundedSender<Vec<String>>>,
}

#[derive(Debug, Deserialize)]
struct ActivatePayload {
    secret: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Debug, Serialize)]
struct HealthzResponse {
    ok: bool,
    upstream: String,
    version: &'static str,
}

pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/__desktop_auth", get(desktop_auth_bootstrap))
        .route("/__desktop/onboarding", get(serve_onboarding_html))
        .route("/__desktop/settings", get(serve_settings_html))
        .route("/__desktop_ipc/activate", post(handle_ipc_activate))
        .route("/desktop/ws/pty", get(ws_pty_handler))
        .route("/desktop/ws/lsp", get(ws_lsp_handler))
        .route("/desktop/ws/dap", get(ws_dap_handler))
        .route("/healthz", get(handle_healthz))
        .route("/api/{*path}", any(handle_api_proxy))
        .fallback(handle_static_and_spa)
        .with_state(state)
}

async fn desktop_auth_bootstrap(
    State(state): State<ServerState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response<Body> {
    let token = params.get("t").map(String::as_str).unwrap_or("");
    if !state.auth.consume_bootstrap_token(token) {
        state.logger.warn(
            "auth",
            "rejected invalid or replayed desktop bootstrap token",
        );
        return json_error(
            StatusCode::FORBIDDEN,
            "desktop_auth_invalid",
            "桌面引导令牌无效或已使用",
        );
    }

    let next = sanitize_next_path(params.get("next").map(String::as_str));
    let cookie = state.auth.build_set_cookie_header();

    Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, next)
        .header(header::SET_COOKIE, cookie)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::empty())
        .expect("bootstrap redirect")
}

async fn serve_onboarding_html() -> Response<Body> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(ONBOARDING_HTML))
        .expect("onboarding html")
}

async fn serve_settings_html() -> Response<Body> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(SETTINGS_HTML))
        .expect("settings html")
}

async fn handle_ipc_activate(
    State(state): State<ServerState>,
    Json(payload): Json<ActivatePayload>,
) -> StatusCode {
    if !constant_time_str_eq(&payload.secret, &state.ipc_secret) {
        return StatusCode::FORBIDDEN;
    }
    if let Some(tx) = &state.activate_tx {
        let _ = tx.send(payload.args);
    }
    StatusCode::NO_CONTENT
}

async fn handle_healthz(State(state): State<ServerState>, req: Request<Body>) -> Response<Body> {
    if let Err(err) = state.auth.verify_api_request(req.headers()) {
        state
            .logger
            .warn("auth", &format!("healthz rejected code={}", err.code()));
        return json_error(StatusCode::FORBIDDEN, err.code(), err.message());
    }
    let body = serde_json::to_string(&HealthzResponse {
        ok: true,
        upstream: state.proxy.upstream(),
        version: env!("CARGO_PKG_VERSION"),
    })
    .unwrap_or_else(|_| "{\"ok\":true}".to_string());
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(body))
        .expect("healthz response")
}

async fn handle_api_proxy(State(state): State<ServerState>, req: Request<Body>) -> Response<Body> {
    if let Err(err) = state.auth.verify_api_request(req.headers()) {
        let ua = req
            .headers()
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-");
        state.logger.warn(
            "auth",
            &format!(
                "api rejected path={} code={} ua={ua}",
                req.uri().path(),
                err.code()
            ),
        );
        return json_error(StatusCode::FORBIDDEN, err.code(), err.message());
    }
    state.proxy.forward_http(req).await
}

async fn handle_static_and_spa(
    State(state): State<ServerState>,
    req: Request<Body>,
) -> Response<Body> {
    let path = req.uri().path().to_string();
    let index_path = state.dist_dir.join("index.html");

    if !index_path.exists() {
        return Response::builder()
            .status(StatusCode::SERVICE_UNAVAILABLE)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CACHE_CONTROL, "no-cache")
            .body(Body::from(
                "<!doctype html><meta charset=utf-8><title>HGOJ Desktop</title>\
                 <body style='font-family:system-ui;padding:48px'>\
                 <h2>前端资源缺失</h2><p>请运行 <code>desktop/scripts/prepare-desktop.sh</code> 构建前端产物后重试。</p></body>",
            ))
            .expect("missing dist response");
    }

    let is_hashed_asset = path.starts_with("/assets/");
    let service = ServeDir::new(&state.dist_dir).not_found_service(ServeFile::new(&index_path));
    let mut resp = match service.oneshot(req).await {
        Ok(r) => r.map(Body::new),
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from("static serve error"))
                .expect("static err");
        }
    };

    let cache_value = if is_hashed_asset && resp.status() == StatusCode::OK {
        "public, max-age=31536000, immutable"
    } else if path == "/" || path.ends_with(".html") || !path.contains('.') {
        "no-cache"
    } else {
        "public, max-age=3600"
    };
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache_value));
    resp
}
