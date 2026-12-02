use crate::mail::config::MailConfig;
use crate::mail::providers::build_provider;
use crate::mail::{extract_email_domain, EmailMessage, EmailProvider, MailError, SendReceipt};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

pub struct EmailRouter {
    providers: HashMap<String, Arc<dyn EmailProvider>>,
    exact_routes: HashMap<String, Vec<String>>,
    /// Wildcard suffix routes stored without leading `*` (e.g., `.qq.com`), sorted by length DESC.
    wildcard_routes: Vec<(String, Vec<String>)>,
    default_providers: Vec<String>,
}

impl EmailRouter {
    pub fn from_config(cfg: &MailConfig) -> Result<Self, MailError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| MailError::Config(format!("failed to build HTTP client: {}", e)))?;

        let mut providers: HashMap<String, Arc<dyn EmailProvider>> = HashMap::new();
        for p_cfg in &cfg.providers {
            let id = p_cfg.id().trim().to_string();
            if id.is_empty() {
                return Err(MailError::Config("provider id cannot be empty".to_string()));
            }
            if providers.contains_key(&id) {
                return Err(MailError::Config(format!(
                    "duplicate mail provider id '{}'",
                    id
                )));
            }
            let provider = build_provider(p_cfg, http.clone())?;
            providers.insert(id, provider);
        }

        Self::from_parts(providers, &cfg.default_providers, &cfg.routes)
    }

    pub fn from_parts(
        providers: HashMap<String, Arc<dyn EmailProvider>>,
        default_providers: &[String],
        routes: &[crate::mail::config::RouteRuleConfig],
    ) -> Result<Self, MailError> {
        if default_providers.is_empty() {
            return Err(MailError::Config(
                "default_providers cannot be empty".to_string(),
            ));
        }
        for id in default_providers {
            if !providers.contains_key(id) {
                return Err(MailError::Config(format!(
                    "default provider '{}' is not defined in providers",
                    id
                )));
            }
        }

        let mut exact_routes: HashMap<String, Vec<String>> = HashMap::new();
        let mut wildcard_routes: Vec<(String, Vec<String>)> = Vec::new();

        for rule in routes {
            if rule.providers.is_empty() {
                return Err(MailError::Config(
                    "route rule providers cannot be empty".to_string(),
                ));
            }
            for id in &rule.providers {
                if !providers.contains_key(id) {
                    return Err(MailError::Config(format!(
                        "route references undefined provider '{}'",
                        id
                    )));
                }
            }
            for raw_domain in &rule.domains {
                let d = raw_domain.trim().to_ascii_lowercase();
                if d.is_empty() {
                    continue;
                }
                if let Some(suffix) = d.strip_prefix('*') {
                    // e.g. "*.qq.com" -> ".qq.com"
                    if suffix.starts_with('.') && suffix.len() > 1 {
                        wildcard_routes.push((suffix.to_string(), rule.providers.clone()));
                    } else {
                        return Err(MailError::Config(format!(
                            "invalid wildcard domain rule '{}' (expected '*.example.com')",
                            raw_domain
                        )));
                    }
                } else {
                    exact_routes.insert(d, rule.providers.clone());
                }
            }
        }

        // Longest wildcard suffix wins first (e.g. *.mail.edu.cn before *.edu.cn)
        wildcard_routes.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        info!(
            providers = providers.len(),
            exact_routes = exact_routes.len(),
            wildcard_routes = wildcard_routes.len(),
            default = ?default_providers,
            "Initialized EmailRouter"
        );

        Ok(Self {
            providers,
            exact_routes,
            wildcard_routes,
            default_providers: default_providers.to_vec(),
        })
    }

    pub fn has_external_provider(&self) -> bool {
        self.providers.values().any(|p| p.kind() != "console")
    }

    pub fn resolve_provider_chain(&self, to_email: &str) -> &[String] {
        if let Some(domain) = extract_email_domain(to_email) {
            if let Some(chain) = self.exact_routes.get(&domain) {
                return chain.as_slice();
            }
            for (suffix, chain) in &self.wildcard_routes {
                if domain.ends_with(suffix.as_str()) {
                    return chain.as_slice();
                }
            }
        }
        self.default_providers.as_slice()
    }

    pub async fn send(&self, msg: &EmailMessage) -> Result<SendReceipt, MailError> {
        let chain = self.resolve_provider_chain(&msg.to);
        let mut last_err: Option<MailError> = None;

        for (idx, provider_id) in chain.iter().enumerate() {
            let Some(provider) = self.providers.get(provider_id) else {
                continue;
            };
            match provider.send(msg).await {
                Ok(receipt) => return Ok(receipt),
                Err(err @ MailError::Permanent { .. }) => {
                    warn!(
                        provider_id = %provider_id,
                        error = %err,
                        "Permanent mail delivery failure; aborting fallback chain"
                    );
                    return Err(err);
                }
                Err(err @ MailError::Transient { .. }) => {
                    let has_next = idx + 1 < chain.len();
                    warn!(
                        provider_id = %provider_id,
                        has_fallback = has_next,
                        error = %err,
                        "Transient mail delivery failure"
                    );
                    last_err = Some(err);
                }
                Err(err) => {
                    return Err(err);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| MailError::Config("no available mail provider".to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::config::RouteRuleConfig;
    use crate::mail::{BoxFuture, EmailPurpose};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockProvider {
        id: String,
        kind: &'static str,
        mode: MockMode,
        calls: Arc<AtomicUsize>,
    }

    #[derive(Clone, Copy)]
    enum MockMode {
        Ok,
        Transient,
        Permanent,
    }

    impl EmailProvider for MockProvider {
        fn id(&self) -> &str {
            &self.id
        }
        fn kind(&self) -> &'static str {
            self.kind
        }
        fn send<'a>(
            &'a self,
            _msg: &'a EmailMessage,
        ) -> BoxFuture<'a, Result<SendReceipt, MailError>> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                match self.mode {
                    MockMode::Ok => Ok(SendReceipt {
                        provider_id: self.id.clone(),
                        provider_kind: self.kind,
                        message_id: Some(format!("msg-{}", self.id)),
                    }),
                    MockMode::Transient => Err(MailError::Transient {
                        provider: self.id.clone(),
                        provider_kind: self.kind,
                        message: "timeout".to_string(),
                    }),
                    MockMode::Permanent => Err(MailError::Permanent {
                        provider: self.id.clone(),
                        provider_kind: self.kind,
                        message: "bad recipient".to_string(),
                    }),
                }
            })
        }
    }

    fn sample_msg(to: &str) -> EmailMessage {
        EmailMessage {
            to: to.to_string(),
            subject: "Verify".to_string(),
            html_body: "<p>123456</p>".to_string(),
            text_body: "123456".to_string(),
            purpose: EmailPurpose::VerifyEmail,
            tag: None,
        }
    }

    #[tokio::test]
    async fn test_domain_routing_priority_and_fallback() {
        let c1 = Arc::new(AtomicUsize::new(0));
        let c2 = Arc::new(AtomicUsize::new(0));
        let c3 = Arc::new(AtomicUsize::new(0));

        let mut providers: HashMap<String, Arc<dyn EmailProvider>> = HashMap::new();
        providers.insert(
            "aliyun".into(),
            Arc::new(MockProvider {
                id: "aliyun".into(),
                kind: "aliyun_dm",
                mode: MockMode::Ok,
                calls: c1.clone(),
            }),
        );
        providers.insert(
            "flaky".into(),
            Arc::new(MockProvider {
                id: "flaky".into(),
                kind: "resend",
                mode: MockMode::Transient,
                calls: c2.clone(),
            }),
        );
        providers.insert(
            "perm_fail".into(),
            Arc::new(MockProvider {
                id: "perm_fail".into(),
                kind: "aliyun_dm",
                mode: MockMode::Permanent,
                calls: c3.clone(),
            }),
        );

        let router = EmailRouter::from_parts(
            providers,
            &["aliyun".into()],
            &[
                RouteRuleConfig {
                    domains: vec!["qq.com".into(), "*.qq.com".into()],
                    providers: vec!["aliyun".into()],
                },
                RouteRuleConfig {
                    domains: vec!["gmail.com".into()],
                    providers: vec!["flaky".into(), "aliyun".into()],
                },
                RouteRuleConfig {
                    domains: vec!["bad.test".into()],
                    providers: vec!["perm_fail".into(), "aliyun".into()],
                },
            ],
        )
        .unwrap();

        // 1. Wildcard match
        let r1 = router.send(&sample_msg("u@vip.qq.com")).await.unwrap();
        assert_eq!(r1.provider_id, "aliyun");
        assert_eq!(c1.load(Ordering::SeqCst), 1);

        // 2. Transient failover: flaky -> aliyun
        let r2 = router.send(&sample_msg("u@gmail.com")).await.unwrap();
        assert_eq!(r2.provider_id, "aliyun");
        assert_eq!(c2.load(Ordering::SeqCst), 1);
        assert_eq!(c1.load(Ordering::SeqCst), 2);

        // 3. Permanent error must NOT fall back to aliyun
        let err = router.send(&sample_msg("u@bad.test")).await.unwrap_err();
        assert!(matches!(err, MailError::Permanent { .. }));
        assert_eq!(c3.load(Ordering::SeqCst), 1);
        assert_eq!(c1.load(Ordering::SeqCst), 2);
    }
}
