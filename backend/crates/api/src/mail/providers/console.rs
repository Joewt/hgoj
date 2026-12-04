use crate::mail::{BoxFuture, EmailMessage, EmailProvider, MailError, SendReceipt};
use tracing::info;
use uuid::Uuid;

pub struct ConsoleProvider {
    id: String,
}

impl ConsoleProvider {
    pub fn new(id: String) -> Self {
        Self { id }
    }
}

impl EmailProvider for ConsoleProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn kind(&self) -> &'static str {
        "console"
    }

    fn send<'a>(&'a self, msg: &'a EmailMessage) -> BoxFuture<'a, Result<SendReceipt, MailError>> {
        Box::pin(async move {
            let msg_id = format!("console-{}", Uuid::new_v4());
            info!(
                provider_id = %self.id,
                to = %msg.to,
                purpose = %msg.purpose.as_str(),
                subject = %msg.subject,
                text_body = %msg.text_body,
                message_id = %msg_id,
                "[ConsoleProvider] Simulated email delivery"
            );
            Ok(SendReceipt {
                provider_id: self.id.clone(),
                provider_kind: self.kind(),
                message_id: Some(msg_id),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::EmailPurpose;

    #[tokio::test]
    async fn console_provider_delivers_and_returns_receipt() {
        let p = ConsoleProvider::new("console-default".into());
        assert_eq!(p.id(), "console-default");
        assert_eq!(p.kind(), "console");

        let msg = EmailMessage {
            to: "user@hgoj.ac".into(),
            subject: "Verify".into(),
            html_body: "<p>123456</p>".into(),
            text_body: "123456".into(),
            purpose: EmailPurpose::VerifyEmail,
            tag: None,
        };
        let receipt = p.send(&msg).await.unwrap();
        assert_eq!(receipt.provider_id, "console-default");
        assert_eq!(receipt.provider_kind, "console");
        assert!(receipt
            .message_id
            .as_deref()
            .unwrap()
            .starts_with("console-"));
    }
}
