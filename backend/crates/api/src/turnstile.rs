use hgoj_domain::AppError;
use serde::Deserialize;
use std::fmt;
use std::time::Duration;
use tracing::{info, warn};

pub const DEFAULT_TURNSTILE_VERIFY_URL: &str =
    "https://challenges.cloudflare.com/turnstile/v0/siteverify";
pub const MAX_TURNSTILE_TOKEN_LEN: usize = 2048;
const SITEVERIFY_TIMEOUT_SECS: u64 = 10;

/// Cloudflare Turnstile runtime configuration loaded from environment variables.
#[derive(Clone)]
pub struct TurnstileConfig {
    pub site_key: Option<String>,
    pub secret_key: Option<String>,
    pub allowed_hostnames: Vec<String>,
    pub verify_url: String,
}

impl fmt::Debug for TurnstileConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TurnstileConfig")
            .field("site_key", &self.site_key)
            .field(
                "secret_key",
                &self.secret_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("allowed_hostnames", &self.allowed_hostnames)
            .field("verify_url", &self.verify_url)
            .finish()
    }
}

impl Default for TurnstileConfig {
    fn default() -> Self {
        Self {
            site_key: None,
            secret_key: None,
            allowed_hostnames: Vec::new(),
            verify_url: DEFAULT_TURNSTILE_VERIFY_URL.to_string(),
        }
    }
}

impl TurnstileConfig {
    pub fn from_env() -> Self {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let get = |k: &str| {
            lookup(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let site_key = get("TURNSTILE_SITE_KEY");
        let secret_key = get("TURNSTILE_SECRET_KEY").or_else(|| get("TURNSTILE_SECRET"));
        let allowed_hostnames = get("TURNSTILE_ALLOWED_HOSTNAMES")
            .or_else(|| get("TURNSTILE_HOSTNAMES"))
            .map(|raw| {
                raw.split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let verify_url =
            get("TURNSTILE_VERIFY_URL").unwrap_or_else(|| DEFAULT_TURNSTILE_VERIFY_URL.to_string());

        Self {
            site_key,
            secret_key,
            allowed_hostnames,
            verify_url,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.site_key.is_some() && self.secret_key.is_some()
    }
}

#[derive(Debug, Deserialize)]
struct SiteverifyResponse {
    success: bool,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

/// Server-side Cloudflare Turnstile Siteverify client.
#[derive(Clone)]
pub struct TurnstileVerifier {
    config: TurnstileConfig,
    http: reqwest::Client,
}

impl fmt::Debug for TurnstileVerifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TurnstileVerifier")
            .field("config", &self.config)
            .finish()
    }
}

impl TurnstileVerifier {
    pub fn from_config(config: TurnstileConfig) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(SITEVERIFY_TIMEOUT_SECS))
            .build()?;

        match (&config.site_key, &config.secret_key) {
            (Some(_), Some(_)) => {
                if config.allowed_hostnames.is_empty() {
                    warn!(
                        "Cloudflare Turnstile configured without TURNSTILE_ALLOWED_HOSTNAMES; \
                         set TURNSTILE_ALLOWED_HOSTNAMES in production for strict hostname binding"
                    );
                } else {
                    info!(
                        allowed_hostnames = ?config.allowed_hostnames,
                        "Cloudflare Turnstile verifier configured"
                    );
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                warn!(
                    "Partial Cloudflare Turnstile configuration detected (need both TURNSTILE_SITE_KEY \
                     and TURNSTILE_SECRET_KEY); Turnstile will be treated as unconfigured"
                );
            }
            (None, None) => {}
        }

        Ok(Self { config, http })
    }

    pub fn is_configured(&self) -> bool {
        self.config.is_configured()
    }

    /// Public site key exposed to the frontend only when both site key and secret key are configured.
    pub fn site_key(&self) -> Option<&str> {
        if self.is_configured() {
            self.config.site_key.as_deref()
        } else {
            None
        }
    }

    /// Verify a single-use Turnstile token against Cloudflare Siteverify.
    ///
    /// Enforces fail-closed semantics, `success == true`, exact `action == expected_action`,
    /// and (when configured) case-insensitive membership in `TURNSTILE_ALLOWED_HOSTNAMES`.
    pub async fn verify(
        &self,
        token: Option<&str>,
        remote_ip: Option<&str>,
        expected_action: &str,
    ) -> Result<(), AppError> {
        let Some(secret_key) = self
            .is_configured()
            .then_some(self.config.secret_key.as_deref())
            .flatten()
        else {
            return Err(AppError::BadGateway {
                code: "turnstile_not_configured",
                message: "后端尚未配置 Cloudflare Turnstile 凭证".into(),
            });
        };

        let token = token.map(str::trim).unwrap_or("");
        if token.is_empty() || token.len() > MAX_TURNSTILE_TOKEN_LEN {
            return Err(AppError::bad_request(
                "turnstile_invalid",
                "请先完成人机验证",
            ));
        }

        let mut form_fields: Vec<(&str, &str)> = vec![("secret", secret_key), ("response", token)];
        if let Some(ip) = remote_ip.map(str::trim).filter(|s| !s.is_empty()) {
            form_fields.push(("remoteip", ip));
        }

        let resp = self
            .http
            .post(&self.config.verify_url)
            .form(&form_fields)
            .send()
            .await
            .map_err(|e| {
                warn!(error = %e, action = expected_action, "Turnstile siteverify network error");
                AppError::BadGateway {
                    code: "turnstile_unavailable",
                    message: "人机验证服务暂时不可用，请稍后重试".into(),
                }
            })?;

        if !resp.status().is_success() {
            warn!(
                status = %resp.status(),
                action = expected_action,
                "Turnstile siteverify returned non-2xx status"
            );
            return Err(AppError::BadGateway {
                code: "turnstile_unavailable",
                message: "人机验证服务暂时不可用，请稍后重试".into(),
            });
        }

        let body: SiteverifyResponse = resp.json().await.map_err(|e| {
            warn!(error = %e, action = expected_action, "Turnstile siteverify JSON decode error");
            AppError::BadGateway {
                code: "turnstile_unavailable",
                message: "人机验证服务暂时不可用，请稍后重试".into(),
            }
        })?;

        if !body.success {
            warn!(
                action = expected_action,
                error_codes = ?body.error_codes,
                "Turnstile verification rejected"
            );
            return Err(AppError::bad_request(
                "turnstile_invalid",
                "人机验证失败或已过期，请重试",
            ));
        }

        if body.action.as_deref() != Some(expected_action) {
            warn!(
                expected_action = expected_action,
                actual_action = ?body.action,
                "Turnstile action mismatch"
            );
            return Err(AppError::bad_request(
                "turnstile_invalid",
                "人机验证失败或已过期，请重试",
            ));
        }

        if !self.config.allowed_hostnames.is_empty() {
            let hostname_ok = body
                .hostname
                .as_deref()
                .map(|h| {
                    self.config
                        .allowed_hostnames
                        .iter()
                        .any(|allowed| allowed.eq_ignore_ascii_case(h))
                })
                .unwrap_or(false);
            if !hostname_ok {
                warn!(
                    action = expected_action,
                    actual_hostname = ?body.hostname,
                    allowed_hostnames = ?self.config.allowed_hostnames,
                    "Turnstile hostname mismatch"
                );
                return Err(AppError::bad_request(
                    "turnstile_invalid",
                    "人机验证失败或已过期，请重试",
                ));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::routing::post;
    use axum::{Form, Json, Router};
    use std::collections::HashMap;
    use tokio::net::TcpListener;

    async fn spawn_mock_siteverify<F, Fut>(handler: F) -> String
    where
        F: Fn(HashMap<String, String>) -> Fut + Clone + Send + Sync + 'static,
        Fut: std::future::Future<Output = (StatusCode, serde_json::Value)> + Send + 'static,
    {
        let app = Router::new().route(
            "/siteverify",
            post(move |Form(params): Form<HashMap<String, String>>| {
                let handler = handler.clone();
                async move {
                    let (status, body) = handler(params).await;
                    (status, Json(body))
                }
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        format!("http://{}/siteverify", addr)
    }

    #[test]
    fn test_config_lookup_and_redaction() {
        let cfg = TurnstileConfig::from_lookup(|k| match k {
            "TURNSTILE_SITE_KEY" => Some(" 0x4AAA_site ".into()),
            "TURNSTILE_SECRET" => Some(" 0x4AAA_secret ".into()),
            "TURNSTILE_HOSTNAMES" => Some("HGOJ.AC, www.hgoj.ac , ".into()),
            _ => None,
        });
        assert!(cfg.is_configured());
        assert_eq!(cfg.site_key.as_deref(), Some("0x4AAA_site"));
        assert_eq!(cfg.allowed_hostnames, vec!["hgoj.ac", "www.hgoj.ac"]);
        let dbg = format!("{:?}", cfg);
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("0x4AAA_secret"));

        let partial = TurnstileConfig::from_lookup(|k| match k {
            "TURNSTILE_SITE_KEY" => Some("0x4AAA_only_site".into()),
            _ => None,
        });
        assert!(!partial.is_configured());
        let verifier = TurnstileVerifier::from_config(partial).unwrap();
        assert_eq!(verifier.site_key(), None);
    }

    #[tokio::test]
    async fn test_verify_success_and_rejections() {
        let verify_url = spawn_mock_siteverify(|params| async move {
            assert_eq!(
                params.get("secret").map(String::as_str),
                Some("test-secret")
            );
            match params.get("response").map(String::as_str) {
                Some("ok-login") => (
                    StatusCode::OK,
                    serde_json::json!({
                        "success": true,
                        "action": "login",
                        "hostname": "HGOJ.AC"
                    }),
                ),
                Some("wrong-action") => (
                    StatusCode::OK,
                    serde_json::json!({
                        "success": true,
                        "action": "register",
                        "hostname": "hgoj.ac"
                    }),
                ),
                Some("wrong-host") => (
                    StatusCode::OK,
                    serde_json::json!({
                        "success": true,
                        "action": "login",
                        "hostname": "evil.example.com"
                    }),
                ),
                Some("upstream-500") => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    serde_json::json!({ "error": "boom" }),
                ),
                _ => (
                    StatusCode::OK,
                    serde_json::json!({
                        "success": false,
                        "error-codes": ["invalid-input-response"]
                    }),
                ),
            }
        })
        .await;

        let verifier = TurnstileVerifier::from_config(TurnstileConfig {
            site_key: Some("test-site".into()),
            secret_key: Some("test-secret".into()),
            allowed_hostnames: vec!["hgoj.ac".into(), "www.hgoj.ac".into()],
            verify_url,
        })
        .unwrap();

        // Happy path (case-insensitive hostname)
        verifier
            .verify(Some("ok-login"), Some("1.2.3.4"), "login")
            .await
            .expect("valid token should pass");

        // Missing or oversized token
        let err = verifier
            .verify(None, Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        assert_eq!(err.status_and_envelope().1.error.code, "turnstile_invalid");

        let huge = "a".repeat(MAX_TURNSTILE_TOKEN_LEN + 1);
        let err = verifier
            .verify(Some(&huge), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        assert_eq!(err.status_and_envelope().1.error.code, "turnstile_invalid");

        // Wrong action (cross-surface replay)
        let err = verifier
            .verify(Some("wrong-action"), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        assert_eq!(err.status_and_envelope().1.error.code, "turnstile_invalid");

        // Wrong hostname
        let err = verifier
            .verify(Some("wrong-host"), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        assert_eq!(err.status_and_envelope().1.error.code, "turnstile_invalid");

        // Cloudflare returned success=false
        let err = verifier
            .verify(Some("bad-token"), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        assert_eq!(err.status_and_envelope().1.error.code, "turnstile_invalid");

        // Upstream 500 -> fail-closed 502
        let err = verifier
            .verify(Some("upstream-500"), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        let (status, env) = err.status_and_envelope();
        assert_eq!(status, 502);
        assert_eq!(env.error.code, "turnstile_unavailable");

        // Unconfigured verifier -> fail-closed 502
        let unconfigured = TurnstileVerifier::from_config(TurnstileConfig::default()).unwrap();
        let err = unconfigured
            .verify(Some("ok-login"), Some("1.2.3.4"), "login")
            .await
            .unwrap_err();
        let (status, env) = err.status_and_envelope();
        assert_eq!(status, 502);
        assert_eq!(env.error.code, "turnstile_not_configured");
    }
}
