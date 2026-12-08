//! 回环代理与本地鉴权集成测试（起本地假上游，无需外网）。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Response, StatusCode, header};
use axum::routing::{get, post};
use reqwest::Client;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use hgoj_tauri::auth::{DESKTOP_AUTH_COOKIE_NAME, LocalAuthState, generate_secret_32};
use hgoj_tauri::logging::DesktopLogger;
use hgoj_tauri::proxy::Proxy;
use hgoj_tauri::server::{ServerState, build_router};
use hgoj_tauri::toolchains::ToolchainManager;
use hgoj_tauri::workspace::WorkspaceManager;

async fn spawn_mock_upstream() -> (String, tokio::task::JoinHandle<()>) {
    let router = Router::new()
        .route(
            "/api/v1/health",
            get(|| async {
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"status":"ok","database":"ok"}"#))
                    .unwrap()
            }),
        )
        .route(
            "/api/openapi.json",
            get(|| async {
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"openapi":"3.1.0","info":{"version":"3.15.0"}}"#))
                    .unwrap()
            }),
        )
        .route(
            "/api/v1/auth/login",
            post(|| async {
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(
                        header::SET_COOKIE,
                        "hgoj_sid=upstream_secret_sid; HttpOnly; SameSite=Lax; Path=/; Secure",
                    )
                    .body(Body::from(r#"{"user":{"username":"alice"},"csrf_token":"csrf123"}"#))
                    .unwrap()
            }),
        )
        .route(
            "/api/v1/echo-headers",
            get(|headers: HeaderMap| async move {
                let cookie = headers
                    .get(header::COOKIE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let origin = headers
                    .get(header::ORIGIN)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let body = json!({ "cookie": cookie, "origin": origin }).to_string();
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body))
                    .unwrap()
            }),
        )
        .route(
            "/api/v1/submissions",
            post(|| async {
                Response::builder()
                    .status(StatusCode::CREATED)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"id":99,"status":"queued"}"#))
                    .unwrap()
            }),
        )
        .route(
            "/api/v1/submissions/99/events",
            get(|| async {
                let stream = futures_util::stream::iter(vec![
                    Ok::<_, std::io::Error>(axum::body::Bytes::from(
                        "event: status\ndata: {\"id\":99,\"status\":\"judging\"}\n\n",
                    )),
                    Ok(axum::body::Bytes::from(
                        "event: finished\ndata: {\"id\":99,\"status\":\"finished\",\"result\":\"AC\"}\n\n",
                    )),
                ]);
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(stream))
                    .unwrap()
            }),
        )
        .route(
            "/api/v1/contests/1/scoreboard/export",
            get(|| async {
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
                    .header(
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"contest-1.csv\"",
                    )
                    .body(Body::from("rank,username,solved\n1,alice,3\n"))
                    .unwrap()
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (format!("http://{addr}"), handle)
}

#[tokio::test]
async fn proxy_enforces_local_cookie_strips_it_upstream_streams_sse_and_downloads() {
    let (upstream, upstream_handle) = spawn_mock_upstream().await;

    let tmp_dir = std::env::temp_dir().join(format!("hgoj-proxy-int-{}", rand::random::<u64>()));
    let dist_dir = tmp_dir.join("dist");
    std::fs::create_dir_all(dist_dir.join("assets")).unwrap();
    std::fs::write(dist_dir.join("index.html"), "<html>ok</html>").unwrap();
    std::fs::write(dist_dir.join("assets/app.abc.js"), "console.log(1)").unwrap();

    let logger = Arc::new(DesktopLogger::new(tmp_dir.join("logs")));
    let proxy = Proxy::new(upstream.clone(), Arc::clone(&logger));
    let (sub_tx, mut sub_rx) = mpsc::unbounded_channel::<i64>();
    proxy.set_submission_notifier(sub_tx);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let auth = Arc::new(LocalAuthState::new(port));
    let bootstrap_token = auth.issue_bootstrap_token();

    let toolchains = Arc::new(ToolchainManager::from_roots(
        tmp_dir.join("toolchains"),
        tmp_dir.join("toolchains-w"),
        None,
    ));
    let workspaces = Arc::new(WorkspaceManager::from_base_dir(tmp_dir.join("workspaces")));

    let router = build_router(ServerState {
        auth: Arc::clone(&auth),
        proxy: Arc::clone(&proxy),
        logger: Arc::clone(&logger),
        toolchains,
        workspaces,
        settings: None,
        dist_dir: dist_dir.clone(),
        ipc_secret: generate_secret_32(),
        activate_tx: None,
    });
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let base = format!("http://127.0.0.1:{port}");
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    // 1. Unauthorized /api/* returns 403 desktop_auth_invalid
    let unauth = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::FORBIDDEN);
    let unauth_body: Value = unauth.json().await.unwrap();
    assert_eq!(
        unauth_body["error"]["code"].as_str(),
        Some("desktop_auth_invalid")
    );

    // 2. Single-use bootstrap URL sets HttpOnly local proxy cookie and redirects
    let boot_resp = client
        .get(format!(
            "{base}/__desktop_auth?t={bootstrap_token}&next=/problems"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(boot_resp.status(), StatusCode::FOUND);
    assert_eq!(
        boot_resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/problems")
    );
    let set_cookie = boot_resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
    assert!(cookie_pair.starts_with(&format!("{DESKTOP_AUTH_COOKIE_NAME}=")));

    // 3. Replaying bootstrap token fails (403)
    let replay = client
        .get(format!("{base}/__desktop_auth?t={bootstrap_token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::FORBIDDEN);

    // 4. Evil Origin is rejected even with valid local cookie
    let evil = client
        .get(format!("{base}/api/v1/health"))
        .header(header::COOKIE, &cookie_pair)
        .header(header::ORIGIN, "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(evil.status(), StatusCode::FORBIDDEN);
    let evil_body: Value = evil.json().await.unwrap();
    assert_eq!(evil_body["error"]["code"].as_str(), Some("origin_rejected"));

    // 5. Path traversal rejected (400)
    let trav = client
        .get(format!("{base}/api/v1/%2e%2e%2fsecret"))
        .header(header::COOKIE, &cookie_pair)
        .send()
        .await
        .unwrap();
    assert_eq!(trav.status(), StatusCode::BAD_REQUEST);

    // 6. Login absorbs upstream Set-Cookie without leaking it to WebView
    let login = client
        .post(format!("{base}/api/v1/auth/login"))
        .header(header::COOKIE, &cookie_pair)
        .header(header::ORIGIN, &base)
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    assert!(login.headers().get(header::SET_COOKIE).is_none());

    // 7. Subsequent request sends ONLY upstream hgoj_sid (local auth cookie & Origin stripped!)
    let echo: Value = client
        .get(format!("{base}/api/v1/echo-headers"))
        .header(header::COOKIE, &cookie_pair)
        .header(header::ORIGIN, &base)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        echo["cookie"].as_str(),
        Some("hgoj_sid=upstream_secret_sid")
    );
    assert_eq!(echo["origin"].as_str(), Some(""));
    assert!(
        !echo["cookie"]
            .as_str()
            .unwrap()
            .contains(DESKTOP_AUTH_COOKIE_NAME)
    );

    // 8. POST /api/v1/submissions captures ID for judge notifier + SSE streams cleanly
    let submit = client
        .post(format!("{base}/api/v1/submissions"))
        .header(header::COOKIE, &cookie_pair)
        .send()
        .await
        .unwrap();
    assert_eq!(submit.status(), StatusCode::CREATED);
    let captured_id = tokio::time::timeout(Duration::from_secs(2), sub_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(captured_id, 99);

    let sse_text = client
        .get(format!("{base}/api/v1/submissions/99/events"))
        .header(header::COOKIE, &cookie_pair)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(sse_text.contains("\"result\":\"AC\""));

    // 9. Export download helper writes CSV with Content-Disposition filename
    let dl_dir = tmp_dir.join("downloads");
    let saved: PathBuf = proxy
        .download_api_to_dir("/api/v1/contests/1/scoreboard/export", &dl_dir)
        .await
        .unwrap();
    assert_eq!(saved.file_name().unwrap(), "contest-1.csv");
    assert!(std::fs::read_to_string(&saved).unwrap().contains("alice,3"));

    // 10. Health check reads site version from /api/openapi.json
    let hc = proxy.check_upstream_health(&upstream).await;
    assert!(hc.ok);
    assert_eq!(hc.site_version.as_deref(), Some("3.15.0"));

    // 11. Static cache headers match v3.10.1 policy
    let idx = client.get(format!("{base}/")).send().await.unwrap();
    assert_eq!(
        idx.headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-cache")
    );
    let asset = client
        .get(format!("{base}/assets/app.abc.js"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        asset
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("public, max-age=31536000, immutable")
    );

    // 12. Unauthorized WS upgrade on /desktop/ws/{pty,lsp,dap} returns 403
    for ws_path in ["/desktop/ws/pty", "/desktop/ws/lsp", "/desktop/ws/dap"] {
        let ws_unauth = client.get(format!("{base}{ws_path}")).send().await.unwrap();
        assert_eq!(ws_unauth.status(), StatusCode::FORBIDDEN);
    }

    // 13. Switching upstream clears session jar
    proxy.set_upstream("http://127.0.0.1:19999").await.unwrap();
    assert!(proxy.cookie_header().await.is_none());

    server_handle.abort();
    upstream_handle.abort();
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
