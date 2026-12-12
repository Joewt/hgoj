pub mod config;
pub mod otp;
pub mod providers;
pub mod router;
pub mod templates;

use std::future::Future;
use std::pin::Pin;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EmailPurpose {
    VerifyEmail,
    ResetPassword,
    AddPasskey,
    ChangeEmail,
}

impl EmailPurpose {
    pub fn as_str(&self) -> &'static str {
        match self {
            EmailPurpose::VerifyEmail => "verify_email",
            EmailPurpose::ResetPassword => "reset_password",
            EmailPurpose::AddPasskey => "add_passkey",
            EmailPurpose::ChangeEmail => "change_email",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
    pub purpose: EmailPurpose,
    pub tag: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SendReceipt {
    pub provider_id: String,
    pub provider_kind: &'static str,
    pub message_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// Transient failure (timeout, 5xx, rate limit, quota): router may fail over to fallback provider.
    #[error("transient mail error ({provider}): {message}")]
    Transient {
        provider: String,
        provider_kind: &'static str,
        message: String,
    },

    /// Permanent failure (invalid recipient, policy reject): do not fail over.
    #[error("permanent mail error ({provider}): {message}")]
    Permanent {
        provider: String,
        provider_kind: &'static str,
        message: String,
    },

    /// Configuration or bootstrap error.
    #[error("mail configuration error: {0}")]
    Config(String),
}

impl MailError {
    pub fn provider_info(&self) -> (&str, &'static str) {
        match self {
            MailError::Transient {
                provider,
                provider_kind,
                ..
            }
            | MailError::Permanent {
                provider,
                provider_kind,
                ..
            } => (provider.as_str(), *provider_kind),
            MailError::Config(_) => ("config", "config"),
        }
    }
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait EmailProvider: Send + Sync {
    fn id(&self) -> &str;
    fn kind(&self) -> &'static str;
    fn send<'a>(&'a self, msg: &'a EmailMessage) -> BoxFuture<'a, Result<SendReceipt, MailError>>;
}

/// Extract lowercase ASCII domain from an email address.
pub fn extract_email_domain(email: &str) -> Option<String> {
    let trimmed = email.trim();
    let (_, domain) = trimmed.rsplit_once('@')?;
    let domain = domain.trim().to_ascii_lowercase();
    if domain.is_empty() || !domain.contains('.') {
        return None;
    }
    Some(domain)
}

/// Mask email local part for audit logs (e.g., `alice@qq.com` -> `al***@qq.com`).
pub fn mask_email(email: &str) -> String {
    let trimmed = email.trim();
    let Some((local, domain)) = trimmed.rsplit_once('@') else {
        return "***".to_string();
    };
    let chars: Vec<char> = local.chars().collect();
    let prefix: String = match chars.len() {
        0 => String::new(),
        1 => chars[0].to_string(),
        2 => chars[0].to_string(),
        _ => chars[..2].iter().collect(),
    };
    format!("{}***@{}", prefix, domain.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_email_domain() {
        assert_eq!(
            extract_email_domain("Alice@VIP.QQ.COM"),
            Some("vip.qq.com".to_string())
        );
        assert_eq!(extract_email_domain("invalid-email"), None);
        assert_eq!(extract_email_domain("user@localhost"), None);
    }

    #[test]
    fn test_mask_email() {
        assert_eq!(mask_email("alice@QQ.COM"), "al***@qq.com");
        assert_eq!(mask_email("ab@163.com"), "a***@163.com");
        assert_eq!(mask_email("a@163.com"), "a***@163.com");
    }
}
