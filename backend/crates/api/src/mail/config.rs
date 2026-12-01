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

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProviderConfig {
    Console {
        id: String,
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

fn default_aliyun_endpoint() -> String {
    "https://dm.aliyuncs.com".to_string()
}

impl ProviderConfig {
    pub fn id(&self) -> &str {
        match self {
            ProviderConfig::Console { id } => id,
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
    /// Load mail configuration from `MAIL_CONFIG_PATH` or `MAIL_CONFIG_JSON`.
    /// Falls back to a single `console` provider when neither is set.
    pub fn from_env() -> Result<Self, MailError> {
        if let Ok(path) = std::env::var("MAIL_CONFIG_PATH") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                let raw = std::fs::read_to_string(trimmed).map_err(|e| {
                    MailError::Config(format!("failed to read MAIL_CONFIG_PATH '{}': {}", trimmed, e))
                })?;
                return Self::parse_json_with_env(&raw, |k| std::env::var(k).ok());
            }
        }

        if let Ok(raw) = std::env::var("MAIL_CONFIG_JSON") {
            if !raw.trim().is_empty() {
                return Self::parse_json_with_env(&raw, |k| std::env::var(k).ok());
            }
        }

        Ok(Self::default())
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
}
