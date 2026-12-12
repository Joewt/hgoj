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
        "/api/v1/admin/problems",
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
        "/api/v1/admin/problems",
        "/api/v1/admin/settings",
    ] {
        let r = teacher.get(path).await;
        assert_eq!(
            r.status(),
            StatusCode::FORBIDDEN,
            "teacher should get 403 on {path}"
        );
    }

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
            }],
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
