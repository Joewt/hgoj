use crate::mail::MailError;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct MailConfig {
    pub default_providers: Vec<String>,
    pub providers: Vec<ProviderConfig>,
    #[serde(default)]
    pub routes: Vec<RouteRuleConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RouteRuleConfig {
    pub domains: Vec<String>,
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtpSecurity {
    Tls,
    Starttls,
    None,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProviderConfig {
    Console {
        id: String,
    },
    Smtp {
        id: String,
        host: String,
        #[serde(default = "default_smtp_port")]
        port: u16,
        #[serde(default = "default_smtp_security")]
        security: SmtpSecurity,
        #[serde(default)]
        username: Option<String>,
        #[serde(default)]
        password: Option<String>,
        from_address: String,
        #[serde(default)]
        from_alias: Option<String>,
        #[serde(default)]
        reply_to: Option<String>,
        #[serde(default = "default_smtp_timeout_secs")]
        timeout_secs: u64,
    },
    AliyunDm {
        id: String,
        #[serde(default = "default_aliyun_endpoint")]
        endpoint: String,
        #[serde(default)]
        region: Option<String>,
        access_key_id: String,
        access_key_secret: String,
        from_address: String,
        #[serde(default)]
        from_alias: Option<String>,
        #[serde(default)]
        reply_to_address: bool,
        #[serde(default)]
        tag_name: Option<String>,
    },
}

fn default_smtp_port() -> u16 {
    465
}

fn default_smtp_security() -> SmtpSecurity {
    SmtpSecurity::Tls
}

fn default_smtp_timeout_secs() -> u64 {
    15
}

fn default_aliyun_endpoint() -> String {
    "https://dm.aliyuncs.com".to_string()
}

impl ProviderConfig {
    pub fn id(&self) -> &str {
        match self {
            ProviderConfig::Console { id } => id,
            ProviderConfig::Smtp { id, .. } => id,
            ProviderConfig::AliyunDm { id, .. } => id,
        }
    }
}

impl Default for MailConfig {
    fn default() -> Self {
        Self {
            default_providers: vec!["console".to_string()],
            providers: vec![ProviderConfig::Console {
                id: "console".to_string(),
            }],
            routes: vec![],
        }
    }
}

impl MailConfig {
    /// Load mail configuration from (in priority order):
    /// 1. `MAIL_CONFIG_PATH`
    /// 2. `MAIL_CONFIG_JSON`
    /// 3. Simple single-SMTP env vars (`SMTP_HOST`, `SMTP_FROM_ADDRESS`, `SMTP_PASSWORD`, ...)
    /// 4. Fallback `console` provider when none of the above is set.
    pub fn from_env() -> Result<Self, MailError> {
        if let Ok(path) = std::env::var("MAIL_CONFIG_PATH") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                let raw = std::fs::read_to_string(trimmed).map_err(|e| {
                    MailError::Config(format!(
                        "failed to read MAIL_CONFIG_PATH '{}': {}",
                        trimmed, e
                    ))
                })?;
                return Self::parse_json_with_env(&raw, |k| std::env::var(k).ok());
            }
        }

        if let Ok(raw) = std::env::var("MAIL_CONFIG_JSON") {
            if !raw.trim().is_empty() {
                return Self::parse_json_with_env(&raw, |k| std::env::var(k).ok());
            }
        }

        if let Some(cfg) = Self::from_simple_smtp_env(|k| std::env::var(k).ok())? {
            return Ok(cfg);
        }

        Ok(Self::default())
    }

    pub fn from_simple_smtp_env<F>(lookup: F) -> Result<Option<Self>, MailError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let get = |k: &str| {
            lookup(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let Some(host) = get("SMTP_HOST") else {
            return Ok(None);
        };

        let port: u16 = match get("SMTP_PORT") {
            Some(raw) => raw.parse::<u16>().map_err(|_| {
                MailError::Config(format!("invalid SMTP_PORT '{}': expected 1..=65535", raw))
            })?,
            None => default_smtp_port(),
        };

        let security = match get("SMTP_SECURITY") {
            Some(raw) => match raw.to_ascii_lowercase().as_str() {
                "tls" | "smtps" | "ssl" => SmtpSecurity::Tls,
                "starttls" => SmtpSecurity::Starttls,
                "none" | "plain" => SmtpSecurity::None,
                other => {
                    return Err(MailError::Config(format!(
                        "invalid SMTP_SECURITY '{}' (expected tls, starttls, or none)",
                        other
                    )))
                }
            },
            None => match port {
                465 => SmtpSecurity::Tls,
                587 | 25 => SmtpSecurity::Starttls,
                _ => SmtpSecurity::Tls,
            },
        };

        let from_address = get("SMTP_FROM_ADDRESS")
            .or_else(|| get("SMTP_USERNAME"))
            .ok_or_else(|| {
                MailError::Config(
                    "SMTP_HOST is set but SMTP_FROM_ADDRESS (or SMTP_USERNAME) is missing"
                        .to_string(),
                )
            })?;

        let username = get("SMTP_USERNAME").or_else(|| Some(from_address.clone()));
        let password = get("SMTP_PASSWORD");
        let from_alias = get("SMTP_FROM_ALIAS");
        let reply_to = get("SMTP_REPLY_TO");

        Ok(Some(Self {
            default_providers: vec!["smtp_primary".to_string()],
            providers: vec![ProviderConfig::Smtp {
                id: "smtp_primary".to_string(),
                host,
                port,
                security,
                username,
                password,
                from_address,
                from_alias,
                reply_to,
                timeout_secs: default_smtp_timeout_secs(),
            }],
            routes: vec![],
        }))
    }

    pub fn parse_json_with_env<F>(raw: &str, lookup: F) -> Result<Self, MailError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let expanded = expand_env_placeholders(raw, &lookup)?;
        let cfg: MailConfig = serde_json::from_str(&expanded)
            .map_err(|e| MailError::Config(format!("invalid mail config JSON: {}", e)))?;
        if cfg.providers.is_empty() {
            return Err(MailError::Config(
                "mail config must define at least one provider".to_string(),
            ));
        }
        if cfg.default_providers.is_empty() {
            return Err(MailError::Config(
                "mail config must define at least one default provider".to_string(),
            ));
        }
        Ok(cfg)
    }
}

/// Replace `${VAR_NAME}` placeholders using `lookup`.
pub fn expand_env_placeholders<F>(input: &str, lookup: &F) -> Result<String, MailError>
where
    F: Fn(&str) -> Option<String>,
{
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find('}') else {
            return Err(MailError::Config(
                "unclosed '${' placeholder in mail config".to_string(),
            ));
        };
        let var_name = after_open[..end].trim();
        if var_name.is_empty() {
            return Err(MailError::Config(
                "empty '${}' placeholder in mail config".to_string(),
            ));
        }
        let val = lookup(var_name).ok_or_else(|| {
            MailError::Config(format!(
                "missing environment variable '{}' referenced in mail config",
                var_name
            ))
        })?;
        // Escape JSON string characters safely in case secret contains quotes or backslashes
        let escaped = val.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&escaped);
        rest = &after_open[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_env_placeholders_ok() {
        let raw = r#"{
            "default_providers": ["aliyun_primary"],
            "providers": [
                {
                    "id": "aliyun_primary",
                    "kind": "aliyun_dm",
                    "access_key_id": "${TEST_AK}",
                    "access_key_secret": "${TEST_SK}",
                    "from_address": "noreply@mail.hgoj.ac",
                    "from_alias": "HGOJ"
                }
            ]
        }"#;
        let cfg = MailConfig::parse_json_with_env(raw, |k| match k {
            "TEST_AK" => Some("LTAI_demo".to_string()),
            "TEST_SK" => Some("secret_demo".to_string()),
            _ => None,
        })
        .expect("should parse");
        assert_eq!(cfg.providers.len(), 1);
        assert_eq!(cfg.providers[0].id(), "aliyun_primary");
    }

    #[test]
    fn test_expand_env_placeholders_missing() {
        let raw = r#"{"default_providers":["a"],"providers":[{"id":"a","kind":"aliyun_dm","access_key_id":"${MISSING_AK}","access_key_secret":"x","from_address":"a@b.com"}]}"#;
        let err = MailConfig::parse_json_with_env(raw, |_| None).unwrap_err();
        assert!(err.to_string().contains("MISSING_AK"));
    }

    #[test]
    fn test_smtp_config_json_and_simple_env() {
        let raw = r#"{
            "default_providers": ["smtp_primary"],
            "providers": [
                {
                    "id": "smtp_primary",
                    "kind": "smtp",
                    "host": "smtpdm.aliyun.com",
                    "port": 465,
                    "security": "tls",
                    "username": "noreply@mail.hgoj.ac",
                    "password": "${SMTP_PASSWORD}",
                    "from_address": "noreply@mail.hgoj.ac",
                    "from_alias": "HGOJ"
                }
            ]
        }"#;
        let cfg = MailConfig::parse_json_with_env(raw, |k| match k {
            "SMTP_PASSWORD" => Some("pw\"with\\quotes".to_string()),
            _ => None,
        })
        .expect("should parse smtp json");
        assert_eq!(cfg.providers.len(), 1);
        assert_eq!(cfg.providers[0].id(), "smtp_primary");

        let env_cfg = MailConfig::from_simple_smtp_env(|k| match k {
            "SMTP_HOST" => Some("smtpdm.aliyun.com".to_string()),
            "SMTP_PORT" => Some("587".to_string()),
            "SMTP_FROM_ADDRESS" => Some("noreply@mail.hgoj.ac".to_string()),
            "SMTP_PASSWORD" => Some("secret".to_string()),
            "SMTP_FROM_ALIAS" => Some("HGOJ".to_string()),
            _ => None,
        })
        .expect("should parse simple smtp env")
        .expect("should return Some");
        match &env_cfg.providers[0] {
            ProviderConfig::Smtp {
                host,
                port,
                security,
                username,
                ..
            } => {
                assert_eq!(host, "smtpdm.aliyun.com");
                assert_eq!(*port, 587);
                assert_eq!(*security, SmtpSecurity::Starttls);
                assert_eq!(username.as_deref(), Some("noreply@mail.hgoj.ac"));
            }
            other => panic!("expected smtp provider, got {:?}", other),
        }
    }
}
