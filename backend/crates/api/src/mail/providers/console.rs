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
