//! HGOJ 桌面端共享 API 客户端。
//!
//! 设计要点（与 Web 端浏览器实现的差异）：
//! 1. 浏览器靠 HttpOnly Cookie + SameSite=Lax 携带会话，原生客户端自己维护
//!    Cookie 头（服务端下发的 hgoj_sid），因此不存在同源限制；
//! 2. 写操作仍必须携带 X-CSRF-Token（取自 /api/v1/auth/me 的 csrf_token）；
//! 3. 原生请求不带 Origin 头，服务端 verify_csrf 只在 Origin 存在时才比对，
//!    所以不需要为桌面端放开 CORS。

use std::sync::Arc;

use futures_util::StreamExt;
use reqwest::header::{COOKIE, HeaderMap, SET_COOKIE};
use reqwest::{Method, Response};
use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, mpsc};

pub mod models;
pub use models::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("网络错误: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{message}（{code}）")]
    Api { code: String, message: String },
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, serde::Deserialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Debug, serde::Deserialize)]
struct ErrorDetail {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Debug)]
struct State {
    cookie: Option<String>,
    csrf: String,
    user: Option<UserInfo>,
    site: Option<SiteSettings>,
}

pub struct HgojClient {
    base: String,
    http: reqwest::Client,
    state: Mutex<State>,
}

impl HgojClient {
    pub fn new(base: impl Into<String>) -> Arc<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("HGOJ-Desktop/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .expect("build reqwest client");
        Arc::new(Self {
            base: base.into().trim_end_matches('/').to_string(),
            http,
            state: Mutex::new(State {
                cookie: None,
                csrf: String::new(),
                user: None,
                site: None,
            }),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base
    }

    pub async fn user(&self) -> Option<UserInfo> {
        self.state.lock().await.user.clone()
    }

    pub async fn site(&self) -> Option<SiteSettings> {
        self.state.lock().await.site.clone()
    }

    pub async fn csrf_token(&self) -> String {
        self.state.lock().await.csrf.clone()
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    /// 通用请求：注入 Cookie / CSRF，捕获 Set-Cookie 与响应里的 csrf_token。
    async fn exec<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<T> {
        let response = self.exec_raw(method, path, body).await?;
        let text = response.text().await?;
        let mut value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| Error::Other(format!("响应不是合法 JSON: {e}")))?;
        if let Some(token) = value.get("csrf_token").and_then(|v| v.as_str())
            && !token.is_empty()
        {
            self.state.lock().await.csrf = token.to_string();
        }
        if let Some(user) = value.get_mut("user")
            && user.is_null()
        {
            self.state.lock().await.user = None;
        }
        serde_json::from_value(value).map_err(|e| Error::Other(format!("解析响应失败: {e}")))
    }

    async fn exec_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<Response> {
        let (cookie, csrf) = {
            let st = self.state.lock().await;
            (st.cookie.clone(), st.csrf.clone())
        };

        let mut req = self.http.request(method.clone(), self.url(path));
        if let Some(c) = cookie {
            req = req.header(COOKIE, c);
        }
        if method != Method::GET && !csrf.is_empty() {
            req = req.header("X-CSRF-Token", csrf);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }

        let response = req.send().await?;
        self.absorb_cookies(response.headers());

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let (code, message) = serde_json::from_str::<ErrorBody>(&text)
                .map(|b| (b.error.code, b.error.message))
                .unwrap_or_else(|_| {
                    (
                        format!("http_{}", status.as_u16()),
                        if text.is_empty() {
                            format!("请求失败（HTTP {status}）")
                        } else {
                            text
                        },
                    )
                });
            return Err(Error::Api { code, message });
        }
        Ok(response)
    }

    fn absorb_cookies(&self, headers: &HeaderMap) {
        let values: Vec<String> = headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
            .collect();
        if values.is_empty() {
            return;
        }
        // 原型只需要 hgoj_sid，且服务端会在登出时下发 Max-Age=0。
        let mut st = self.state.try_lock().ok();
        if st.is_none() {
            return;
        }
        let state = st.as_mut().unwrap();
        for raw in values {
            let pair = raw.split(';').next().unwrap_or("").trim().to_string();
            if pair.is_empty() {
                continue;
            }
            let expired = raw.to_ascii_lowercase().contains("max-age=0");
            if expired {
                state.cookie = None;
            } else if pair.starts_with("hgoj_sid=") || state.cookie.is_none() {
                state.cookie = Some(pair);
            }
        }
    }

    /// 拉取会话（浏览器端就是首屏那次 /auth/me）。同时刷新 csrf 与站点设置。
    pub async fn bootstrap(&self) -> Result<MeResponse> {
        let me: MeResponse = self.exec(Method::GET, "/api/v1/auth/me", None).await?;
        {
            let mut st = self.state.lock().await;
            st.user = me.user.clone();
            if let Some(site) = &me.site {
                st.site = Some(site.clone());
            }
        }
        Ok(me)
    }

    pub async fn login(&self, identifier: &str, password: &str) -> Result<MeResponse> {
        self.bootstrap().await?;
        let me: MeResponse = self
            .exec(
                Method::POST,
                "/api/v1/auth/login",
                Some(serde_json::json!({ "identifier": identifier, "password": password })),
            )
            .await?;
        self.state.lock().await.user = me.user.clone();
        Ok(me)
    }

    pub async fn logout(&self) -> Result<()> {
        let _: serde_json::Value = self.exec(Method::POST, "/api/v1/auth/logout", None).await?;
        let mut st = self.state.lock().await;
        st.user = None;
        st.cookie = None;
        st.csrf.clear();
        Ok(())
    }

    pub async fn languages(&self) -> Result<Vec<Language>> {
        self.exec(Method::GET, "/api/v1/languages", None).await
    }

    pub async fn problems(
        &self,
        page: i64,
        page_size: i64,
        query: Option<&str>,
    ) -> Result<Page<ProblemSummary>> {
        let mut path = format!("/api/v1/problems?page={page}&page_size={page_size}");
        if let Some(q) = query
            && !q.trim().is_empty()
        {
            path.push_str(&format!("&q={}", urlencode(q.trim())));
        }
        self.exec(Method::GET, &path, None).await
    }

    pub async fn problem(&self, id: i64) -> Result<ProblemDetail> {
        self.exec(Method::GET, &format!("/api/v1/problems/{id}"), None)
            .await
    }

    pub async fn submit(
        &self,
        problem_id: i64,
        language_id: i32,
        source: &str,
    ) -> Result<CreateSubmissionResponse> {
        self.exec(
            Method::POST,
            "/api/v1/submissions",
            Some(serde_json::json!({
                "problem_id": problem_id,
                "language_id": language_id,
                "source": source,
            })),
        )
        .await
    }

    pub async fn submission(&self, id: i64) -> Result<SubmissionDetail> {
        self.exec(Method::GET, &format!("/api/v1/submissions/{id}"), None)
            .await
    }

    pub async fn my_submissions(
        &self,
        page: i64,
        page_size: i64,
    ) -> Result<Page<SubmissionSummary>> {
        self.exec(
            Method::GET,
            &format!("/api/v1/submissions?page={page}&page_size={page_size}&mine=true"),
            None,
        )
        .await
    }

    /// 订阅 /api/v1/submissions/{id}/events（SSE），把判题进度推给调用方。
    pub async fn watch_submission(
        self: &Arc<Self>,
        id: i64,
        tx: mpsc::UnboundedSender<SubmissionEvent>,
    ) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(e) = this.pump_events(id, &tx).await {
                let _ = tx.send(SubmissionEvent {
                    id,
                    status: "failed".into(),
                    error_message: Some(format!("事件流中断: {e}")),
                    ..Default::default()
                });
            }
        });
    }

    async fn pump_events(
        self: &Arc<Self>,
        id: i64,
        tx: &mpsc::UnboundedSender<SubmissionEvent>,
    ) -> Result<()> {
        let response = self
            .exec_raw(
                Method::GET,
                &format!("/api/v1/submissions/{id}/events"),
                None,
            )
            .await?;
        let mut stream = response.bytes_stream();
        let mut buf = String::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buf.find("\n\n") {
                let block: String = buf.drain(..pos + 2).collect();
                for line in block.lines() {
                    let Some(data) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let Ok(event) = serde_json::from_str::<SubmissionEvent>(data.trim()) else {
                        continue;
                    };
                    let finished = event.finished();
                    if tx.send(event).is_err() || finished {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}

fn urlencode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 原型用的示例源码，按语言给一份能 AC 的 A+B 骨架，方便演示"点一下就能判"。
pub fn starter_code(language_code: &str) -> String {
    match language_code {
        "c" => "#include <stdio.h>\n\nint main(void) {\n    long long a, b;\n    if (scanf(\"%lld %lld\", &a, &b) != 2) return 0;\n    printf(\"%lld\\n\", a + b);\n    return 0;\n}\n".to_string(),
        "cpp" => "#include <iostream>\nusing namespace std;\n\nint main() {\n    long long a, b;\n    if (!(cin >> a >> b)) return 0;\n    cout << a + b << endl;\n    return 0;\n}\n".to_string(),
        "java" => "import java.util.*;\n\npublic class Main {\n    public static void main(String[] args) {\n        Scanner sc = new Scanner(System.in);\n        System.out.println(sc.nextLong() + sc.nextLong());\n    }\n}\n".to_string(),
        "python" => "a, b = map(int, input().split())\nprint(a + b)\n".to_string(),
        "go" => "package main\n\nimport \"fmt\"\n\nfunc main() {\n    var a, b int64\n    fmt.Scan(&a, &b)\n    fmt.Println(a + b)\n}\n".to_string(),
        "rust" => "use std::io::{self, Read};\n\nfn main() {\n    let mut s = String::new();\n    io::stdin().read_to_string(&mut s).ok();\n    let v: Vec<i64> = s.split_whitespace().filter_map(|t| t.parse().ok()).collect();\n    if v.len() >= 2 {\n        println!(\"{}\", v[0] + v[1]);\n    }\n}\n".to_string(),
        _ => String::new(),
    }
}
