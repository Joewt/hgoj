//! Full-stack HTTP integration tests for `hgoj-api` against real PostgreSQL 18 + Redis 7.
//!
//! Spins up the real Axum router (`build_router`) on an ephemeral `127.0.0.1:0` port.
//! Requires `TEST_DATABASE_URL` (and optionally `TEST_REDIS_URL`).
//! Skips cleanly if `TEST_DATABASE_URL` is unset unless `CI_REQUIRE_INTEGRATION=1`.

use chrono::{Duration, Utc};
use hgoj_api::mail::config::MailConfig;
use hgoj_api::mail::router::EmailRouter;
use hgoj_api::passkey::config::{WebAuthnConfig, WebAuthnService};
use hgoj_api::redis_bus::RedisBus;
use hgoj_api::routes::build_router;
use hgoj_api::security::hash_password;
use hgoj_api::state::AppState;
use hgoj_api::turnstile::{TurnstileConfig, TurnstileVerifier};
use hgoj_db::settings::update_site_settings;
use hgoj_db::submissions::{claim_next_submission, finish_submission, FinishSubmissionInput};
use hgoj_db::users::{create_user, CreateUserInput};
use hgoj_domain::{CaptchaProvider, JudgeCaseDetail, JudgeResult, UserRole};
use reqwest::{Client, Method, Response, StatusCode};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

struct TestServer {
    base_url: String,
    host: String,
    state: AppState,
    data_dir: PathBuf,
    _handle: tokio::task::JoinHandle<()>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self._handle.abort();
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

async fn start_server() -> Option<TestServer> {
    let db_url = match std::env::var("TEST_DATABASE_URL") {
        Ok(u) if !u.trim().is_empty() => u,
        _ => {
            if std::env::var("CI_REQUIRE_INTEGRATION").ok().as_deref() == Some("1") {
                panic!("CI_REQUIRE_INTEGRATION=1 but TEST_DATABASE_URL is not set");
            }
            eprintln!("skipping api_integration test: TEST_DATABASE_URL not set");
            return None;
        }
    };
    let redis_url = std::env::var("TEST_REDIS_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());

    let pool = hgoj_db::connect_pool(&db_url, 10)
        .await
        .expect("connect TEST_DATABASE_URL");
    hgoj_db::run_migrations(&pool)
        .await
        .expect("run migrations");

    // Disable captcha & email verification gate by default for deterministic API tests
    update_site_settings(
        &pool,
        None,
        Some(true),
        Some(CaptchaProvider::None),
        Some(false),
        None,
        None,
        Some(true),
        None,
    )
    .await
    .expect("configure test site settings");

    let data_dir = std::env::temp_dir().join(format!(
        "hgoj-api-int-{}-{}",
        std::process::id(),
        &Uuid::new_v4().simple().to_string()[..8]
    ));
    std::fs::create_dir_all(&data_dir).unwrap();

    let mail_cfg = MailConfig::default();
    let mailer = Arc::new(EmailRouter::from_config(&mail_cfg).unwrap());
    let turnstile = Arc::new(TurnstileVerifier::from_config(TurnstileConfig::default()).unwrap());
    let passkey_cfg = WebAuthnConfig {
        rp_id: "localhost".into(),
        rp_name: "HGOJ Test".into(),
        rp_origins: vec!["http://localhost:5173".parse().unwrap()],
    };
    let passkey = Some(Arc::new(WebAuthnService::from_config(passkey_cfg).unwrap()));

    let redis = RedisBus::connect(redis_url).await;
    let state = AppState::new(
        pool,
        data_dir.clone(),
        data_dir.join("assets"),
        false,
        redis,
        Some("bootstrap-judge-secret".into()),
        false,
        75,
        mailer,
        turnstile,
        passkey,
    );

    let router = build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    Some(TestServer {
        base_url: format!("http://{}", addr),
        host: addr.to_string(),
        state,
        data_dir,
        _handle: handle,
    })
}

fn uniq(prefix: &str) -> String {
    format!("{}_{}", prefix, &Uuid::new_v4().simple().to_string()[..8])
}

struct TestClient {
    http: Client,
    base_url: String,
    origin: String,
    sid: Option<String>,
    csrf: String,
}

impl TestClient {
    fn new(server: &TestServer) -> Self {
        Self {
            http: Client::builder().build().unwrap(),
            base_url: server.base_url.clone(),
            origin: format!("http://{}", server.host),
            sid: None,
            csrf: String::new(),
        }
    }

    fn absorb_cookies(&mut self, resp: &Response) {
        for val in resp.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                if let Some(rest) = s.strip_prefix("hgoj_sid=") {
                    let v = rest.split(';').next().unwrap_or("");
                    if v.is_empty() {
                        self.sid = None;
                    } else {
                        self.sid = Some(v.to_string());
                    }
                }
            }
        }
    }

    async fn init_session(&mut self) -> Value {
        let resp = self.raw(Method::GET, "/api/v1/auth/me", None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body: Value = resp.json().await.unwrap();
        self.csrf = body["csrf_token"].as_str().unwrap_or("").to_string();
        body
    }

    async fn raw(&mut self, method: Method, path: &str, json_body: Option<Value>) -> Response {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.request(method.clone(), &url);
        if let Some(ref sid) = self.sid {
            req = req.header("cookie", format!("hgoj_sid={}", sid));
        }
        if method != Method::GET {
            req = req
                .header("x-csrf-token", &self.csrf)
                .header("origin", &self.origin);
        }
        if let Some(b) = json_body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        self.absorb_cookies(&resp);
        resp
    }

    async fn get(&mut self, path: &str) -> Response {
        self.raw(Method::GET, path, None).await
    }

    async fn post(&mut self, path: &str, body: Value) -> Response {
        self.raw(Method::POST, path, Some(body)).await
    }

    async fn patch(&mut self, path: &str, body: Value) -> Response {
        self.raw(Method::PATCH, path, Some(body)).await
    }

    async fn put(&mut self, path: &str, body: Value) -> Response {
        self.raw(Method::PUT, path, Some(body)).await
    }

    async fn delete(&mut self, path: &str) -> Response {
        self.raw(Method::DELETE, path, None).await
    }

    async fn put_with_headers(
        &mut self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Response {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self
            .http
            .request(Method::PUT, &url)
            .header("x-csrf-token", &self.csrf)
            .header("origin", &self.origin)
            .header("content-type", "text/plain")
            .body(body.to_string());
        if let Some(ref sid) = self.sid {
            req = req.header("cookie", format!("hgoj_sid={}", sid));
        }
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        req.send().await.unwrap()
    }

    async fn delete_with_headers(&mut self, path: &str, headers: &[(&str, &str)]) -> Response {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self
            .http
            .request(Method::DELETE, &url)
            .header("x-csrf-token", &self.csrf)
            .header("origin", &self.origin);
        if let Some(ref sid) = self.sid {
            req = req.header("cookie", format!("hgoj_sid={}", sid));
        }
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        req.send().await.unwrap()
    }

    async fn post_multipart_file(
        &mut self,
        path: &str,
        field_name: &str,
        filename: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Response {
        let boundary = "----HgojTestBoundary7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        write!(
            &mut body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field_name}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .unwrap();
        body.extend_from_slice(bytes);
        write!(&mut body, "\r\n--{boundary}--\r\n").unwrap();

        let url = format!("{}{}", self.base_url, path);
        let mut req = self
            .http
            .post(&url)
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .header("x-csrf-token", &self.csrf)
            .header("origin", &self.origin)
            .body(body);
        if let Some(ref sid) = self.sid {
            req = req.header("cookie", format!("hgoj_sid={}", sid));
        }
        let resp = req.send().await.unwrap();
        self.absorb_cookies(&resp);
        resp
    }

    async fn login(&mut self, identifier: &str, password: &str) -> Value {
        if self.csrf.is_empty() {
            self.init_session().await;
        }
        let resp = self
            .post(
                "/api/v1/auth/login",
                json!({ "identifier": identifier, "password": password }),
            )
            .await;
        assert_eq!(
            resp.status(),
            StatusCode::OK,
            "login failed for {identifier}"
        );
        let body: Value = resp.json().await.unwrap();
        self.csrf = body["csrf_token"].as_str().unwrap().to_string();
        body
    }
}

async fn seed_user(server: &TestServer, prefix: &str, role: UserRole) -> (i64, String, String) {
    let username = uniq(prefix);
    let email = format!("{username}@test.hgoj.local");
    let password = "TestPassword123!";
    let hash = hash_password(password).unwrap();
    let row = create_user(
        &server.state.pool,
        CreateUserInput {
            username: &username,
            email: &email,
            email_verified: true,
            password_hash: &hash,
            nickname: &username,
            school: Some("HGOJ"),
            role,
        },
    )
    .await
    .unwrap();
    (row.id, username, password.to_string())
}

fn make_testdata_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        for (name, data) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

#[tokio::test]
async fn system_openapi_headers_and_auth_csrf_guardrails() {
    let Some(server) = start_server().await else {
        return;
    };
    let mut cli = TestClient::new(&server);

    // Health, site, languages, OpenAPI & security headers
    let h = cli.get("/api/v1/health").await;
    assert_eq!(h.status(), StatusCode::OK);
    assert_eq!(
        h.headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        h.headers()
            .get("referrer-policy")
            .and_then(|v| v.to_str().ok()),
        Some("strict-origin-when-cross-origin")
    );

    let site: Value = cli.get("/api/v1/site").await.json().await.unwrap();
    assert!(site["name"].is_string());

    let langs: Value = cli.get("/api/v1/languages").await.json().await.unwrap();
    assert!(langs
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["id"] == 21 && l["code"] == "rust"));

    let openapi = cli.get("/api/openapi.json").await;
    assert_eq!(openapi.status(), StatusCode::OK);
    assert!(openapi.text().await.unwrap().contains("\"openapi\":\"3.1"));

    let docs = cli.get("/api/docs").await;
    assert_eq!(docs.status(), StatusCode::OK);

    // Session & captcha
    let me = cli.init_session().await;
    assert!(me["user"].is_null());
    assert!(!cli.csrf.is_empty());

    let cap = cli.post("/api/v1/auth/captcha", json!({})).await;
    assert_eq!(cap.status(), StatusCode::OK);
    let cap_body: Value = cap.json().await.unwrap();
    assert!(cap_body["png_base64"].is_string());

    // Register via HTTP API
    let uname = uniq("regu");
    let reg = cli
        .post(
            "/api/v1/auth/register",
            json!({
                "username": uname,
                "email": format!("{uname}@test.hgoj.local"),
                "nickname": "Reg User",
                "password": "Password123!"
            }),
        )
        .await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let reg_body: Value = reg.json().await.unwrap();
    cli.csrf = reg_body["csrf_token"].as_str().unwrap().to_string();
    assert_eq!(reg_body["user"]["username"], uname);

    // Cross-origin POST MUST be rejected with 403 csrf_invalid
    let bad_origin = cli
        .http
        .post(format!("{}/api/v1/auth/logout", server.base_url))
        .header("cookie", format!("hgoj_sid={}", cli.sid.as_ref().unwrap()))
        .header("x-csrf-token", &cli.csrf)
        .header("origin", "https://evil.example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

    // Missing CSRF token MUST be rejected with 403
    let no_csrf = cli
        .http
        .post(format!("{}/api/v1/auth/logout", server.base_url))
        .header("cookie", format!("hgoj_sid={}", cli.sid.as_ref().unwrap()))
        .header("origin", &cli.origin)
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    // Change password (rotates session & returns refreshed CSRF token)
    let chg = cli
        .patch(
            "/api/v1/auth/password",
            json!({
                "old_password": "Password123!",
                "new_password": "NewPassword456!"
            }),
        )
        .await;
    assert_eq!(chg.status(), StatusCode::OK);
    let chg_body: Value = chg.json().await.unwrap();
    if let Some(new_csrf) = chg_body["csrf_token"].as_str() {
        cli.csrf = new_csrf.to_string();
    }

    // Logout then login with new password
    let out = cli.post("/api/v1/auth/logout", json!({})).await;
    assert_eq!(out.status(), StatusCode::NO_CONTENT);

    let mut cli2 = TestClient::new(&server);
    let logged = cli2.login(&uname, "NewPassword456!").await;
    assert_eq!(logged["user"]["username"], uname);

    // Send email verification code via ConsoleProvider
    let send_code = cli2
        .post(
            "/api/v1/auth/email-code",
            json!({ "purpose": "verify_email" }),
        )
        .await;
    assert_eq!(send_code.status(), StatusCode::OK);
}

#[tokio::test]
async fn rbac_matrix_and_hidden_problem_anti_leak_guardrail() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "adm", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "tch", UserRole::Teacher).await;
    let (_uid, user_u, user_p) = seed_user(&server, "stu", UserRole::User).await;

    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;
    let mut user = TestClient::new(&server);
    user.login(&user_u, &user_p).await;

    // Regular user gets 403 on all admin routes
    for path in [
        "/api/v1/admin/overview",
        "/api/v1/admin/users",
        "/api/v1/admin/settings",
        "/api/v1/admin/judges/overview",
        "/api/v1/admin/points/config",
        "/api/v1/admin/comments",
        "/api/v1/admin/problem-banks",
        "/api/v1/admin/tags",
        "/api/v1/admin/languages",
    ] {
        let r = user.get(path).await;
        assert_eq!(
            r.status(),
            StatusCode::FORBIDDEN,
            "regular user should get 403 on {path}"
        );
    }

    // Teacher cannot access admin-only endpoints
    for path in [
        "/api/v1/admin/overview",
        "/api/v1/admin/users",
        "/api/v1/admin/settings",
    ] {
        let r = teacher.get(path).await;
        assert_eq!(
            r.status(),
            StatusCode::FORBIDDEN,
            "teacher should get 403 on {path}"
        );
    }

    // v3.23.0: teachers may list/create/edit problems they own.
    assert_eq!(
        teacher.get("/api/v1/admin/problems").await.status(),
        StatusCode::OK
    );

    // Admin creates visible problem P_pub and hidden problem P_hid
    let p_pub: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Visible"),
                "statement_md": "Public",
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let p_pub_id = p_pub["id"].as_i64().unwrap();

    let p_hid_title = uniq("TopSecretHidden");
    let p_hid: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": p_hid_title,
                "statement_md": "Secret",
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": false
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let p_hid_id = p_hid["id"].as_i64().unwrap();

    // Non-admin CANNOT read hidden problem directly, via list, or submit to it outside a contest
    assert_eq!(
        user.get(&format!("/api/v1/problems/{p_hid_id}"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let pub_list: Value = user
        .get(&format!("/api/v1/problems?q={p_hid_title}"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(pub_list["total"], 0);

    let sub_hid = user
        .post(
            "/api/v1/submissions",
            json!({ "problem_id": p_hid_id, "language_id": 1, "source": "int main(){}" }),
        )
        .await;
    assert_eq!(sub_hid.status(), StatusCode::NOT_FOUND);

    // Admin creates an official list containing both P_pub and P_hid -> user only sees P_pub!
    let list_resp: Value = admin
        .post(
            "/api/v1/problem-lists",
            json!({
                "title": uniq("AntiLeakList"),
                "description": "test",
                "kind": "official",
                "visibility": "public"
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let list_id = list_resp["id"].as_i64().unwrap();
    let add_r = admin
        .post(
            &format!("/api/v1/problem-lists/{list_id}/items"),
            json!({ "items": [{ "problem_id": p_pub_id }, { "problem_id": p_hid_id }] }),
        )
        .await;
    assert_eq!(add_r.status(), StatusCode::OK);

    let user_list: Value = user
        .get(&format!("/api/v1/problem-lists/{list_id}"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(user_list["items"].as_array().unwrap().len(), 1);
    assert_eq!(user_list["items"][0]["problem_id"], p_pub_id);

    // Teacher creates own ongoing contest, mounts P_hid -> user CAN view & submit via contest!
    let now = Utc::now();
    let contest_r = teacher
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("TeacherContest"),
                "start_at": (now - Duration::minutes(10)).to_rfc3339(),
                "end_at": (now + Duration::hours(2)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(contest_r.status(), StatusCode::CREATED);
    let cid = contest_r.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    // Admin creates another contest -> Teacher MUST get 403 editing Admin's contest!
    let admin_contest_id = admin
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("AdminContest"),
                "start_at": (now - Duration::minutes(10)).to_rfc3339(),
                "end_at": (now + Duration::hours(2)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        teacher
            .patch(
                &format!("/api/v1/admin/contests/{admin_contest_id}"),
                json!({ "title": "Hijacked" })
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    // Attach P_hid to Teacher's running contest
    let attach = teacher
        .put(
            &format!("/api/v1/admin/contests/{cid}/problems"),
            json!({ "problems": [{ "problem_id": p_hid_id, "label": "A", "ordinal": 0, "score": 100 }] }),
        )
        .await;
    assert_eq!(attach.status(), StatusCode::OK);

    // User CAN read P_hid through the running contest endpoint & submit to it!
    let cp_detail = user
        .get(&format!("/api/v1/contests/{cid}/problems/A"))
        .await;
    assert_eq!(cp_detail.status(), StatusCode::OK);
    let cp_json: Value = cp_detail.json().await.unwrap();
    assert_eq!(cp_json["problem"]["id"], p_hid_id);

    let contest_sub = user
        .post(
            "/api/v1/submissions",
            json!({
                "problem_id": p_hid_id,
                "contest_id": cid,
                "language_id": 1,
                "source": "int main(){return 0;}"
            }),
        )
        .await;
    assert_eq!(contest_sub.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn problems_taxonomy_testdata_fps_submissions_source_isolation_and_rejudge() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "adm2", UserRole::Admin).await;
    let (_u1, user1_u, user1_p) = seed_user(&server, "u1", UserRole::User).await;
    let (_u2, user2_u, user2_p) = seed_user(&server, "u2", UserRole::User).await;

    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut user1 = TestClient::new(&server);
    user1.login(&user1_u, &user1_p).await;
    let mut user2 = TestClient::new(&server);
    user2.login(&user2_u, &user2_p).await;

    // Taxonomy CRUD
    let bank_slug = uniq("b");
    let bank: Value = admin
        .post(
            "/api/v1/admin/problem-banks",
            json!({ "slug": bank_slug, "name": uniq("Bank"), "description": "d", "sort_order": 5 }),
        )
        .await
        .json()
        .await
        .unwrap();
    let bank_id = bank["id"].as_i64().unwrap();

    let tag_slug = uniq("t");
    let tag: Value = admin
        .post(
            "/api/v1/admin/tags",
            json!({ "slug": tag_slug, "name": uniq("Tag"), "group_name": "algo", "color": "#2563eb" }),
        )
        .await
        .json()
        .await
        .unwrap();
    let tag_id = tag["id"].as_i64().unwrap();

    // Create problem, upload testdata ZIP, inspect & download, export & import FPS XML
    let prob: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("SumAB"),
                "statement_md": "Read a and b, print a+b.",
                "sample_input": "1 2\n",
                "sample_output": "3\n",
                "difficulty": 100,
                "bank_id": bank_id,
                "tag_ids": [tag_id],
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let pid = prob["id"].as_i64().unwrap();

    let zip_bytes = make_testdata_zip(&[("01.in", b"1 2\n"), ("01.out", b"3\n")]);
    let up = admin
        .post_multipart_file(
            &format!("/api/v1/admin/problems/{pid}/testdata"),
            "file",
            "testdata.zip",
            "application/zip",
            &zip_bytes,
        )
        .await;
    assert_eq!(up.status(), StatusCode::OK);

    let td_info: Value = admin
        .get(&format!("/api/v1/admin/problems/{pid}/testdata"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(td_info["test_case_count"], 1);

    let subtasks_url = format!("/api/v1/admin/problems/{pid}/subtasks");
    let saved = admin
        .put(
            &subtasks_url,
            json!({"subtasks": [{"key": "A", "points": 100, "cases": ["01"]}]}),
        )
        .await;
    assert_eq!(saved.status(), StatusCode::OK);
    let got: Value = admin.get(&subtasks_url).await.json().await.unwrap();
    assert_eq!(got["subtasks"][0]["key"], "A");
    assert_eq!(got["subtasks"][0]["cases"][0], "01");

    let unassigned = admin
        .put(
            &subtasks_url,
            json!({"subtasks": [{"key": "A", "points": 100, "cases": ["missing"]}]}),
        )
        .await;
    assert_eq!(unassigned.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let empty_cases = admin
        .put(
            &subtasks_url,
            json!({"subtasks": [{"key": "A", "points": 100, "cases": []}]}),
        )
        .await;
    assert_eq!(empty_cases.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let td_dl = admin
        .get(&format!("/api/v1/admin/problems/{pid}/testdata/download"))
        .await;
    assert_eq!(td_dl.status(), StatusCode::OK);

    // Export FPS XML then re-import it!
    let fps_resp = admin
        .get(&format!("/api/v1/admin/problems/{pid}/export/fps"))
        .await;
    assert_eq!(fps_resp.status(), StatusCode::OK);
    let fps_xml = fps_resp.bytes().await.unwrap();
    assert!(std::str::from_utf8(&fps_xml).unwrap().contains("<fps"));

    let fps_imp = admin
        .post_multipart_file(
            "/api/v1/admin/problems/import/fps",
            "file",
            "export.fps.xml",
            "application/xml",
            &fps_xml,
        )
        .await;
    assert_eq!(fps_imp.status(), StatusCode::OK);
    let fps_json: Value = fps_imp.json().await.unwrap();
    assert_eq!(fps_json["imported_count"], 1);
    assert_eq!(fps_json["problems"][0]["test_case_count"], 1);

    // Public problem stats, random, banks, tags
    assert_eq!(
        user1.get("/api/v1/problems/stats").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/problems/random").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/problem-banks").await.status(),
        StatusCode::OK
    );
    assert_eq!(user1.get("/api/v1/tags").await.status(), StatusCode::OK);

    // User1 submits, verify source isolation (User1 OK, Admin OK, User2 403!)
    let sub_resp = user1
        .post(
            "/api/v1/submissions",
            json!({
                "problem_id": pid,
                "language_id": 21,
                "source": "fn main() { println!(\"3\"); }"
            }),
        )
        .await;
    assert_eq!(sub_resp.status(), StatusCode::CREATED);
    let sid = sub_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    assert_eq!(
        user1
            .get(&format!("/api/v1/submissions/{sid}/source"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .get(&format!("/api/v1/submissions/{sid}/source"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user2
            .get(&format!("/api/v1/submissions/{sid}/source"))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    // Drain any leftover queued submissions from earlier tests so FIFO claim picks `sid`
    sqlx::query("UPDATE submissions SET status = 'failed' WHERE status = 'queued' AND id <> $1")
        .bind(sid)
        .execute(&server.state.pool)
        .await
        .unwrap();

    // Simulate judge finishing submission -> AC, then admin triggers rejudge
    let dtok = uniq("dtok");
    let claimed = claim_next_submission(&server.state.pool, "j1", "api1", &dtok, &[21], &[])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.id, sid);
    finish_submission(
        &server.state.pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: pid,
            result: JudgeResult::Accepted,
            time_ms: 8,
            memory_kb: 1024,
            pass_rate: Some(1.0),
            judge_detail: vec![JudgeCaseDetail {
                case: "01".into(),
                result: JudgeResult::Accepted,
                time_ms: 8,
                memory_kb: 1024,
                subtask: None,
                points: None,
                max_points: None,
            }],
            score: 100.0,
            score_max: 100,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &dtok,
    )
    .await
    .unwrap();

    let rejudge = admin
        .post(
            "/api/v1/admin/rejudge",
            json!({ "scope": "submission", "id": sid }),
        )
        .await;
    assert_eq!(rejudge.status(), StatusCode::OK);
    let rj_json: Value = rejudge.json().await.unwrap();
    assert_eq!(rj_json["requeued_count"], 1);
}

#[tokio::test]
async fn contests_comments_points_overview_judges_runs_and_passkeys() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "adm3", UserRole::Admin).await;
    let (u1_id, user1_u, user1_p) = seed_user(&server, "u3", UserRole::User).await;
    let (u2_id, user2_u, user2_p) = seed_user(&server, "u4", UserRole::User).await;

    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut user1 = TestClient::new(&server);
    user1.login(&user1_u, &user1_p).await;
    let mut user2 = TestClient::new(&server);
    user2.login(&user2_u, &user2_p).await;

    // Create a visible problem
    let pid = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("ContestProb"),
                "statement_md": "desc",
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_i64()
        .unwrap();

    // Private rated contest with password
    let now = Utc::now();
    let cid = admin
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("PrivateACM"),
                "start_at": (now - Duration::hours(2)).to_rfc3339(),
                "end_at": (now - Duration::minutes(5)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": false,
                "password": "secret-join-pass",
                "freeze_minutes": 30,
                "is_rated": true,
                "is_visible": true
            }),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_i64()
        .unwrap();

    assert_eq!(
        admin
            .put(
                &format!("/api/v1/admin/contests/{cid}/problems"),
                json!({ "problems": [{ "problem_id": pid, "label": "A", "ordinal": 0, "score": 100 }] }),
            )
            .await
            .status(),
        StatusCode::OK
    );

    // Wrong password rejected, right password accepted
    assert_eq!(
        user1
            .post(
                &format!("/api/v1/contests/{cid}/join"),
                json!({ "password": "wrong" })
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        user1
            .post(
                &format!("/api/v1/contests/{cid}/join"),
                json!({ "password": "secret-join-pass" }),
            )
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        user1
            .get(&format!("/api/v1/contests/{cid}/scoreboard"))
            .await
            .status(),
        StatusCode::OK
    );
    let csv = admin
        .get(&format!("/api/v1/contests/{cid}/scoreboard/export"))
        .await;
    assert_eq!(csv.status(), StatusCode::OK);

    // Participants, unfreeze/refreeze, calculate-rating, grant-points
    assert_eq!(
        admin
            .put(
                &format!("/api/v1/admin/contests/{cid}/participants/{u1_id}"),
                json!({ "is_starred": true, "is_disqualified": false, "remark": "guest" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .get(&format!("/api/v1/admin/contests/{cid}/participants"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .delete(&format!(
                "/api/v1/admin/contests/{cid}/participants/{u1_id}"
            ))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        admin
            .post(&format!("/api/v1/admin/contests/{cid}/unfreeze"), json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .post(&format!("/api/v1/admin/contests/{cid}/refreeze"), json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    // With 0 submissions in the contest, calculate-rating cleanly rejects with 400
    assert_eq!(
        admin
            .post(
                &format!("/api/v1/admin/contests/{cid}/calculate-rating"),
                json!({})
            )
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );

    // Points admin adjust so user1 & user2 meet comment capability threshold
    for uid in [u1_id, u2_id] {
        assert_eq!(
            admin
                .post(
                    "/api/v1/admin/points/adjust",
                    json!({ "user_id": uid, "mode": "grant", "amount": 200, "note": "integration seed" }),
                )
                .await
                .status(),
            StatusCode::OK
        );
    }
    let pts_me: Value = user1.get("/api/v1/points/me").await.json().await.unwrap();
    assert!(pts_me["points_balance"].as_i64().unwrap() >= 200);
    assert_eq!(
        user1.get("/api/v1/points/ledger").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        admin.get("/api/v1/admin/points/ledger").await.status(),
        StatusCode::OK
    );

    // Comments + sensitive words + like + report + lock + mute
    let bad_word = uniq("badword");
    assert_eq!(
        admin
            .post(
                "/api/v1/admin/comments/sensitive-words",
                json!({ "words": [bad_word], "action": "block", "category": "spam" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    // Blocked word rejected (posted by user2 so user1's cooldown isn't triggered)
    let blocked_c = user2
        .post(
            "/api/v1/comments",
            json!({
                "target_type": "problem",
                "target_id": pid,
                "content_md": format!("contains {bad_word} here")
            }),
        )
        .await;
    assert_eq!(blocked_c.status(), StatusCode::BAD_REQUEST);

    // Clean comment succeeds
    let created_c = user1
        .post(
            "/api/v1/comments",
            json!({
                "target_type": "problem",
                "target_id": pid,
                "content_md": "Nice dynamic programming problem!"
            }),
        )
        .await;
    assert_eq!(created_c.status(), StatusCode::OK);
    let comment_id = created_c.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    // Like, report, pin, lock target
    assert_eq!(
        user2
            .post(&format!("/api/v1/comments/{comment_id}/like"), json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user2
            .post(
                &format!("/api/v1/comments/{comment_id}/report"),
                json!({ "reason": "spam", "detail": "test report" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .post(
                &format!("/api/v1/comments/{comment_id}/pin"),
                json!({ "pinned": true })
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .patch(
                "/api/v1/comments/target-lock",
                json!({ "target_type": "problem", "target_id": pid, "locked": true }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    // Locked target rejects new comments from regular users
    assert_eq!(
        user1
            .post(
                "/api/v1/comments",
                json!({ "target_type": "problem", "target_id": pid, "content_md": "while locked" }),
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    // Unlock then mute user1
    assert_eq!(
        admin
            .patch(
                "/api/v1/comments/target-lock",
                json!({ "target_type": "problem", "target_id": pid, "locked": false }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .post(
                "/api/v1/admin/comments/mutes",
                json!({ "user_id": u1_id, "hours": 24, "reason": "test mute" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user1
            .post(
                "/api/v1/comments",
                json!({ "target_type": "problem", "target_id": pid, "content_md": "while muted" }),
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin
            .post(
                &format!("/api/v1/admin/comments/mutes/{u1_id}/unmute"),
                json!({})
            )
            .await
            .status(),
        StatusCode::OK
    );

    // Profile, public user, ranklists, stats/home, admin overview & user detail (v3.12 + v3.13)
    assert_eq!(
        user1
            .patch(
                "/api/v1/users/me",
                json!({ "nickname": "Coder1", "school": "HGOJ", "bio": "Loves Rust" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get(&format!("/api/v1/users/{u1_id}")).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1
            .get(&format!("/api/v1/users/{u1_id}/activity"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user1
            .get(&format!("/api/v1/users/{u1_id}/rating-history"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/ranklist/practice").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/ranklist/rating").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/stats/overview").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/stats/submissions").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        user1.get("/api/v1/stats/home").await.status(),
        StatusCode::OK
    );

    let ov: Value = admin
        .get("/api/v1/admin/overview")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ov["level_distribution"].as_array().unwrap().len(), 7);
    assert_eq!(ov["trend"].as_array().unwrap().len(), 14);
    assert_eq!(
        admin
            .get(&format!("/api/v1/admin/users/{u1_id}"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .get(&format!("/api/v1/admin/users/{u1_id}/problem-lists"))
            .await
            .status(),
        StatusCode::OK
    );

    // Custom runs
    let run_r = user1
        .post(
            "/api/v1/runs",
            json!({ "language_id": 6, "source": "print(1)", "input_text": "" }),
        )
        .await;
    assert_eq!(run_r.status(), StatusCode::CREATED);
    let run_id = run_r.json::<Value>().await.unwrap()["id"].as_i64().unwrap();
    assert_eq!(
        user1.get(&format!("/api/v1/runs/{run_id}")).await.status(),
        StatusCode::OK
    );
    // Other user cannot view user1's custom run
    assert_eq!(
        user2.get(&format!("/api/v1/runs/{run_id}")).await.status(),
        StatusCode::FORBIDDEN
    );

    // Judge token & internal testdata download (401 -> 200 -> 304)
    let zip_bytes = make_testdata_zip(&[("01.in", b"1\n"), ("01.out", b"1\n")]);
    assert_eq!(
        admin
            .post_multipart_file(
                &format!("/api/v1/admin/problems/{pid}/testdata"),
                "file",
                "td.zip",
                "application/zip",
                &zip_bytes,
            )
            .await
            .status(),
        StatusCode::OK
    );

    let tok_resp: Value = admin
        .post("/api/v1/admin/judge-tokens", json!({ "name": "ci-judge" }))
        .await
        .json()
        .await
        .unwrap();
    let raw_token = tok_resp["raw_token"].as_str().unwrap().to_string();
    let tok_id = tok_resp["token"]["id"].as_i64().unwrap();

    // Missing Bearer rejected with 401
    let unauth = user1
        .http
        .get(format!(
            "{}/api/v1/internal/problems/{pid}/testdata",
            server.base_url
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // Valid Bearer returns 200 + X-Testdata-Sha256 + ETag
    let dl1 = user1
        .http
        .get(format!(
            "{}/api/v1/internal/problems/{pid}/testdata",
            server.base_url
        ))
        .header("authorization", format!("Bearer {raw_token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(dl1.status(), StatusCode::OK);
    let etag = dl1
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Revalidate with If-None-Match -> 304 Not Modified
    let dl2 = user1
        .http
        .get(format!(
            "{}/api/v1/internal/problems/{pid}/testdata",
            server.base_url
        ))
        .header("authorization", format!("Bearer {raw_token}"))
        .header("if-none-match", etag)
        .send()
        .await
        .unwrap();
    assert_eq!(dl2.status(), StatusCode::NOT_MODIFIED);

    assert_eq!(
        admin
            .delete(&format!("/api/v1/admin/judge-tokens/{tok_id}"))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    // Passkeys endpoints & guards
    assert_eq!(
        user1.get("/api/v1/auth/passkeys").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .get(&format!("/api/v1/admin/users/{u1_id}/passkeys"))
            .await
            .status(),
        StatusCode::OK
    );
    let pk_start = user1
        .post("/api/v1/auth/passkeys/login/start", json!({}))
        .await;
    assert_eq!(pk_start.status(), StatusCode::OK);
}

#[tokio::test]
async fn global_discussions_api_contract_and_rbac() {
    let Some(server) = start_server().await else {
        return;
    };
    let (admin_id, admin_name, admin_pwd) =
        seed_user(&server, "gdisc_admin", UserRole::Admin).await;
    let (user1_id, user1_name, user1_pwd) = seed_user(&server, "gdisc_u1", UserRole::User).await;
    let (user2_id, user2_name, user2_pwd) = seed_user(&server, "gdisc_u2", UserRole::User).await;
    let (teacher_name, teacher_pwd) = {
        let (_id, name, pwd) = seed_user(&server, "gdisc_teacher", UserRole::Teacher).await;
        (name, pwd)
    };
    let _ = admin_id;
    sqlx::query("UPDATE users SET lifetime_points = 100 WHERE id = ANY($1)")
        .bind(&[user1_id, user2_id][..])
        .execute(&server.state.pool)
        .await
        .unwrap();

    let mut admin = TestClient::new(&server);
    admin.login(&admin_name, &admin_pwd).await;
    let mut user1 = TestClient::new(&server);
    user1.login(&user1_name, &user1_pwd).await;
    let mut user2 = TestClient::new(&server);
    user2.login(&user2_name, &user2_pwd).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_name, &teacher_pwd).await;
    let mut anon = TestClient::new(&server);

    let token = uniq("gdisc");
    let public_channels = anon.get("/api/v1/discussion-channels").await;
    assert_eq!(public_channels.status(), StatusCode::OK);
    let public_channels: Value = public_channels.json().await.unwrap();
    assert!(public_channels["enabled"].as_bool().unwrap());
    assert!(public_channels["items"].as_array().unwrap().len() >= 4);

    let create = admin
        .post(
            "/api/v1/admin/discussion-channels",
            json!({
                "slug": format!("t-{}", &Uuid::new_v4().simple().to_string()[..10]),
                "name": format!("{token}频道"),
                "name_en": "Test Channel",
                "description": "desc",
                "description_en": "desc",
                "accent": "blue",
                "sort_order": 60,
                "is_visible": true,
                "comments_locked": false
            }),
        )
        .await;
    assert_eq!(create.status(), StatusCode::OK);
    let channel: Value = create.json().await.unwrap();
    let channel_id = channel["id"].as_i64().unwrap();
    assert_eq!(channel["comment_count"].as_i64().unwrap(), 0);
    assert_eq!(
        user1
            .post(
                "/api/v1/admin/discussion-channels",
                json!({
                    "slug": "nope-channel", "name": "nope", "name_en": "nope",
                    "accent": "blue", "sort_order": 1, "is_visible": true, "comments_locked": false
                })
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    let root = user1
        .post(
            "/api/v1/comments",
            json!({ "target_type": "global", "target_id": channel_id, "content_md": format!("{token} hello global") }),
        )
        .await;
    assert_eq!(root.status(), StatusCode::OK);
    let root_id = root.json::<Value>().await.unwrap()["id"].as_i64().unwrap();

    let reply = user2
        .post(
            "/api/v1/comments",
            json!({ "target_type": "global", "target_id": channel_id, "parent_id": root_id, "content_md": format!("{token} reply") }),
        )
        .await;
    assert_eq!(reply.status(), StatusCode::OK);
    let reply_id = reply.json::<Value>().await.unwrap()["id"].as_i64().unwrap();

    let list = anon
        .get(&format!(
            "/api/v1/comments?target_type=global&target_id={channel_id}"
        ))
        .await;
    let list_status = list.status();
    let list_body = list.text().await.unwrap();
    assert_eq!(list_status, StatusCode::OK, "body={list_body}");
    let list: Value = serde_json::from_str(&list_body).unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);

    let feed = anon
        .get(&format!("/api/v1/comments/feed?scope=global&q={token}"))
        .await;
    assert_eq!(feed.status(), StatusCode::OK);
    let feed: Value = feed.json().await.unwrap();
    assert_eq!(feed["total"].as_i64().unwrap(), 1);
    assert!(feed["items"][0]["excerpt"]
        .as_str()
        .unwrap()
        .contains("hello global"));
    assert!(feed["items"][0].get("content_md").is_none());
    assert_eq!(
        feed["items"][0]["target_slug"].as_str().unwrap(),
        channel["slug"].as_str().unwrap()
    );

    let me = user1.get("/api/v1/comments/me").await;
    assert_eq!(me.status(), StatusCode::OK);
    let me: Value = me.json().await.unwrap();
    assert_eq!(me["total"].as_i64().unwrap(), 1);
    assert_eq!(me["summary"]["total_comments"].as_i64().unwrap(), 1);
    assert_eq!(me["summary"]["received_replies_count"].as_i64().unwrap(), 1);
    assert_eq!(me["eligibility"]["reason"].as_str().unwrap(), "ok");

    let replies = user1.get("/api/v1/comments/me/replies").await;
    assert_eq!(replies.status(), StatusCode::OK);
    let replies: Value = replies.json().await.unwrap();
    assert_eq!(replies["total"].as_i64().unwrap(), 1);
    assert_eq!(replies["items"][0]["id"].as_i64().unwrap(), reply_id);
    assert!(replies["items"][0]["quoted_excerpt"]
        .as_str()
        .unwrap()
        .contains("hello global"));

    let home = anon.get("/api/v1/stats/home").await;
    assert_eq!(home.status(), StatusCode::OK);
    let home: Value = home.json().await.unwrap();
    assert!(home["comments_enabled"].as_bool().unwrap());
    assert!(home["recent_discussions"].as_array().unwrap().len() <= 5);

    assert_eq!(
        user1.get("/api/v1/admin/comments/summary").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        teacher.get("/api/v1/admin/comments/summary").await.status(),
        StatusCode::FORBIDDEN
    );
    let summary = admin.get("/api/v1/admin/comments/summary").await;
    assert_eq!(summary.status(), StatusCode::OK);
    let summary: Value = summary.json().await.unwrap();
    assert!(summary["actionable_count"].as_i64().unwrap() >= 0);
    assert!(summary["enabled"].as_bool().unwrap());

    let detail = admin
        .get(&format!("/api/v1/admin/comments/{root_id}"))
        .await;
    assert_eq!(detail.status(), StatusCode::OK);
    let detail: Value = detail.json().await.unwrap();
    assert!(detail["content_md"]
        .as_str()
        .unwrap()
        .contains("hello global"));
    assert!(detail["reports"].as_array().unwrap().is_empty());
    assert_eq!(
        user1
            .get(&format!("/api/v1/admin/comments/{root_id}"))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    let approve = admin
        .post(
            "/api/v1/admin/comments/batch-moderate",
            json!({ "comment_ids": [reply_id], "action": "approve", "reason": "ok" }),
        )
        .await;
    assert_eq!(approve.status(), StatusCode::OK);
    assert_eq!(
        user1
            .post(
                "/api/v1/admin/comments/batch-moderate",
                json!({ "comment_ids": [reply_id], "action": "delete", "reason": "x" })
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin
            .post(
                "/api/v1/admin/comments/batch-moderate",
                json!({ "comment_ids": [reply_id], "action": "delete", "reason": "" })
            )
            .await
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let deleted = admin
        .post(
            "/api/v1/admin/comments/batch-moderate",
            json!({ "comment_ids": [reply_id], "action": "delete", "reason": "spam" }),
        )
        .await;
    assert_eq!(deleted.status(), StatusCode::OK);
    let deleted: Value = deleted.json().await.unwrap();
    assert_eq!(deleted["deleted_count"].as_i64().unwrap(), 1);

    let hidden = admin
        .patch(
            &format!("/api/v1/admin/discussion-channels/{channel_id}"),
            json!({ "is_visible": false }),
        )
        .await;
    assert_eq!(hidden.status(), StatusCode::OK);
    assert_eq!(
        anon.get(&format!("/api/v1/comments/feed?scope=global&q={token}"))
            .await
            .json::<Value>()
            .await
            .unwrap()["total"]
            .as_i64()
            .unwrap(),
        0
    );
    let admin_channels: Value = admin
        .get("/api/v1/admin/discussion-channels")
        .await
        .json()
        .await
        .unwrap();
    assert!(admin_channels["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"].as_i64() == Some(channel_id) && c["is_visible"] == false));
    let public_channels: Value = anon
        .get("/api/v1/discussion-channels")
        .await
        .json()
        .await
        .unwrap();
    assert!(!public_channels["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"].as_i64() == Some(channel_id)));
    assert_eq!(
        user1
            .get(&format!(
                "/api/v1/comments?target_type=global&target_id={channel_id}"
            ))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let me_hidden: Value = user1.get("/api/v1/comments/me").await.json().await.unwrap();
    assert_eq!(
        me_hidden["items"][0]["target_accessible"].as_bool(),
        Some(false)
    );
    assert!(me_hidden["items"][0]["target_title"].is_null());
}

#[tokio::test]
async fn device_auth_end_to_end_csrf_single_use_and_expiry() {
    let Some(server) = start_server().await else {
        return;
    };

    // Create an authenticated browser user
    let username = uniq("devuser");
    let email = format!("{username}@hgoj.test");
    let pw_hash = hash_password("StrongPass123!").unwrap();
    create_user(
        &server.state.pool,
        CreateUserInput {
            username: &username,
            email: &email,
            email_verified: true,
            password_hash: &pw_hash,
            nickname: &username,
            school: None,
            role: UserRole::User,
        },
    )
    .await
    .unwrap();

    let mut browser = TestClient::new(&server);
    browser.init_session().await;
    let login_resp = browser
        .post(
            "/api/v1/auth/login",
            json!({ "identifier": username, "password": "StrongPass123!" }),
        )
        .await;
    assert_eq!(login_resp.status(), StatusCode::OK);
    let login_body: Value = login_resp.json().await.unwrap();
    browser.csrf = login_body["csrf_token"].as_str().unwrap().to_string();
    let browser_sid = browser.sid.clone().expect("browser session cookie");

    // 1. Desktop client starts device authorization without login or CSRF
    let http = Client::new();
    let start_resp = http
        .post(format!("{}/api/v1/auth/device/start", server.base_url))
        .json(&json!({ "client_name": "HGOJ Desktop (macOS)" }))
        .send()
        .await
        .unwrap();
    assert_eq!(start_resp.status(), StatusCode::OK);
    let started: Value = start_resp.json().await.unwrap();
    let device_code = started["device_code"].as_str().unwrap().to_string();
    let user_code = started["user_code"].as_str().unwrap().to_string();
    assert_eq!(
        started["verification_path"].as_str(),
        Some(format!("/device-auth?code={user_code}").as_str())
    );

    // 2. Polling before approval returns 202 authorization_pending
    let pending_resp = http
        .post(format!("{}/api/v1/auth/device/token", server.base_url))
        .json(&json!({ "device_code": device_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(pending_resp.status(), StatusCode::ACCEPTED);
    let pending_body: Value = pending_resp.json().await.unwrap();
    assert_eq!(
        pending_body["status"].as_str(),
        Some("authorization_pending")
    );

    // 3. Unauthenticated approval is rejected (401)
    let unauth_approve = http
        .post(format!("{}/api/v1/auth/device/approve", server.base_url))
        .json(&json!({ "user_code": user_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_approve.status(), StatusCode::UNAUTHORIZED);

    // 4. Approval missing CSRF header is rejected (403)
    let no_csrf_approve = http
        .post(format!("{}/api/v1/auth/device/approve", server.base_url))
        .header("cookie", format!("hgoj_sid={browser_sid}"))
        .json(&json!({ "user_code": user_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf_approve.status(), StatusCode::FORBIDDEN);

    // 5. Authenticated browser with valid CSRF approves (case/whitespace tolerant)
    let approve_resp = browser
        .post(
            "/api/v1/auth/device/approve",
            json!({ "user_code": user_code.to_lowercase() }),
        )
        .await;
    assert_eq!(approve_resp.status(), StatusCode::OK);
    let approve_body: Value = approve_resp.json().await.unwrap();
    assert_eq!(approve_body["status"].as_str(), Some("approved"));
    assert_eq!(
        approve_body["client_name"].as_str(),
        Some("HGOJ Desktop (macOS)")
    );

    // 6. Desktop exchanges device_code -> 200 + fresh independent session cookie + csrf_token
    let mut desktop = TestClient::new(&server);
    let token_resp = http
        .post(format!("{}/api/v1/auth/device/token", server.base_url))
        .json(&json!({ "device_code": device_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(token_resp.status(), StatusCode::OK);
    desktop.absorb_cookies(&token_resp);
    let token_body: Value = token_resp.json().await.unwrap();
    assert_eq!(token_body["status"].as_str(), Some("approved"));
    assert_eq!(
        token_body["user"]["username"].as_str(),
        Some(username.as_str())
    );
    desktop.csrf = token_body["csrf_token"].as_str().unwrap().to_string();
    let desktop_sid = desktop.sid.clone().expect("desktop session cookie");
    assert_ne!(
        desktop_sid, browser_sid,
        "desktop must get an independent session"
    );

    // 7. Re-exchanging same device_code fails (strictly single-use)
    let replay_resp = http
        .post(format!("{}/api/v1/auth/device/token", server.base_url))
        .json(&json!({ "device_code": device_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::BAD_REQUEST);

    // 8. Both desktop and original browser sessions remain authenticated
    let desktop_me: Value = desktop.get("/api/v1/auth/me").await.json().await.unwrap();
    assert_eq!(
        desktop_me["user"]["username"].as_str(),
        Some(username.as_str())
    );
    let browser_me: Value = browser.get("/api/v1/auth/me").await.json().await.unwrap();
    assert_eq!(
        browser_me["user"]["username"].as_str(),
        Some(username.as_str())
    );

    // 9. Expired device code returns 410 Gone
    let start2: Value = http
        .post(format!("{}/api/v1/auth/device/start", server.base_url))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let expired_code = start2["device_code"].as_str().unwrap().to_string();
    let expired_user_code = start2["user_code"].as_str().unwrap().to_string();
    sqlx::query(
        "UPDATE device_auth_requests SET expires_at = now() - interval '1 minute' WHERE user_code = $1",
    )
    .bind(&expired_user_code)
    .execute(&server.state.pool)
    .await
    .unwrap();
    let exp_resp = http
        .post(format!("{}/api/v1/auth/device/token", server.base_url))
        .json(&json!({ "device_code": expired_code }))
        .send()
        .await
        .unwrap();
    assert_eq!(exp_resp.status(), StatusCode::GONE);
}

#[tokio::test]
async fn audit_logs_admin_auth_rbac_export_and_prune() {
    let Some(server) = start_server().await else {
        return;
    };

    let (admin_id, admin_username, admin_password) =
        seed_user(&server, "audit_admin", UserRole::Admin).await;
    let (_, user_username, user_password) = seed_user(&server, "audit_user", UserRole::User).await;
    let (_, teacher_username, teacher_password) =
        seed_user(&server, "audit_teacher", UserRole::Teacher).await;

    let mut admin = TestClient::new(&server);
    admin.login(&admin_username, &admin_password).await;
    let mut user = TestClient::new(&server);
    user.login(&user_username, &user_password).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_username, &teacher_password).await;

    // Admin mutation is audited automatically by the middleware.
    let title = uniq("audit-announcement");
    let resp = admin
        .post(
            "/api/v1/admin/announcements",
            json!({
                "title": title,
                "content_md": "audit integration test",
                "is_pinned": false,
                "is_visible": true,
            }),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created: Value = resp.json().await.unwrap();
    let announcement_id = created["id"].as_i64().unwrap();

    let list_path = format!(
        "/api/v1/admin/audit-logs?actor={}&action=announcement_create&page_size=50",
        admin_username
    );
    let resp = admin.get(&list_path).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let listed: Value = resp.json().await.unwrap();
    assert!(listed["total"].as_i64().unwrap() >= 1);
    let row = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["status_code"] == 201 && item["outcome"] == "success")
        .expect("admin mutation audit row");
    assert_eq!(row["actor_username"], admin_username);
    assert_eq!(row["source"], "web");
    assert_eq!(row["category"], "admin");
    assert_eq!(row["action"], "announcement_create");
    assert_eq!(row["target_type"], "announcement");

    // Filtering by numeric actor user ID must match even when username does not contain the ID.
    let by_id_path = format!(
        "/api/v1/admin/audit-logs?actor={}&action=announcement_create&page_size=20",
        admin_id
    );
    let by_id_resp = admin.get(&by_id_path).await;
    assert_eq!(by_id_resp.status(), StatusCode::OK);
    let by_id_listed: Value = by_id_resp.json().await.unwrap();
    assert!(by_id_listed["total"].as_i64().unwrap() >= 1);
    assert!(by_id_listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["actor_user_id"] == admin_id));

    // Reading audit logs must not itself create audit rows.
    let total_before = listed["total"].as_i64().unwrap();
    let resp = admin.get(&list_path).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let listed_again: Value = resp.json().await.unwrap();
    assert_eq!(listed_again["total"].as_i64().unwrap(), total_before);

    // A non-admin mutation is denied but still leaves a denied audit trail.
    let resp = user
        .delete(&format!("/api/v1/admin/announcements/{announcement_id}"))
        .await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let denied_path = format!(
        "/api/v1/admin/audit-logs?actor={}&action=announcement_delete&outcome=denied&page_size=50",
        user_username
    );
    let resp = admin.get(&denied_path).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let denied: Value = resp.json().await.unwrap();
    assert!(denied["items"].as_array().unwrap().iter().any(|item| {
        item["target_id"]
            .as_str()
            .and_then(|value| value.parse::<i64>().ok())
            == Some(announcement_id)
            && item["status_code"] == 403
    }));

    // Teachers can perform audited actions but cannot read the audit stream.
    let resp = teacher.get("/api/v1/admin/audit-logs").await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Facets are dynamic and expose the retention policy.
    let resp = admin.get("/api/v1/admin/audit-logs/facets").await;
    assert_eq!(resp.status(), StatusCode::OK);
    let facets: Value = resp.json().await.unwrap();
    assert!(facets["facets"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["value"] == "announcement_create"));
    assert!(facets["retention"]["default_days"].as_i64().unwrap() > 0);

    // A failed password login leaves an auth audit event with a masked identifier and reason.
    let mut bad_login = TestClient::new(&server);
    bad_login.init_session().await;
    let resp = bad_login
        .post(
            "/api/v1/auth/login",
            json!({ "identifier": user_username, "password": "definitely-wrong-password" }),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let resp = admin
        .get(
            "/api/v1/admin/audit-logs?category=auth&action=auth_login&outcome=denied&page_size=100",
        )
        .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let auth_rows: Value = resp.json().await.unwrap();
    assert!(auth_rows["items"].as_array().unwrap().iter().any(|item| {
        item["reason"] == "invalid_credentials" && item["details"]["identifier"] == user_username
    }));

    // Password change audit event must preserve the PATCH HTTP method.
    let bad_pwd = user
        .patch(
            "/api/v1/auth/password",
            json!({ "old_password": "wrong-old-password", "new_password": "NewStrongPass123!" }),
        )
        .await;
    assert_eq!(bad_pwd.status(), StatusCode::BAD_REQUEST);
    let pwd_audit = admin
        .get(&format!(
            "/api/v1/admin/audit-logs?category=auth&action=auth_password_change&actor={}&page_size=20",
            user_username
        ))
        .await;
    assert_eq!(pwd_audit.status(), StatusCode::OK);
    let pwd_rows: Value = pwd_audit.json().await.unwrap();
    assert!(pwd_rows["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| { item["method"] == "PATCH" && item["reason"] == "invalid_credentials" }));

    // CSV export honours filters and includes a UTF-8 BOM.
    let export_path = format!(
        "/api/v1/admin/audit-logs/export?action=announcement_create&actor={}",
        admin_username
    );
    let resp = admin.get(&export_path).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp
        .headers()
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    let bytes = resp.bytes().await.unwrap();
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    let csv = String::from_utf8_lossy(&bytes);
    assert!(csv.contains("ID,Created At,Event Version"));
    assert!(csv.contains("announcement_create"));

    // Prune requires CSRF, even for an authenticated admin.
    let url = format!("{}/api/v1/admin/audit-logs/prune", admin.base_url);
    let mut request = admin.http.post(&url).json(&json!({ "before_days": 5 }));
    if let Some(sid) = &admin.sid {
        request = request.header("cookie", format!("hgoj_sid={sid}"));
    }
    let resp = request.send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Backdate the audit row, then prune it through the API.
    sqlx::query(
        "UPDATE audit_logs SET created_at = now() - interval '10 days' WHERE action = 'announcement_create' AND actor_username = $1",
    )
    .bind(&admin_username)
    .execute(&server.state.pool)
    .await
    .unwrap();
    let resp = admin
        .post(
            "/api/v1/admin/audit-logs/prune",
            json!({ "before_days": 5, "category": "admin" }),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let pruned: Value = resp.json().await.unwrap();
    assert!(pruned["deleted"].as_i64().unwrap() >= 1);
    let resp = admin
        .get(&format!(
            "/api/v1/admin/audit-logs?actor={}&action=announcement_create",
            admin_username
        ))
        .await;
    let after: Value = resp.json().await.unwrap();
    assert_eq!(after["total"], 0);

    // The prune request itself is audited.
    let resp = admin
        .get("/api/v1/admin/audit-logs?action=audit_prune&page_size=20")
        .await;
    let prune_rows: Value = resp.json().await.unwrap();
    assert!(prune_rows["total"].as_i64().unwrap() >= 1);
}

#[tokio::test]
async fn v3_18_solutions_notifications_samples_sessions_and_email_change() {
    let Some(server) = start_server().await else {
        return;
    };

    let (_admin_id, admin_user, admin_pass) = seed_user(&server, "adm18api", UserRole::Admin).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;

    // Disable captcha for deterministic test flow
    assert_eq!(
        admin
            .patch(
                "/api/v1/admin/settings",
                json!({ "captcha_provider": "none" })
            )
            .await
            .status(),
        StatusCode::OK
    );

    let (author_id, author_name, author_pass) =
        seed_user(&server, "auth18api", UserRole::User).await;
    let mut author = TestClient::new(&server);
    author.login(&author_name, &author_pass).await;

    let (tipper_id, tipper_name, tipper_pass) =
        seed_user(&server, "tip18api", UserRole::User).await;
    let mut tipper = TestClient::new(&server);
    tipper.login(&tipper_name, &tipper_pass).await;

    // 1. Multi-sample problem CRUD
    let created_prob = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("MultiSampleAPI"),
                "statement_md": "Sum A + B",
                "input_md": "A B",
                "output_md": "A+B",
                "samples": [
                    { "input": "1 2\n", "output": "3\n", "explanation": "Basic" },
                    { "input": "5 6\n", "output": "11\n", "explanation": "" }
                ],
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(created_prob.status(), StatusCode::CREATED);
    let prob_json: Value = created_prob.json().await.unwrap();
    let pid = prob_json["id"].as_i64().unwrap();
    assert_eq!(prob_json["samples"].as_array().unwrap().len(), 2);
    assert_eq!(prob_json["sample_input"], "1 2\n");

    // 2. Public solution config
    let cfg_resp = tipper.get("/api/v1/solutions/config").await;
    assert_eq!(cfg_resp.status(), StatusCode::OK);
    let cfg_json: Value = cfg_resp.json().await.unwrap();
    assert_eq!(cfg_json["tip_enabled"], true);

    // Grant points & mark problem solved for author so author can post solution
    assert_eq!(
        admin
            .post(
                "/api/v1/admin/points/adjust",
                json!({ "user_id": author_id, "mode": "grant", "amount": 100, "note": "seed" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .post(
                "/api/v1/admin/points/adjust",
                json!({ "user_id": tipper_id, "mode": "grant", "amount": 100, "note": "seed" }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    sqlx::query(
        "INSERT INTO user_problem_status (user_id, problem_id, status) VALUES ($1, $2, 'solved') ON CONFLICT DO NOTHING",
    )
    .bind(author_id)
    .bind(pid)
    .execute(&server.state.pool)
    .await
    .unwrap();

    // 3. Author posts solution, tipper likes & tips, author gets notification
    let sol_resp = author
        .post(
            &format!("/api/v1/problems/{pid}/solutions"),
            json!({
                "title": "O(1) Direct Addition",
                "summary": "Time O(1), Space O(1)",
                "language_id": 1,
                "content_md": "Read two integers a and b and print their sum a + b directly."
            }),
        )
        .await;
    assert_eq!(sol_resp.status(), StatusCode::OK);
    let sol_id = sol_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    // An author cannot edit a solution that was hidden by reports.
    sqlx::query("UPDATE solutions SET status = 'hidden_by_reports' WHERE id = $1")
        .bind(sol_id)
        .execute(&server.state.pool)
        .await
        .unwrap();
    assert_eq!(
        author
            .patch(
                &format!("/api/v1/solutions/{sol_id}"),
                json!({ "title": "O(1) Direct Addition" }),
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE solutions SET status = 'published' WHERE id = $1")
        .bind(sol_id)
        .execute(&server.state.pool)
        .await
        .unwrap();

    // An existing solution keeps editing when its language is later disabled.
    sqlx::query("UPDATE languages SET enabled = false WHERE id = 1")
        .execute(&server.state.pool)
        .await
        .unwrap();
    assert_eq!(
        author
            .patch(
                &format!("/api/v1/solutions/{sol_id}"),
                json!({
                    "title": "O(1) Direct Addition",
                    "summary": "Time O(1), Space O(1)",
                    "language_id": 1,
                    "content_md": "Read two integers a and b and print their sum a + b directly."
                }),
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .patch(
                &format!("/api/v1/admin/languages/{}", 1),
                json!({ "enabled": true }),
            )
            .await
            .status(),
        StatusCode::OK
    );

    // Self-like rejected
    assert_eq!(
        author
            .post(&format!("/api/v1/solutions/{sol_id}/like"), json!({}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    // Tipper likes & tips
    assert_eq!(
        tipper
            .post(&format!("/api/v1/solutions/{sol_id}/like"), json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let tip_resp = tipper
        .post(
            &format!("/api/v1/solutions/{sol_id}/tip"),
            json!({ "amount": 15, "message": "Very clear!", "client_request_id": "api-tip-1" }),
        )
        .await;
    assert_eq!(tip_resp.status(), StatusCode::OK);
    let tip_json: Value = tip_resp.json().await.unwrap();
    assert_eq!(tip_json["tipper_balance_after"], 85);
    assert_eq!(tip_json["solution_tip_points_total"], 15);

    // Admin features solution (audited + notifies author)
    assert_eq!(
        admin
            .post(
                &format!("/api/v1/admin/solutions/{sol_id}/moderate"),
                json!({ "action": "feature", "reason": "Great writeup" }),
            )
            .await
            .status(),
        StatusCode::OK
    );

    // Author checks notifications (points adjusted + tip + featured >= 3)
    let unread: Value = author
        .get("/api/v1/notifications/unread-count")
        .await
        .json()
        .await
        .unwrap();
    assert!(unread["unread_count"].as_i64().unwrap() >= 3);
    assert_eq!(
        author
            .post("/api/v1/notifications/read-all", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let unread_after: Value = author
        .get("/api/v1/notifications/unread-count")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(unread_after["unread_count"], 0);

    // 4. Active sessions management (2nd login -> list -> revoke other)
    let mut tipper_second = TestClient::new(&server);
    tipper_second.login(&tipper_name, &tipper_pass).await;
    let sess_list: Value = tipper
        .get("/api/v1/auth/sessions")
        .await
        .json()
        .await
        .unwrap();
    let sess_items = sess_list["items"].as_array().unwrap();
    assert_eq!(sess_items.len(), 2);
    let other_pub_id = sess_items
        .iter()
        .find(|s| s["is_current"] == false)
        .unwrap()["public_id"]
        .as_str()
        .unwrap();
    // Cross-user revoke fails with 404
    assert_eq!(
        author
            .delete(&format!("/api/v1/auth/sessions/{other_pub_id}"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    // Owner revokes other session
    assert_eq!(
        tipper
            .delete(&format!("/api/v1/auth/sessions/{other_pub_id}"))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    // 5. Self-service email change (issue OTP directly via state + call /api/v1/auth/change-email)
    let new_email = format!("{}@example.com", uniq("newmail18"));
    let code = server
        .state
        .email_otp
        .issue_code(hgoj_api::mail::EmailPurpose::ChangeEmail, &new_email)
        .await;
    let change_resp = tipper
        .post(
            "/api/v1/auth/change-email",
            json!({
                "current_password": tipper_pass,
                "new_email": new_email,
                "code": code
            }),
        )
        .await;
    assert_eq!(change_resp.status(), StatusCode::OK);
    let change_json: Value = change_resp.json().await.unwrap();
    assert_eq!(change_json["user"]["email"], new_email);
    assert_eq!(change_json["user"]["email_verified"], true);
    assert!(change_json["csrf_token"].as_str().unwrap().len() >= 16);
}

fn tiny_png() -> Vec<u8> {
    let mut img = image::RgbImage::new(4, 4);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgb([(x * 40) as u8, (y * 40) as u8, 120]);
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

async fn upload_with_fields(
    cli: &TestClient,
    purpose: Option<&str>,
    scope_id: Option<i64>,
    filename: &str,
    bytes: &[u8],
) -> Response {
    let boundary = "----HgojAssetBoundary7MA4YWxkTrZu0gW";
    let mut body = Vec::new();
    if let Some(purpose) = purpose {
        write!(
            &mut body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"purpose\"\r\n\r\n{purpose}\r\n"
        )
        .unwrap();
    }
    if let Some(scope_id) = scope_id {
        write!(
            &mut body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"scope_id\"\r\n\r\n{scope_id}\r\n"
        )
        .unwrap();
    }
    write!(
        &mut body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .unwrap();
    body.extend_from_slice(bytes);
    write!(&mut body, "\r\n--{boundary}--\r\n").unwrap();

    let mut req = cli
        .http
        .post(format!("{}/api/v1/assets", cli.base_url))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header("x-csrf-token", &cli.csrf)
        .header("origin", &cli.origin)
        .body(body);
    if let Some(ref sid) = cli.sid {
        req = req.header("cookie", format!("hgoj_sid={}", sid));
    }
    req.send().await.unwrap()
}

#[tokio::test]
async fn v3_19_asset_public_ids_visibility_ranges_and_avatar_review() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_admin_id, admin_user, admin_pass) =
        seed_user(&server, "asset_admin", UserRole::Admin).await;
    let (user_id, user_name, user_pass) = seed_user(&server, "asset_user", UserRole::User).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;
    let mut anon = TestClient::new(&server);
    anon.init_session().await;

    // 1. Upload an unbound image; the response exposes only the public id.
    let png = tiny_png();
    let resp = upload_with_fields(&admin, None, None, "pic.png", &png).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let uploaded: Value = resp.json().await.unwrap();
    let public_id = uploaded["public_id"].as_str().unwrap().to_string();
    assert!(uploaded.get("id").is_none(), "internal id must never leak");
    assert_eq!(
        uploaded["url"].as_str().unwrap(),
        format!("/api/v1/assets/{public_id}")
    );

    // 2. Unbound assets are private to the uploader; anonymous gets 404.
    let owner_read = admin.get(&format!("/api/v1/assets/{public_id}")).await;
    assert_eq!(owner_read.status(), StatusCode::OK);
    let anon_read = anon.get(&format!("/api/v1/assets/{public_id}")).await;
    assert_eq!(anon_read.status(), StatusCode::NOT_FOUND);

    // 3. Numeric and malformed ids are always 404 (no enumerable internal ids).
    assert_eq!(
        anon.get("/api/v1/assets/123").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        anon.get("/api/v1/assets/not-a-uuid").await.status(),
        StatusCode::NOT_FOUND
    );

    // 4. Range + ETag/304 on the owner read.
    let etag = owner_read
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let url = format!("{}/api/v1/assets/{public_id}", admin.base_url);
    let ranged = admin
        .http
        .get(&url)
        .header("range", "bytes=0-3")
        .header("cookie", format!("hgoj_sid={}", admin.sid.clone().unwrap()))
        .send()
        .await
        .unwrap();
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(ranged.bytes().await.unwrap().len(), 4);

    let multi = admin
        .http
        .get(&url)
        .header("range", "bytes=0-1,3-4")
        .header("cookie", format!("hgoj_sid={}", admin.sid.clone().unwrap()))
        .send()
        .await
        .unwrap();
    assert_eq!(multi.status(), StatusCode::RANGE_NOT_SATISFIABLE);

    let not_modified = admin
        .http
        .get(&url)
        .header("if-none-match", &etag)
        .header("cookie", format!("hgoj_sid={}", admin.sid.clone().unwrap()))
        .send()
        .await
        .unwrap();
    assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);

    // 5. Bind the asset to a visible problem by saving its Markdown URL.
    let create = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Asset Problem"),
                "statement_md": format!("![pic](/api/v1/assets/{public_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let problem: Value = create.json().await.unwrap();
    let problem_id = problem["id"].as_i64().unwrap();

    // Now the asset is referenced: soft delete must be rejected with 409.
    let blocked = admin.delete(&format!("/api/v1/assets/{public_id}")).await;
    assert_eq!(blocked.status(), StatusCode::CONFLICT);
    let blocked_body: Value = blocked.json().await.unwrap();
    assert_eq!(blocked_body["error"]["code"], "asset_referenced");

    // 6. Avatars: pending is visible only to the uploader/admin; approval flips the public URL.
    let mut user = TestClient::new(&server);
    user.login(&user_name, &user_pass).await;
    let avatar_resp = user
        .post_multipart_file(
            "/api/v1/users/me/avatar",
            "file",
            "avatar.png",
            "image/png",
            &png,
        )
        .await;
    assert_eq!(avatar_resp.status(), StatusCode::ACCEPTED);
    let avatar_body: Value = avatar_resp.json().await.unwrap();
    let avatar_id = avatar_body["avatar"]["pending"]["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        anon.get(&format!("/api/v1/assets/{avatar_id}"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        user.get(&format!("/api/v1/assets/{avatar_id}"))
            .await
            .status(),
        StatusCode::OK
    );

    let approve = admin
        .post(
            &format!("/api/v1/admin/avatars/{avatar_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(approve.status(), StatusCode::OK);
    let avatar_status = user.get("/api/v1/users/me/avatar").await;
    assert_eq!(avatar_status.status(), StatusCode::OK);
    let avatar_status: Value = avatar_status.json().await.unwrap();
    assert_eq!(avatar_status["is_custom"], true);
    assert_eq!(
        avatar_status["avatar_url"].as_str().unwrap(),
        format!("/api/v1/assets/{avatar_id}")
    );
    let public_avatar = anon.get(&format!("/api/v1/assets/{avatar_id}")).await;
    assert_eq!(public_avatar.status(), StatusCode::OK);
    assert_eq!(
        public_avatar
            .headers()
            .get("cache-control")
            .unwrap()
            .to_str()
            .unwrap(),
        "public, max-age=31536000, immutable"
    );

    // 7. Avatar reset clears the pointer and moves the old asset to trash.
    let reset = admin
        .delete(&format!("/api/v1/admin/users/{user_id}/avatar"))
        .await;
    assert_eq!(reset.status(), StatusCode::OK);
    let cleared: Value = user
        .get("/api/v1/users/me/avatar")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(cleared["is_custom"], false);
    assert_eq!(cleared["approved"], Value::Null);

    let _ = problem_id;
}

#[tokio::test]
async fn v3_19_problem_package_roundtrip_rewrites_asset_ids() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_admin_id, admin_user, admin_pass) =
        seed_user(&server, "pkg_admin", UserRole::Admin).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;

    let png = tiny_png();
    let upload = upload_with_fields(&admin, None, None, "statement.png", &png).await;
    assert_eq!(upload.status(), StatusCode::CREATED);
    let uploaded: Value = upload.json().await.unwrap();
    let old_asset = uploaded["public_id"].as_str().unwrap().to_string();

    let create = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Package Roundtrip"),
                "statement_md": format!("See ![pic](/api/v1/assets/{old_asset})"),
                "input_md": "in",
                "output_md": "out",
                "hint_md": format!("![hint](/api/v1/assets/{old_asset}/thumb)"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let problem: Value = create.json().await.unwrap();
    let problem_id = problem["id"].as_i64().unwrap();

    let zip = make_testdata_zip(&[("1.in", b"1 2\n"), ("1.out", b"3\n")]);
    let testdata = admin
        .post_multipart_file(
            &format!("/api/v1/admin/problems/{problem_id}/testdata"),
            "file",
            "testdata.zip",
            "application/zip",
            &zip,
        )
        .await;
    assert_eq!(testdata.status(), StatusCode::OK);

    let export = admin
        .get(&format!(
            "/api/v1/admin/problems/{problem_id}/export/package"
        ))
        .await;
    assert_eq!(export.status(), StatusCode::OK);
    assert!(export
        .headers()
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("zip"));
    let package = export.bytes().await.unwrap();
    assert!(!package.is_empty());

    let import = admin
        .post_multipart_file(
            "/api/v1/admin/problems/import/package",
            "file",
            "package.zip",
            "application/zip",
            &package,
        )
        .await;
    assert_eq!(import.status(), StatusCode::CREATED);
    let imported: Value = import.json().await.unwrap();
    let new_id = imported["problem_id"].as_i64().unwrap();
    assert_ne!(new_id, problem_id);
    assert_eq!(imported["imported_assets"], 1);

    let fetched: Value = admin
        .get(&format!("/api/v1/problems/{new_id}"))
        .await
        .json()
        .await
        .unwrap();
    let statement = fetched["statement_md"].as_str().unwrap();
    assert!(
        !statement.contains(&old_asset),
        "old public id must be rewritten"
    );
    let new_asset = statement
        .split("/api/v1/assets/")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap()
        .to_string();
    assert_ne!(new_asset, old_asset);
    assert_eq!(
        admin
            .get(&format!("/api/v1/assets/{new_asset}"))
            .await
            .status(),
        StatusCode::OK
    );

    let info: Value = admin
        .get(&format!("/api/v1/admin/problems/{new_id}/testdata"))
        .await
        .json()
        .await
        .unwrap();
    assert!(!info["paired_cases"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn v3_19_hidden_content_cannot_reference_global_assets() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_admin_id, admin_user, admin_pass) =
        seed_user(&server, "asset_guard", UserRole::Admin).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;

    let png = tiny_png();
    let upload = upload_with_fields(&admin, Some("global"), None, "global.png", &png).await;
    assert_eq!(upload.status(), StatusCode::CREATED);
    let uploaded: Value = upload.json().await.unwrap();
    let global_id = uploaded["public_id"].as_str().unwrap().to_string();

    // Hidden problem creation with a global asset is rejected.
    let hidden = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Hidden Global"),
                "statement_md": format!("![x](/api/v1/assets/{global_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": false
            }),
        )
        .await;
    assert_eq!(hidden.status(), StatusCode::BAD_REQUEST);
    let body: Value = hidden.json().await.unwrap();
    assert_eq!(body["error"]["code"], "asset_public_scope_forbidden");

    // A public problem may use it, but flipping to hidden is rejected on save.
    let public = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Public Global"),
                "statement_md": format!("![x](/api/v1/assets/{global_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(public.status(), StatusCode::CREATED);
    let public: Value = public.json().await.unwrap();
    let problem_id = public["id"].as_i64().unwrap();

    let flip = admin
        .patch(
            &format!("/api/v1/admin/problems/{problem_id}"),
            json!({ "is_visible": false }),
        )
        .await;
    assert_eq!(flip.status(), StatusCode::BAD_REQUEST);
    let flipped: Value = flip.json().await.unwrap();
    assert_eq!(flipped["error"]["code"], "asset_public_scope_forbidden");

    // The global asset remains public, so anonymous reads still work.
    let mut anon = TestClient::new(&server);
    anon.init_session().await;
    assert_eq!(
        anon.get(&format!("/api/v1/assets/{global_id}"))
            .await
            .status(),
        StatusCode::OK
    );
}

/// Full API-level acceptance against a real S3-compatible bucket: SILO (CI/local) or
/// Alibaba OSS (pre-release). Set TEST_SILO_* or TEST_OSS_*; skipped otherwise.
/// Objects use a unique `hgoj-ci/...` prefix and are purged afterwards.
#[tokio::test]
async fn v3_19_oss_full_asset_package_acceptance() {
    let Some(server) = start_server().await else {
        return;
    };
    let (region, bucket, endpoint, access, secret, provider, style, disable_bulk, prefix, label) =
        if let (Ok(endpoint), Ok(access), Ok(secret)) = (
            std::env::var("TEST_RUSTFS_ENDPOINT"),
            std::env::var("TEST_RUSTFS_ACCESS_KEY_ID"),
            std::env::var("TEST_RUSTFS_SECRET_ACCESS_KEY"),
        ) {
            (
                std::env::var("TEST_RUSTFS_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
                std::env::var("TEST_RUSTFS_BUCKET").unwrap_or_else(|_| "hgoj-test".to_string()),
                endpoint,
                access,
                secret,
                "rustfs",
                "path",
                false,
                std::env::var("TEST_RUSTFS_PREFIX").unwrap_or_else(|_| {
                    format!(
                        "hgoj-ci/rustfs-{}/",
                        &Uuid::new_v4().simple().to_string()[..10]
                    )
                }),
                "RustFS",
            )
        } else if let (Ok(endpoint), Ok(access), Ok(secret)) = (
            std::env::var("TEST_SILO_ENDPOINT"),
            std::env::var("TEST_SILO_ACCESS_KEY_ID"),
            std::env::var("TEST_SILO_SECRET_ACCESS_KEY"),
        ) {
            (
                std::env::var("TEST_SILO_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
                std::env::var("TEST_SILO_BUCKET").unwrap_or_else(|_| "hgoj-test".to_string()),
                endpoint,
                access,
                secret,
                "generic",
                "path",
                false,
                std::env::var("TEST_SILO_PREFIX").unwrap_or_else(|_| {
                    format!(
                        "hgoj-ci/silo-{}/",
                        &Uuid::new_v4().simple().to_string()[..10]
                    )
                }),
                "SILO",
            )
        } else if let (Ok(region), Ok(bucket), Ok(access), Ok(secret)) = (
            std::env::var("TEST_OSS_REGION"),
            std::env::var("TEST_OSS_BUCKET"),
            std::env::var("TEST_OSS_ACCESS_KEY_ID"),
            std::env::var("TEST_OSS_SECRET_ACCESS_KEY"),
        ) {
            (
                region,
                bucket,
                std::env::var("TEST_OSS_ENDPOINT").unwrap_or_default(),
                access,
                secret,
                "aliyun_oss",
                "virtual",
                true,
                std::env::var("TEST_OSS_PREFIX").unwrap_or_else(|_| {
                    format!(
                        "hgoj-ci/oss-{}/",
                        &Uuid::new_v4().simple().to_string()[..10]
                    )
                }),
                "OSS",
            )
        } else {
            if std::env::var("CI_REQUIRE_OSS").ok().as_deref() == Some("1") {
                panic!("S3 acceptance requested but TEST_SILO_* / TEST_OSS_* is missing");
            }
            eprintln!("skipping S3 acceptance: TEST_SILO_* / TEST_OSS_* not configured");
            return;
        };

    let (_admin_id, admin_user, admin_pass) = seed_user(
        &server,
        &format!("{}_admin", label.to_lowercase()),
        UserRole::Admin,
    )
    .await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;

    let storage_body = json!({
        "storage": {
            "backend": "s3",
            "s3_provider": provider,
            "s3_region": region,
            "s3_bucket": bucket,
            "s3_endpoint": endpoint,
            "s3_prefix": prefix.trim_end_matches('/'),
            "s3_addressing_style": style,
            "s3_disable_bulk_delete": disable_bulk,
            "s3_access_key": access,
            "s3_secret_key": secret,
            "upload_rate_per_min": 30
        }
    });
    let configure = admin.put("/api/v1/admin/storage", storage_body).await;
    assert_eq!(configure.status(), StatusCode::OK);
    let settings: Value = configure.json().await.unwrap();
    assert_eq!(settings["default_backend"], "s3");
    assert_eq!(settings["s3_configured"], true);

    let test = admin
        .post("/api/v1/admin/storage/test", json!({ "backend": "s3" }))
        .await;
    assert_eq!(test.status(), StatusCode::OK);
    assert_eq!(test.json::<Value>().await.unwrap()["ok"], true);

    let png = tiny_png();
    let upload = upload_with_fields(&admin, None, None, "s3.png", &png).await;
    assert_eq!(upload.status(), StatusCode::CREATED);
    let uploaded: Value = upload.json().await.unwrap();
    let asset_id = uploaded["public_id"].as_str().unwrap().to_string();

    assert_eq!(
        admin
            .get(&format!("/api/v1/assets/{asset_id}"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .get(&format!("/api/v1/assets/{asset_id}/thumb"))
            .await
            .status(),
        StatusCode::OK
    );
    let url = format!("{}/api/v1/assets/{asset_id}", admin.base_url);
    let ranged = admin
        .http
        .get(&url)
        .header("range", "bytes=0-2")
        .header("cookie", format!("hgoj_sid={}", admin.sid.clone().unwrap()))
        .send()
        .await
        .unwrap();
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);

    let create = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("OSS Package"),
                "statement_md": format!("![oss](/api/v1/assets/{asset_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let problem: Value = create.json().await.unwrap();
    let problem_id = problem["id"].as_i64().unwrap();

    let zip = make_testdata_zip(&[("1.in", b"1\n"), ("1.out", b"2\n")]);
    let testdata = admin
        .post_multipart_file(
            &format!("/api/v1/admin/problems/{problem_id}/testdata"),
            "file",
            "testdata.zip",
            "application/zip",
            &zip,
        )
        .await;
    assert_eq!(testdata.status(), StatusCode::OK);

    let export = admin
        .get(&format!(
            "/api/v1/admin/problems/{problem_id}/export/package"
        ))
        .await;
    assert_eq!(export.status(), StatusCode::OK);
    let package = export.bytes().await.unwrap();
    let import = admin
        .post_multipart_file(
            "/api/v1/admin/problems/import/package",
            "file",
            "package.zip",
            "application/zip",
            &package,
        )
        .await;
    assert_eq!(import.status(), StatusCode::CREATED);

    // Cleanup: find the imported asset id, delete both problems (assets are soft-deleted),
    // then purge every object this run created under the test prefix.
    let imported: Value = import.json().await.unwrap();
    let imported_problem = imported["problem_id"].as_i64().unwrap();
    let imported_problem_body: Value = admin
        .get(&format!("/api/v1/problems/{imported_problem}"))
        .await
        .json()
        .await
        .unwrap();
    let imported_statement = imported_problem_body["statement_md"].as_str().unwrap();
    let imported_asset = imported_statement
        .split("/api/v1/assets/")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap()
        .to_string();

    let _ = admin
        .delete(&format!("/api/v1/admin/problems/{problem_id}"))
        .await;
    let _ = admin
        .delete(&format!("/api/v1/admin/problems/{imported_problem}"))
        .await;
    for public_id in [asset_id, imported_asset] {
        let purge = admin
            .delete(&format!("/api/v1/admin/assets/{public_id}/purge"))
            .await;
        assert_eq!(purge.status(), StatusCode::OK);
    }

    // Restore local backend so later tests are not affected by shared settings.
    let reset = admin
        .put(
            "/api/v1/admin/storage",
            json!({ "storage": { "backend": "local" } }),
        )
        .await;
    assert_eq!(reset.status(), StatusCode::OK);
}

#[tokio::test]
async fn v3_19_security_and_lifecycle_regressions() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_admin_id, admin_user, admin_pass) =
        seed_user(&server, "reg_admin", UserRole::Admin).await;
    let (_teacher_id, teacher_user, teacher_pass) =
        seed_user(&server, "reg_teacher", UserRole::Teacher).await;
    let (_user_id, user_name, user_pass) = seed_user(&server, "reg_user", UserRole::User).await;

    let mut admin = TestClient::new(&server);
    admin.login(&admin_user, &admin_pass).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_user, &teacher_pass).await;
    let mut user = TestClient::new(&server);
    user.login(&user_name, &user_pass).await;
    let mut anon = TestClient::new(&server);
    anon.init_session().await;

    // 1. Avatar upload must reject non-image attachments (e.g. PDF).
    let pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n";
    let bad_avatar = user
        .post_multipart_file(
            "/api/v1/users/me/avatar",
            "file",
            "evil.pdf",
            "application/pdf",
            pdf,
        )
        .await;
    assert_eq!(bad_avatar.status(), StatusCode::BAD_REQUEST);
    let bad_body: Value = bad_avatar.json().await.unwrap();
    assert_eq!(bad_body["error"]["code"], "asset_type_not_allowed");

    // 2. Rejecting a second pending avatar must NOT drop reference protection on the user's
    //    already-approved custom avatar.
    let png = tiny_png();
    let av1_resp = user
        .post_multipart_file(
            "/api/v1/users/me/avatar",
            "file",
            "a1.png",
            "image/png",
            &png,
        )
        .await;
    assert_eq!(av1_resp.status(), StatusCode::ACCEPTED);
    let av1_id = av1_resp.json::<Value>().await.unwrap()["avatar"]["pending"]["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        admin
            .post(
                &format!("/api/v1/admin/avatars/{av1_id}/approve"),
                json!({})
            )
            .await
            .status(),
        StatusCode::OK
    );

    let av2_resp = user
        .post_multipart_file(
            "/api/v1/users/me/avatar",
            "file",
            "a2.png",
            "image/png",
            &png,
        )
        .await;
    assert_eq!(av2_resp.status(), StatusCode::ACCEPTED);
    let av2_id = av2_resp.json::<Value>().await.unwrap()["avatar"]["pending"]["public_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Pending avatars must be excluded from `unreferenced=true`.
    let unref_body: Value = admin
        .get("/api/v1/admin/assets?unreferenced=true&page_size=100")
        .await
        .json()
        .await
        .unwrap();
    let unref_ids: Vec<&str> = unref_body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|it| it["public_id"].as_str())
        .collect();
    assert!(
        !unref_ids.contains(&av2_id.as_str()),
        "unreferenced filter must exclude avatars"
    );

    assert_eq!(
        admin
            .post(
                &format!("/api/v1/admin/avatars/{av2_id}/reject"),
                json!({ "reason": "blurry" })
            )
            .await
            .status(),
        StatusCode::OK
    );
    let del_av1 = admin.delete(&format!("/api/v1/assets/{av1_id}")).await;
    assert_eq!(
        del_av1.status(),
        StatusCode::CONFLICT,
        "approved avatar must remain reference-protected after rejecting a newer pending upload"
    );

    // 3. Restoring a soft-deleted Global asset must preserve scope=global and public readability,
    //    and thumbnail responses must be inline.
    let g_resp = upload_with_fields(&admin, Some("global"), None, "g.png", &png).await;
    assert_eq!(g_resp.status(), StatusCode::CREATED);
    let g_id = g_resp.json::<Value>().await.unwrap()["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    let thumb_resp = anon.get(&format!("/api/v1/assets/{g_id}/thumb")).await;
    assert_eq!(thumb_resp.status(), StatusCode::OK);
    assert!(
        thumb_resp
            .headers()
            .get("content-disposition")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("inline;"),
        "thumbnail must be served inline"
    );
    assert_eq!(
        admin
            .delete(&format!("/api/v1/assets/{g_id}"))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin
            .post(&format!("/api/v1/assets/{g_id}/restore"), json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        anon.get(&format!("/api/v1/assets/{g_id}")).await.status(),
        StatusCode::OK,
        "restored global asset must remain publicly readable"
    );

    // 4. Batch-hiding a problem referencing a Global asset must be rejected.
    let pub_prob_resp = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Batch Hide Global"),
                "statement_md": format!("![g](/api/v1/assets/{g_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(pub_prob_resp.status(), StatusCode::CREATED);
    let pub_prob_id = pub_prob_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();
    let batch_hide = admin
        .post(
            "/api/v1/admin/problems/batch",
            json!({ "problem_ids": [pub_prob_id], "is_visible": false }),
        )
        .await;
    assert_eq!(batch_hide.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        batch_hide.json::<Value>().await.unwrap()["error"]["code"],
        "asset_public_scope_forbidden"
    );

    // 5. Hidden problem mounted in an upcoming public contest must NOT leak its asset before start_at.
    let hid_asset_resp = upload_with_fields(&admin, None, None, "secret.png", &png).await;
    assert_eq!(hid_asset_resp.status(), StatusCode::CREATED);
    let hid_asset_id = hid_asset_resp.json::<Value>().await.unwrap()["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    let hid_prob_resp = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("Upcoming Secret"),
                "statement_md": format!("![s](/api/v1/assets/{hid_asset_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": false
            }),
        )
        .await;
    assert_eq!(hid_prob_resp.status(), StatusCode::CREATED);
    let hid_prob_id = hid_prob_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    let start_future = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();
    let end_future = (chrono::Utc::now() + chrono::Duration::hours(4)).to_rfc3339();
    let upcoming = admin
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("Upcoming Contest"),
                "description_md": "soon",
                "start_at": start_future,
                "end_at": end_future,
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(upcoming.status(), StatusCode::CREATED);
    let upcoming_id = upcoming.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        admin
            .put(
                &format!("/api/v1/admin/contests/{upcoming_id}/problems"),
                json!({ "problems": [{ "problem_id": hid_prob_id, "label": "A", "ordinal": 0 }] })
            )
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        user.get(&format!("/api/v1/assets/{hid_asset_id}"))
            .await
            .status(),
        StatusCode::NOT_FOUND,
        "regular user must not read hidden contest problem asset before contest starts"
    );

    // 6. Teacher can preview assets bound to their own hidden contest.
    let tc_asset_resp = upload_with_fields(&teacher, Some("contest"), None, "t.png", &png).await;
    assert_eq!(tc_asset_resp.status(), StatusCode::CREATED);
    let tc_asset_id = tc_asset_resp.json::<Value>().await.unwrap()["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    let tc_contest = teacher
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("Teacher Hidden Contest"),
                "description_md": format!("![t](/api/v1/assets/{tc_asset_id})"),
                "start_at": start_future,
                "end_at": end_future,
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": false
            }),
        )
        .await;
    assert_eq!(tc_contest.status(), StatusCode::CREATED);
    assert_eq!(
        teacher
            .get(&format!("/api/v1/assets/{tc_asset_id}"))
            .await
            .status(),
        StatusCode::OK,
        "teacher must be able to preview assets of own hidden contest"
    );
    assert_eq!(
        user.get(&format!("/api/v1/assets/{tc_asset_id}"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );

    // 7. JPEG package roundtrip (re-encoded bytes differ from raw) + one-shot direct tickets.
    let mut jpg_img = image::RgbImage::new(32, 16);
    for (x, y, px) in jpg_img.enumerate_pixels_mut() {
        *px = image::Rgb([(x * 5) as u8, (y * 9) as u8, 200]);
    }
    let mut raw_jpg = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw_jpg, 50);
    image::ImageEncoder::write_image(
        enc,
        jpg_img.as_raw(),
        jpg_img.width(),
        jpg_img.height(),
        image::ExtendedColorType::Rgb8,
    )
    .unwrap();
    let jpg_up = upload_with_fields(&admin, None, None, "photo.jpg", &raw_jpg).await;
    assert_eq!(jpg_up.status(), StatusCode::CREATED);
    let jpg_id = jpg_up.json::<Value>().await.unwrap()["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    let jpg_prob = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("JPEG Package"),
                "statement_md": format!("![j](/api/v1/assets/{jpg_id})"),
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "difficulty": 100,
                "is_visible": true
            }),
        )
        .await;
    assert_eq!(jpg_prob.status(), StatusCode::CREATED);
    let jpg_prob_id = jpg_prob.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    // Direct export ticket (single-use + no-referrer header).
    let exp_ticket_resp = admin
        .post(
            &format!("/api/v1/admin/problems/{jpg_prob_id}/export/package/ticket"),
            json!({}),
        )
        .await;
    assert_eq!(exp_ticket_resp.status(), StatusCode::OK);
    let exp_ticket: Value = exp_ticket_resp.json().await.unwrap();
    let exp_url = exp_ticket["url"].as_str().unwrap().to_string();
    let direct_exp = anon.get(&exp_url).await;
    assert_eq!(direct_exp.status(), StatusCode::OK);
    assert_eq!(
        direct_exp
            .headers()
            .get("referrer-policy")
            .unwrap()
            .to_str()
            .unwrap(),
        "no-referrer"
    );
    let pkg_bytes = direct_exp.bytes().await.unwrap();
    // Replay of one-shot export ticket must fail.
    assert_eq!(anon.get(&exp_url).await.status(), StatusCode::FORBIDDEN);

    // Direct import ticket (Bearer auth, single-use, JPEG sha256 verification succeeds).
    let imp_ticket_resp = admin
        .post("/api/v1/admin/problems/import/package/ticket", json!({}))
        .await;
    assert_eq!(imp_ticket_resp.status(), StatusCode::OK);
    let imp_ticket: Value = imp_ticket_resp.json().await.unwrap();
    let imp_token = imp_ticket["ticket"].as_str().unwrap().to_string();
    let imp_url = format!("{}{}", admin.base_url, imp_ticket["url"].as_str().unwrap());

    let boundary = "----HgojDirectPkgBoundary";
    let mut body = Vec::new();
    write!(
        &mut body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"pkg.zip\"\r\nContent-Type: application/zip\r\n\r\n"
    )
    .unwrap();
    body.extend_from_slice(&pkg_bytes);
    write!(&mut body, "\r\n--{boundary}--\r\n").unwrap();

    let direct_imp = admin
        .http
        .post(&imp_url)
        .header("authorization", format!("Bearer {imp_token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(direct_imp.status(), StatusCode::CREATED);
    let direct_imp_json: Value = direct_imp.json().await.unwrap();
    assert_eq!(direct_imp_json["imported_assets"], 1);

    // Replay of one-shot import ticket must fail.
    let replay_imp = admin
        .http
        .post(&imp_url)
        .header("authorization", format!("Bearer {imp_token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .unwrap();
    assert_eq!(replay_imp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn site_default_theme_admin_read_write_and_validation() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "thadm", UserRole::Admin).await;
    let (_uid, user_u, user_p) = seed_user(&server, "thusr", UserRole::User).await;

    let mut anon = TestClient::new(&server);
    let original_site: Value = anon.get("/api/v1/site").await.json().await.unwrap();
    let original = original_site["default_theme"]
        .as_str()
        .unwrap_or("classic")
        .to_string();

    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let updated = admin
        .patch("/api/v1/admin/settings", json!({ "default_theme": "nord" }))
        .await;
    assert_eq!(updated.status(), StatusCode::OK);
    let updated_body: Value = updated.json().await.unwrap();
    assert_eq!(updated_body["default_theme"], "nord");

    // Public read reflects the saved site default.
    let public_site: Value = anon.get("/api/v1/site").await.json().await.unwrap();
    assert_eq!(public_site["default_theme"], "nord");

    // Non-admin cannot change the default theme.
    let mut user = TestClient::new(&server);
    user.login(&user_u, &user_p).await;
    let denied = user
        .patch("/api/v1/admin/settings", json!({ "default_theme": "geek" }))
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    // Unknown ids are rejected by the typed request body.
    let invalid = admin
        .patch("/api/v1/admin/settings", json!({ "default_theme": "neon" }))
        .await;
    assert!(invalid.status().is_client_error());
    let still_nord: Value = anon.get("/api/v1/site").await.json().await.unwrap();
    assert_eq!(still_nord["default_theme"], "nord");

    // Restore the prior value for other tests sharing the database.
    let restored = admin
        .patch(
            "/api/v1/admin/settings",
            json!({ "default_theme": original }),
        )
        .await;
    assert_eq!(restored.status(), StatusCode::OK);
}

#[tokio::test]
async fn contest_clarifications_visibility_timing_rate_limit_and_withdraw() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "clar_admin", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "clar_teacher", UserRole::Teacher).await;
    let (_u1, user1_u, user1_p) = seed_user(&server, "clar_u1", UserRole::User).await;
    let (_u2, _user2_u, user2_p) = seed_user(&server, "clar_u2", UserRole::User).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;
    let mut user1 = TestClient::new(&server);
    user1.login(&user1_u, &user1_p).await;
    let mut user2 = TestClient::new(&server);
    user2.login(&_user2_u, &user2_p).await;

    let problem: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("ClarProblem"),
                "statement_md": "sum",
                "sample_input": "1 2",
                "sample_output": "3",
                "difficulty": 100,
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let pid = problem["id"].as_i64().unwrap();

    let now = Utc::now();
    let contest: Value = teacher
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("ClarContest"),
                "start_at": (now - Duration::minutes(10)).to_rfc3339(),
                "end_at": (now + Duration::hours(2)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let cid = contest["id"].as_i64().unwrap();
    let attach = teacher
        .put(
            &format!("/api/v1/admin/contests/{cid}/problems"),
            json!({ "problems": [{ "problem_id": pid, "label": "A", "ordinal": 0, "score": 100 }] }),
        )
        .await;
    assert_eq!(attach.status(), StatusCode::OK);

    // Cross-contest problem is rejected.
    let other_pid = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("OtherProblem"),
                "statement_md": "x",
                "difficulty": 100,
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let cross = user1
        .post(
            &format!("/api/v1/contests/{cid}/clarifications"),
            json!({ "question_md": "are samples enough?", "problem_id": other_pid }),
        )
        .await;
    assert_eq!(cross.status(), StatusCode::BAD_REQUEST);

    let created: Value = user1
        .post(
            &format!("/api/v1/contests/{cid}/clarifications"),
            json!({ "question_md": "Is the answer 64-bit?", "label": "A" }),
        )
        .await
        .json()
        .await
        .unwrap();
    let clar_id = created["id"].as_i64().unwrap();
    assert_eq!(created["is_private"], false);

    let public_list: Value = user2
        .get(&format!("/api/v1/contests/{cid}/clarifications"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(public_list["items"].as_array().unwrap().len(), 1);

    // Manager makes it private: only asker and managers can see it afterwards.
    let hidden = teacher
        .patch(
            &format!("/api/v1/contests/{cid}/clarifications/{clar_id}"),
            json!({ "is_private": true }),
        )
        .await;
    assert_eq!(hidden.status(), StatusCode::OK);
    let user2_list: Value = user2
        .get(&format!("/api/v1/contests/{cid}/clarifications"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(user2_list["items"].as_array().unwrap().len(), 0);
    for client in [&mut user1, &mut teacher, &mut admin] {
        let list: Value = client
            .get(&format!("/api/v1/contests/{cid}/clarifications"))
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
    }

    // Answer -> notification + answer visible to asker.
    let answered = teacher
        .patch(
            &format!("/api/v1/contests/{cid}/clarifications/{clar_id}"),
            json!({ "answer_md": "Yes, use **long long**." }),
        )
        .await;
    assert_eq!(answered.status(), StatusCode::OK);
    let mine: Value = user1
        .get(&format!("/api/v1/contests/{cid}/clarifications"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(mine["items"][0]["answer_md"], "Yes, use **long long**.");

    // Rate limit: 5 per 60 seconds per user.
    for i in 0..4 {
        let r = user1
            .post(
                &format!("/api/v1/contests/{cid}/clarifications"),
                json!({ "question_md": format!("q{i}") }),
            )
            .await;
        assert_eq!(r.status(), StatusCode::CREATED);
    }
    let limited = user1
        .post(
            &format!("/api/v1/contests/{cid}/clarifications"),
            json!({ "question_md": "one too many" }),
        )
        .await;
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);

    // Withdraw own question; others cannot withdraw it.
    let withdraw = user1
        .patch(
            &format!("/api/v1/contests/{cid}/clarifications/{clar_id}"),
            json!({ "withdraw": true }),
        )
        .await;
    assert_eq!(withdraw.status(), StatusCode::OK);
    // Others probing or trying to withdraw a private clarification get 404 (no ID oracle).
    let denied = user2
        .patch(
            &format!("/api/v1/contests/{cid}/clarifications/{clar_id}"),
            json!({ "withdraw": true }),
        )
        .await;
    assert_eq!(denied.status(), StatusCode::NOT_FOUND);

    // Ended contest is read-only for questions.
    let ended: Value = teacher
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("EndedContest"),
                "start_at": (now - Duration::hours(3)).to_rfc3339(),
                "end_at": (now - Duration::hours(1)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let closed = user1
        .post(
            &format!("/api/v1/contests/{}/clarifications", ended["id"]),
            json!({ "question_md": "late question" }),
        )
        .await;
    assert_eq!(closed.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn virtual_round_isolated_from_counts_status_points_and_official_scoreboard() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "virt_admin", UserRole::Admin).await;
    let (_u1, user1_u, user1_p) = seed_user(&server, "virt_u1", UserRole::User).await;
    let (_u2, user2_u, user2_p) = seed_user(&server, "virt_u2", UserRole::User).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut user1 = TestClient::new(&server);
    user1.login(&user1_u, &user1_p).await;
    let mut user2 = TestClient::new(&server);
    user2.login(&user2_u, &user2_p).await;

    let problem: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": uniq("VirtProblem"),
                "statement_md": "sum",
                "sample_input": "1 2",
                "sample_output": "3",
                "difficulty": 100,
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let pid = problem["id"].as_i64().unwrap();
    let now = Utc::now();
    let contest: Value = admin
        .post(
            "/api/v1/admin/contests",
            json!({
                "title": uniq("VirtContest"),
                "start_at": (now - Duration::hours(3)).to_rfc3339(),
                "end_at": (now - Duration::hours(1)).to_rfc3339(),
                "scoring_rule": "acm",
                "is_public": true,
                "is_visible": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let cid = contest["id"].as_i64().unwrap();
    admin
        .put(
            &format!("/api/v1/admin/contests/{cid}/problems"),
            json!({ "problems": [{ "problem_id": pid, "label": "A", "ordinal": 0, "score": 100 }] }),
        )
        .await;

    let before: (i32, i32) =
        sqlx::query_as("SELECT submission_count, accepted_count FROM problems WHERE id = $1")
            .bind(pid)
            .fetch_one(&server.state.pool)
            .await
            .unwrap();

    // Ended contest is required.
    let round: Value = user1
        .post(&format!("/api/v1/contests/{cid}/virtual"), json!({}))
        .await
        .json()
        .await
        .unwrap();
    let rid = round["id"].as_i64().unwrap();
    assert_eq!(round["is_member"], true);

    // A second user joins within the 15-minute window.
    let joined = user2
        .post(
            &format!("/api/v1/contests/{cid}/virtual/{rid}/join"),
            json!({}),
        )
        .await;
    assert_eq!(joined.status(), StatusCode::OK);

    // Inside an active virtual round the participant is re-locked out of solutions and discussion.
    let cp_detail: Value = user1
        .get(&format!("/api/v1/contests/{cid}/problems/A"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(cp_detail["problem"]["solutions_locked"], true);
    let sols = user1
        .get(&format!("/api/v1/problems/{pid}/solutions"))
        .await;
    assert_eq!(sols.status(), StatusCode::FORBIDDEN);
    let comment = user1
        .post(
            "/api/v1/comments",
            json!({ "target_type": "problem", "target_id": pid, "content_md": "during virtual" }),
        )
        .await;
    assert_eq!(comment.status(), StatusCode::FORBIDDEN);

    // Drain queued jobs from other tests, then submit into the virtual round.
    sqlx::query("UPDATE submissions SET status = 'failed' WHERE status = 'queued'")
        .execute(&server.state.pool)
        .await
        .unwrap();
    let sub = user1
        .post(
            "/api/v1/submissions",
            json!({
                "problem_id": pid,
                "contest_id": cid,
                "language_id": 1,
                "source": "int main(){return 0;}",
                "virtual_round_id": rid
            }),
        )
        .await;
    assert_eq!(sub.status(), StatusCode::CREATED);
    let sid = sub.json::<Value>().await.unwrap()["id"].as_i64().unwrap();

    // Finishing as AC must not touch counters, status or points.
    let tok = uniq("virt_tok");
    let claimed = claim_next_submission(
        &server.state.pool,
        "virt-node",
        "virt-api",
        &tok,
        &[1],
        &[pid],
    )
    .await
    .unwrap()
    .expect("claim virtual submission");
    assert_eq!(claimed.id, sid);
    assert_eq!(claimed.virtual_round_id, Some(rid));
    finish_submission(
        &server.state.pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: pid,
            result: JudgeResult::Accepted,
            time_ms: 5,
            memory_kb: 1024,
            pass_rate: Some(1.0),
            judge_detail: vec![],
            score: 100.0,
            score_max: 100,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &tok,
    )
    .await
    .unwrap()
    .unwrap();

    let after: (i32, i32) =
        sqlx::query_as("SELECT submission_count, accepted_count FROM problems WHERE id = $1")
            .bind(pid)
            .fetch_one(&server.state.pool)
            .await
            .unwrap();
    assert_eq!(after, before, "virtual submission must not change counters");
    let status_count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM user_problem_status WHERE user_id = $1 AND problem_id = $2",
    )
    .bind(claimed.user_id)
    .bind(pid)
    .fetch_one(&server.state.pool)
    .await
    .unwrap();
    assert_eq!(status_count.0, 0);

    // Public Status hides it; contest tab shows only the participant's own virtual row.
    let public_list: Value = admin
        .get(&format!("/api/v1/submissions?problem_id={pid}"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(public_list["total"], 0);
    let contest_tab: Value = user1
        .get(&format!("/api/v1/contests/{cid}/submissions"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(contest_tab["total"], 1);

    // Official scoreboard has no row; virtual scoreboard has the AC.
    let official: Value = user1
        .get(&format!("/api/v1/contests/{cid}/scoreboard"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(official["rows"].as_array().unwrap().len(), 0);
    let vboard: Value = user1
        .get(&format!("/api/v1/contests/{cid}/virtual/{rid}/scoreboard"))
        .await
        .json()
        .await
        .unwrap();
    let rows = vboard["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["user_id"], claimed.user_id);
    assert_eq!(rows[0]["solved_count"], 1);

    // Active virtual participant cannot submit outside the round.
    let outside = user1
        .post(
            "/api/v1/submissions",
            json!({ "problem_id": pid, "contest_id": cid, "language_id": 1, "source": "int main(){}" }),
        )
        .await;
    assert_eq!(outside.status(), StatusCode::BAD_REQUEST);

    // Join deadline is enforced.
    sqlx::query("UPDATE contest_virtual_rounds SET join_deadline = now() - interval '1 minute' WHERE id = $1")
        .bind(rid)
        .execute(&server.state.pool)
        .await
        .unwrap();
    let late = user2
        .post(
            &format!("/api/v1/contests/{cid}/virtual/{rid}/join"),
            json!({}),
        )
        .await;
    assert_eq!(late.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn classes_homework_matrix_import_visibility_and_export() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "cls_admin", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "cls_teacher", UserRole::Teacher).await;
    let (_t2id, co_u, co_p) = seed_user(&server, "cls_co", UserRole::Teacher).await;
    let (_s1id, s1_u, s1_p) = seed_user(&server, "cls_s1", UserRole::User).await;
    let (_s2id, s2_u, s2_p) = seed_user(&server, "cls_s2", UserRole::User).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;
    let mut co = TestClient::new(&server);
    co.login(&co_u, &co_p).await;
    let mut s1 = TestClient::new(&server);
    s1.login(&s1_u, &s1_p).await;
    let mut s2 = TestClient::new(&server);
    s2.login(&s2_u, &s2_p).await;

    let slug = uniq("cls").replace('_', "-");
    let class_resp = teacher
        .post(
            "/api/v1/classes",
            json!({ "slug": slug, "name": "Data Structures", "description": "2026" }),
        )
        .await;
    let class_status = class_resp.status();
    let class_text = class_resp.text().await.unwrap();
    assert_eq!(class_status, StatusCode::CREATED, "body={class_text}");
    let class: Value = serde_json::from_str(&class_text).unwrap();
    let cid = class["id"].as_i64().unwrap();
    let invite = class["invite_code"].as_str().unwrap().to_string();
    assert_eq!(class["my_role"], "owner");

    // Co-teacher has equivalent management rights.
    let co_id = sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE username = $1")
        .bind(&co_u)
        .fetch_one(&server.state.pool)
        .await
        .unwrap();
    let add_co = teacher
        .post(
            &format!("/api/v1/classes/{cid}/co-teachers"),
            json!({ "user_id": co_id }),
        )
        .await;
    assert_eq!(add_co.status(), StatusCode::CREATED);
    let members_as_co = co.get(&format!("/api/v1/classes/{cid}/members")).await;
    assert_eq!(members_as_co.status(), StatusCode::OK);

    // Student joins with the fixed invite code.
    let joined = s2
        .post(
            "/api/v1/classes/join",
            json!({ "code": invite, "student_no": "2026002", "real_name": "Bob" }),
        )
        .await;
    assert_eq!(joined.status(), StatusCode::OK);
    assert_eq!(joined.json::<Value>().await.unwrap()["my_role"], "member");

    // Hidden homework problem created by the class teacher: member can read, non-member gets 404 everywhere.
    let hidden_title = uniq("HiddenHomework");
    let problem: Value = teacher
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": hidden_title.clone(),
                "statement_md": "sum",
                "sample_input": "1 2",
                "sample_output": "3",
                "difficulty": 100,
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": false
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let pid = problem["id"].as_i64().unwrap();
    let now = Utc::now();
    let homework: Value = teacher
        .post(
            &format!("/api/v1/classes/{cid}/homeworks"),
            json!({
                "title": "Sum practice",
                "description_md": "Do it",
                "start_at": (now - Duration::hours(1)).to_rfc3339(),
                "due_at": (now + Duration::hours(1)).to_rfc3339(),
                "allow_late": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let hid = homework["id"].as_i64().unwrap();
    let set = teacher
        .put(
            &format!("/api/v1/classes/{cid}/homeworks/{hid}/problems"),
            json!({ "problems": [{ "problem_id": pid, "ordinal": 0, "points": 100 }] }),
        )
        .await;
    assert_eq!(set.status(), StatusCode::OK);

    assert_eq!(
        s1.get(&format!("/api/v1/problems/{pid}")).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        s2.get(&format!("/api/v1/problems/{pid}")).await.status(),
        StatusCode::OK
    );
    let member_list: Value = s2
        .get(&format!("/api/v1/problems?q={hidden_title}"))
        .await
        .json()
        .await
        .unwrap();
    assert!(member_list["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == pid));
    let outsider_list: Value = s1
        .get(&format!("/api/v1/problems?q={hidden_title}"))
        .await
        .json()
        .await
        .unwrap();
    assert!(!outsider_list["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == pid));

    // Non-member cannot submit for homework; member can.
    let denied = s1
        .post(
            "/api/v1/submissions",
            json!({ "problem_id": pid, "homework_id": hid, "language_id": 1, "source": "int main(){}" }),
        )
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    sqlx::query("UPDATE submissions SET status = 'failed' WHERE status = 'queued'")
        .execute(&server.state.pool)
        .await
        .unwrap();
    let sub = s2
        .post(
            "/api/v1/submissions",
            json!({ "problem_id": pid, "homework_id": hid, "language_id": 1, "source": "int main(){}" }),
        )
        .await;
    assert_eq!(sub.status(), StatusCode::CREATED);
    let sid = sub.json::<Value>().await.unwrap()["id"].as_i64().unwrap();
    let tok = uniq("hw_tok");
    claim_next_submission(&server.state.pool, "hw-node", "hw-api", &tok, &[1], &[pid])
        .await
        .unwrap()
        .expect("claim homework submission");
    finish_submission(
        &server.state.pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: pid,
            result: JudgeResult::Accepted,
            time_ms: 5,
            memory_kb: 1024,
            pass_rate: Some(1.0),
            judge_detail: vec![],
            score: 100.0,
            score_max: 100,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &tok,
    )
    .await
    .unwrap()
    .unwrap();

    let matrix: Value = teacher
        .get(&format!("/api/v1/classes/{cid}/homeworks/{hid}/matrix"))
        .await
        .json()
        .await
        .unwrap();
    let s2id = sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE username = $1")
        .bind(&s2_u)
        .fetch_one(&server.state.pool)
        .await
        .unwrap();
    let row = matrix["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["user_id"] == s2id)
        .unwrap();
    assert_eq!(row["on_time_score"], 100.0);
    assert_eq!(row["cells"][0]["solved"], true);

    // CSV export is BOM-prefixed and includes the student.
    let csv = teacher
        .get(&format!("/api/v1/classes/{cid}/export.csv"))
        .await;
    assert_eq!(csv.status(), StatusCode::OK);
    let bytes = csv.bytes().await.unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    assert!(std::str::from_utf8(&bytes[3..])
        .unwrap()
        .contains("2026002"));

    // CSV roster import creates namespaced accounts with one-time credentials.
    let preview: Value = teacher
        .post(
            &format!("/api/v1/classes/{cid}/members/import/preview"),
            json!({ "csv": "student_no,real_name\n2026003,Carol\n" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(preview["rows"][0]["status"], "ready");
    assert_eq!(preview["rows"][0]["username"], format!("{slug}_2026003"));
    let imported: Value = teacher
        .post(
            &format!("/api/v1/classes/{cid}/members/import"),
            json!({ "csv": "student_no,real_name\n2026003,Carol\n" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(imported["created_count"], 1);
    assert!(imported["rows"][0]["password"].as_str().unwrap().len() >= 8);
    let must_change: (bool, Option<i64>) = sqlx::query_as(
        "SELECT must_change_password, owning_class_id FROM users WHERE username = $1",
    )
    .bind(format!("{slug}_2026003"))
    .fetch_one(&server.state.pool)
    .await
    .unwrap();
    assert!(must_change.0);
    assert_eq!(must_change.1, Some(cid));

    // Teacher-only matrix: ordinary member is rejected.
    assert_eq!(
        s2.get(&format!("/api/v1/classes/{cid}/homeworks/{hid}/matrix"))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn teacher_problem_ownership_testdata_files_model_solutions_and_regen_apply() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "td_admin", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "td_teacher", UserRole::Teacher).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;

    let admin_problem: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({ "title": uniq("AdminOwned"), "statement_md": "x", "difficulty": 100, "time_limit_ms": 1000, "memory_limit_kb": 65536, "is_visible": true }),
        )
        .await
        .json()
        .await
        .unwrap();
    let admin_pid = admin_problem["id"].as_i64().unwrap();

    let teacher_problem = teacher
        .post(
            "/api/v1/admin/problems",
            json!({ "title": uniq("TeacherOwned"), "statement_md": "x", "difficulty": 100, "time_limit_ms": 1000, "memory_limit_kb": 65536, "is_visible": true }),
        )
        .await;
    assert_eq!(teacher_problem.status(), StatusCode::CREATED);
    let pid = teacher_problem.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    // Teacher can only operate own problems.
    assert_eq!(
        teacher
            .patch(
                &format!("/api/v1/admin/problems/{admin_pid}"),
                json!({ "title": "hijack" })
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        teacher
            .get(&format!("/api/v1/admin/problems/{admin_pid}/testdata"))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    let zip_bytes = make_testdata_zip(&[
        ("01.in", b"1 2\n"),
        ("01.out", b"3\n"),
        ("02.in", b"2 3\n"),
        ("02.out", b"5\n"),
    ]);
    let upload = teacher
        .post_multipart_file(
            &format!("/api/v1/admin/problems/{pid}/testdata"),
            "file",
            "testdata.zip",
            "application/zip",
            &zip_bytes,
        )
        .await;
    assert_eq!(upload.status(), StatusCode::OK);
    let info: Value = upload.json().await.unwrap();
    let sha = info["testdata_sha256"].as_str().unwrap().to_string();

    let file: Value = teacher
        .get(&format!(
            "/api/v1/admin/problems/{pid}/testdata/files/01.in"
        ))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(file["content"], "1 2\n");
    assert_eq!(file["testdata_sha256"], sha);

    let bad_name = teacher
        .get(&format!(
            "/api/v1/admin/problems/{pid}/testdata/files/spj.c"
        ))
        .await;
    assert_eq!(bad_name.status(), StatusCode::BAD_REQUEST);

    let conflict = teacher
        .put_with_headers(
            &format!("/api/v1/admin/problems/{pid}/testdata/files/01.in"),
            "stale",
            &[("If-Match", "\"deadbeef\"")],
        )
        .await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);

    let saved = teacher
        .put_with_headers(
            &format!("/api/v1/admin/problems/{pid}/testdata/files/01.in"),
            "1 5\n",
            &[("If-Match", &format!("\"{sha}\""))],
        )
        .await;
    assert_eq!(saved.status(), StatusCode::OK);
    let after: Value = saved.json().await.unwrap();
    assert_ne!(after["testdata_sha256"], Value::String(sha));
    let disk = tokio::fs::read_to_string(
        server
            .state
            .problems_data_dir
            .join(pid.to_string())
            .join("01.in"),
    )
    .await
    .unwrap();
    assert_eq!(disk, "1 5\n");

    // Model solutions: multiple tags, one primary.
    let put_solution = teacher
        .put(
            &format!("/api/v1/admin/problems/{pid}/model-solutions/main"),
            json!({ "language_id": 1, "source": "#include <cstdio>\nint main(){puts(\"0\");}", "is_primary": true }),
        )
        .await;
    assert_eq!(put_solution.status(), StatusCode::OK);
    let list: Value = teacher
        .get(&format!("/api/v1/admin/problems/{pid}/model-solutions"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(list[0]["tag"], "main");
    assert_eq!(list[0]["is_primary"], true);

    // Queue a regen job, simulate judge success, then apply the output.
    let regen = teacher
        .post(
            &format!("/api/v1/admin/problems/{pid}/testdata/files/02.in/regenerate"),
            json!({}),
        )
        .await;
    assert_eq!(regen.status(), StatusCode::CREATED);
    let job: Value = regen.json().await.unwrap();
    let job_id = job["id"].as_i64().unwrap();
    assert_eq!(job["status"], "queued");
    let current_sha = after["testdata_sha256"].as_str().unwrap().to_string();
    sqlx::query("UPDATE testdata_regen_jobs SET status = 'finished', result = 'accepted', output = '5\n', testdata_sha256 = $2 WHERE id = $1")
        .bind(job_id)
        .bind(&current_sha)
        .execute(&server.state.pool)
        .await
        .unwrap();
    let applied = teacher
        .post(
            &format!("/api/v1/admin/problems/{pid}/regen-jobs/{job_id}/apply"),
            json!({}),
        )
        .await;
    assert_eq!(applied.status(), StatusCode::OK);
    let out = tokio::fs::read_to_string(
        server
            .state
            .problems_data_dir
            .join(pid.to_string())
            .join("02.out"),
    )
    .await
    .unwrap();
    assert_eq!(out, "5\n");

    // Delete with a stale hash is rejected; with the current hash it succeeds.
    let current = applied.json::<Value>().await.unwrap()["testdata_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    let stale_delete = teacher
        .delete_with_headers(
            &format!("/api/v1/admin/problems/{pid}/testdata/files/02.in"),
            &[("If-Match", "\"deadbeef\"")],
        )
        .await;
    assert_eq!(stale_delete.status(), StatusCode::CONFLICT);
    let deleted = teacher
        .delete_with_headers(
            &format!("/api/v1/admin/problems/{pid}/testdata/files/02.in"),
            &[("If-Match", &format!("\"{current}\""))],
        )
        .await;
    assert_eq!(deleted.status(), StatusCode::OK);
}

#[tokio::test]
async fn problem_bundle_preview_and_apply_polygon_hydro_and_zip_slip() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "imp_admin", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "imp_teacher", UserRole::Teacher).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;

    let polygon_xml = br#"<problem>
      <names><name language="english" value="Polygon Sum"/></names>
      <statements><statement language="english">
        <description><p>Hello from Polygon</p></description>
        <input>Two integers</input><output>The sum</output>
      </statement></statements>
      <timeLimit>1500</timeLimit><memoryLimit>256</memoryLimit>
      <testset><tests><test method="standard">
        <input-path>tests/01</input-path><output-path>tests/01.a</output-path>
      </test></tests></testset>
      <checker><source path="checkers/chk.cpp"/></checker>
    </problem>"#;
    let polygon_zip = make_testdata_zip(&[
        ("problem.xml", polygon_xml),
        ("tests/01", b"1 2\n"),
        ("tests/01.a", b"3\n"),
        ("checkers/chk.cpp", b"this is not c++"),
    ]);
    let preview = teacher
        .post_multipart_file(
            "/api/v1/admin/problems/import/preview",
            "file",
            "polygon.zip",
            "application/zip",
            &polygon_zip,
        )
        .await;
    let preview_status = preview.status();
    let preview_text = preview.text().await.unwrap();
    assert_eq!(preview_status, StatusCode::OK, "body={preview_text}");
    let preview: Value = serde_json::from_str(&preview_text).unwrap();
    assert_eq!(preview["problems"][0]["format"], "polygon");
    assert_eq!(preview["problems"][0]["test_case_count"], 1);
    assert_eq!(preview["problems"][0]["has_checker"], true);
    let token = preview["token"].as_str().unwrap().to_string();
    let applied: Value = teacher
        .post(
            "/api/v1/admin/problems/import/apply",
            json!({ "token": token }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(applied["imported"].as_array().unwrap().len(), 1);
    let pid = applied["imported"][0]["id"].as_i64().unwrap();
    let row = hgoj_db::problems::get_problem_by_id(&server.state.pool, pid, true)
        .await
        .unwrap()
        .unwrap();
    assert!(row.title.contains("Polygon Sum"));
    assert!(row.statement_md.contains("Hello from Polygon"));
    assert!(!row.statement_md.contains("<p>"));
    assert_eq!(row.time_limit_ms, 1500);
    // Checker failed to compile, so SPJ must stay disabled.
    assert!(!row.is_special_judge);
    let out = tokio::fs::read_to_string(
        server
            .state
            .problems_data_dir
            .join(pid.to_string())
            .join("01.out"),
    )
    .await
    .unwrap();
    assert_eq!(out, "3\n");

    let hydro_yaml = b"title: Hydro Sum\ntime: 1s\nmemory: 256m\n";
    let hydro_config = b"subtasks:\n  s1:\n    score: 30\n    cases: [\"01\"]\n";
    let hydro_zip = make_testdata_zip(&[
        ("problem.yaml", hydro_yaml),
        (
            "problem_zh.md",
            "# 求和\n\n读入两个整数并输出和。".as_bytes(),
        ),
        ("testdata/config.yaml", hydro_config),
        ("testdata/01.in", b"4 5\n"),
        ("testdata/01.ans", b"9\n"),
        (
            "std.cpp",
            b"#include <iostream>\nint main(){int a,b;std::cin>>a>>b;std::cout<<a+b;}\n",
        ),
    ]);
    let preview = teacher
        .post_multipart_file(
            "/api/v1/admin/problems/import/preview",
            "file",
            "hydro.zip",
            "application/zip",
            &hydro_zip,
        )
        .await
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(preview["problems"][0]["format"], "hydro");
    assert_eq!(preview["problems"][0]["subtask_count"], 1);
    let applied: Value = teacher
        .post(
            "/api/v1/admin/problems/import/apply",
            json!({ "token": preview["token"] }),
        )
        .await
        .json()
        .await
        .unwrap();
    let hid = applied["imported"][0]["id"].as_i64().unwrap();
    let subtasks: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM problem_subtasks WHERE problem_id = $1")
            .bind(hid)
            .fetch_one(&server.state.pool)
            .await
            .unwrap();
    assert_eq!(subtasks, 1);
    assert!(tokio::fs::metadata(
        server
            .state
            .problems_data_dir
            .join(hid.to_string())
            .join("01.out")
    )
    .await
    .is_ok());
    let solutions: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM problem_model_solutions WHERE problem_id = $1")
            .bind(hid)
            .fetch_one(&server.state.pool)
            .await
            .unwrap();
    assert_eq!(solutions, 1);

    // zip-slip must be rejected before writing anything.
    let slip = make_testdata_zip(&[("../evil.txt", b"x")]);
    let rejected = admin
        .post_multipart_file(
            "/api/v1/admin/problems/import/preview",
            "file",
            "slip.zip",
            "application/zip",
            &slip,
        )
        .await;
    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);

    // Checker compile failure warning must be surfaced in apply response.
    assert!(
        applied["warnings"].is_array(),
        "apply response must include warnings array"
    );
}

#[tokio::test]
async fn v323_security_guardrails_hidden_homework_testdata_download_and_virtual_solutions() {
    let Some(server) = start_server().await else {
        return;
    };
    let (_aid, admin_u, admin_p) = seed_user(&server, "sec23_admin", UserRole::Admin).await;
    let (_tid, teacher_u, teacher_p) = seed_user(&server, "sec23_teacher", UserRole::Teacher).await;
    let mut admin = TestClient::new(&server);
    admin.login(&admin_u, &admin_p).await;
    let mut teacher = TestClient::new(&server);
    teacher.login(&teacher_u, &teacher_p).await;

    // Admin creates a hidden problem with testdata.
    let hidden_prob: Value = admin
        .post(
            "/api/v1/admin/problems",
            json!({
                "title": "Secret Contest Problem",
                "statement_md": "secret",
                "input_md": "",
                "output_md": "",
                "sample_input": "1",
                "sample_output": "1",
                "time_limit_ms": 1000,
                "memory_limit_kb": 65536,
                "is_visible": false
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let hidden_pid = hidden_prob["id"].as_i64().unwrap();
    let td_zip = make_testdata_zip(&[("01.in", b"1\n"), ("01.out", b"1\n")]);
    let up = admin
        .post_multipart_file(
            &format!("/api/v1/admin/problems/{hidden_pid}/testdata"),
            "file",
            "td.zip",
            "application/zip",
            &td_zip,
        )
        .await;
    assert_eq!(up.status(), StatusCode::OK);

    // P0-2: Teacher cannot download another owner's testdata.
    let dl = teacher
        .get(&format!(
            "/api/v1/admin/problems/{hidden_pid}/testdata/download"
        ))
        .await;
    assert_eq!(dl.status(), StatusCode::FORBIDDEN);

    // P0-1: Teacher cannot attach admin's hidden problem to their own class homework.
    let cls_slug = uniq("sec23").replace('_', "-");
    let cls: Value = teacher
        .post(
            "/api/v1/classes",
            json!({ "slug": cls_slug, "name": "Sec23 Class" }),
        )
        .await
        .json()
        .await
        .unwrap();
    let cid = cls["id"].as_i64().unwrap();
    let now = chrono::Utc::now();
    let hw: Value = teacher
        .post(
            &format!("/api/v1/classes/{cid}/homeworks"),
            json!({
                "title": "HW1",
                "start_at": now.to_rfc3339(),
                "due_at": (now + chrono::Duration::days(1)).to_rfc3339(),
                "allow_late": true
            }),
        )
        .await
        .json()
        .await
        .unwrap();
    let hid = hw["id"].as_i64().unwrap();
    let attach = teacher
        .put(
            &format!("/api/v1/classes/{cid}/homeworks/{hid}/problems"),
            json!({ "problems": [{ "problem_id": hidden_pid, "ordinal": 0, "points": 100 }] }),
        )
        .await;
    assert_eq!(attach.status(), StatusCode::FORBIDDEN);

    // Verify class management mutation was recorded in audit_logs.
    let audit_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE action = 'class_create' AND target_type = 'class'",
    )
    .fetch_one(&server.state.pool)
    .await
    .unwrap();
    assert!(audit_cnt >= 1, "class_create should be audited");

    // Subtask validation rejects cyclic dependencies and uncovered cases.
    let cyclic = admin
        .put(
            &format!("/api/v1/admin/problems/{hidden_pid}/subtasks"),
            json!({
                "subtasks": [
                    { "key": "s1", "points": 50, "depends_on": ["s2"], "cases": ["01"] },
                    { "key": "s2", "points": 50, "depends_on": ["s1"], "cases": [] }
                ]
            }),
        )
        .await;
    assert_eq!(cyclic.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
