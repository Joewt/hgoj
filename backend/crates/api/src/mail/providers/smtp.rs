use crate::mail::config::SmtpSecurity;
use crate::mail::{BoxFuture, EmailMessage, EmailProvider, MailError, SendReceipt};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SmtpSettings {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from_address: String,
    pub from_alias: Option<String>,
    pub reply_to: Option<String>,
    pub timeout_secs: u64,
}

pub struct SmtpProvider {
    id: String,
    from: Mailbox,
    reply_to: Option<Mailbox>,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpProvider {
    pub fn new(settings: SmtpSettings) -> Result<Self, MailError> {
        let host = settings.host.trim().to_string();
        if host.is_empty() {
            return Err(MailError::Config(format!(
                "smtp provider '{}' requires non-empty host",
                settings.id
            )));
        }
        if settings.port == 0 {
            return Err(MailError::Config(format!(
                "smtp provider '{}' requires a valid port",
                settings.id
            )));
        }

        let from_addr = settings
            .from_address
            .trim()
            .parse::<lettre::Address>()
            .map_err(|e| {
                MailError::Config(format!(
                    "smtp provider '{}' has invalid from_address '{}': {}",
                    settings.id, settings.from_address, e
                ))
            })?;
        let alias = settings
            .from_alias
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let from = Mailbox::new(alias, from_addr);

        let reply_to = match settings
            .reply_to
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(addr) => Some(addr.parse::<Mailbox>().map_err(|e| {
                MailError::Config(format!(
                    "smtp provider '{}' has invalid reply_to '{}': {}",
                    settings.id, addr, e
                ))
            })?),
            None => None,
        };

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
            .port(settings.port)
            .timeout(Some(Duration::from_secs(settings.timeout_secs.max(3))));

        let tls = match settings.security {
            SmtpSecurity::Tls => {
                let params = TlsParameters::new(host.clone()).map_err(|e| {
                    MailError::Config(format!(
                        "smtp provider '{}' failed to initialize TLS parameters: {}",
                        settings.id, e
                    ))
                })?;
                Tls::Wrapper(params)
            }
            SmtpSecurity::Starttls => {
                let params = TlsParameters::new(host.clone()).map_err(|e| {
                    MailError::Config(format!(
                        "smtp provider '{}' failed to initialize STARTTLS parameters: {}",
                        settings.id, e
                    ))
                })?;
                Tls::Required(params)
            }
            SmtpSecurity::None => Tls::None,
        };
        builder = builder.tls(tls);

        if let Some(password) = settings
            .password
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            let username = settings
                .username
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .unwrap_or(settings.from_address.trim());
            builder = builder.credentials(Credentials::new(
                username.to_string(),
                password.to_string(),
            ));
        }

        Ok(Self {
            id: settings.id,
            from,
            reply_to,
            transport: builder.build(),
        })
    }

    fn build_message(&self, msg: &EmailMessage) -> Result<Message, MailError> {
        let to_mailbox = msg
            .to
            .trim()
            .parse::<Mailbox>()
            .map_err(|e| MailError::Permanent {
                provider: self.id.clone(),
                provider_kind: "smtp",
                message: format!("invalid recipient address '{}': {}", msg.to, e),
            })?;

        let mut builder = Message::builder()
            .from(self.from.clone())
            .to(to_mailbox)
            .subject(msg.subject.clone());

        if let Some(ref reply_to) = self.reply_to {
            builder = builder.reply_to(reply_to.clone());
        }

        builder
            .multipart(MultiPart::alternative_plain_html(
                msg.text_body.clone(),
                msg.html_body.clone(),
            ))
            .map_err(|e| MailError::Permanent {
                provider: self.id.clone(),
                provider_kind: "smtp",
                message: format!("failed to build MIME message: {}", e),
            })
    }
}

impl EmailProvider for SmtpProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn kind(&self) -> &'static str {
        "smtp"
    }

    fn send<'a>(&'a self, msg: &'a EmailMessage) -> BoxFuture<'a, Result<SendReceipt, MailError>> {
        Box::pin(async move {
            let email = self.build_message(msg)?;
            match self.transport.send(email).await {
                Ok(resp) => {
                    let msg_text = resp
                        .message()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let message_id = if msg_text.is_empty() {
                        Some(format!("smtp-{}", resp.code()))
                    } else {
                        Some(msg_text.chars().take(200).collect())
                    };
                    Ok(SendReceipt {
                        provider_id: self.id.clone(),
                        provider_kind: self.kind(),
                        message_id,
                    })
                }
                Err(err) => {
                    let summary = err.to_string();
                    if is_transient_smtp_error(&err, &summary) {
                        Err(MailError::Transient {
                            provider: self.id.clone(),
                            provider_kind: self.kind(),
                            message: summary,
                        })
                    } else {
                        Err(MailError::Permanent {
                            provider: self.id.clone(),
                            provider_kind: self.kind(),
                            message: summary,
                        })
                    }
                }
            }
        })
    }
}

fn is_transient_smtp_error(err: &lettre::transport::smtp::Error, summary: &str) -> bool {
    if err.is_transient() || err.is_timeout() || (!err.is_permanent() && !err.is_client()) {
        return true;
    }
    let lower = summary.to_ascii_lowercase();
    lower.contains("quota")
        || lower.contains("rate limit")
        || lower.contains("too many")
        || lower.contains("temporarily")
        || lower.contains("try again")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::EmailPurpose;

    fn sample_settings(security: SmtpSecurity) -> SmtpSettings {
        SmtpSettings {
            id: "aliyun_smtp".to_string(),
            host: "smtpdm.aliyun.com".to_string(),
            port: 465,
            security,
            username: None,
            password: Some("demo-smtp-pass".to_string()),
            from_address: "noreply@mail.hgoj.ac".to_string(),
            from_alias: Some("HGOJ".to_string()),
            reply_to: None,
            timeout_secs: 15,
        }
    }

    #[test]
    fn test_smtp_provider_builds_tls_starttls_and_none() {
        assert!(SmtpProvider::new(sample_settings(SmtpSecurity::Tls)).is_ok());
        assert!(SmtpProvider::new(sample_settings(SmtpSecurity::Starttls)).is_ok());
        assert!(SmtpProvider::new(sample_settings(SmtpSecurity::None)).is_ok());
    }

    #[test]
    fn test_smtp_provider_rejects_invalid_config() {
        let mut bad = sample_settings(SmtpSecurity::Tls);
        bad.host = "   ".to_string();
        assert!(SmtpProvider::new(bad).is_err());

        let mut bad_from = sample_settings(SmtpSecurity::Tls);
        bad_from.from_address = "not-an-email".to_string();
        assert!(SmtpProvider::new(bad_from).is_err());
    }

    #[test]
    fn test_smtp_builds_multipart_utf8_message() {
        let provider = SmtpProvider::new(sample_settings(SmtpSecurity::Tls)).unwrap();
        let msg = EmailMessage {
            to: "alice@qq.com".to_string(),
            subject: "[HGOJ] 邮箱验证码：123456".to_string(),
            html_body: "<p>验证码：<b>123456</b></p>".to_string(),
            text_body: "验证码：123456".to_string(),
            purpose: EmailPurpose::Register,
            tag: Some("hgoj-register".to_string()),
        };
        let built = provider.build_message(&msg).expect("should build MIME");
        let raw = String::from_utf8_lossy(&built.formatted()).to_string();
        assert!(raw.contains("From: HGOJ <noreply@mail.hgoj.ac>"));
        assert!(raw.contains("To: alice@qq.com"));
        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("text/plain"));
        assert!(raw.contains("text/html"));
    }

    #[tokio::test]
    async fn test_smtp_provider_real_tcp_delivery() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            write_half
                .write_all(b"220 mock.smtp.local ESMTP\r\n")
                .await
                .unwrap();

            let mut received_data = String::new();
            let mut in_data = false;
            loop {
                let mut line = String::new();
                let n = reader.read_line(&mut line).await.unwrap();
                if n == 0 {
                    break;
                }
                if in_data {
                    if line == ".\r\n" {
                        in_data = false;
                        write_half
                            .write_all(b"250 2.0.0 Ok: queued as MOCK-MSG-42\r\n")
                            .await
                            .unwrap();
                    } else {
                        received_data.push_str(&line);
                    }
                    continue;
                }
                let upper = line.to_ascii_uppercase();
                if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                    write_half
                        .write_all(b"250-mock.smtp.local\r\n250 SIZE 10485760\r\n")
                        .await
                        .unwrap();
                } else if upper.starts_with("MAIL FROM") || upper.starts_with("RCPT TO") {
                    write_half.write_all(b"250 OK\r\n").await.unwrap();
                } else if upper.starts_with("DATA") {
                    in_data = true;
                    write_half
                        .write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n")
                        .await
                        .unwrap();
                } else if upper.starts_with("QUIT") {
                    write_half.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                } else {
                    write_half.write_all(b"250 OK\r\n").await.unwrap();
                }
            }
            received_data
        });

        let provider = SmtpProvider::new(SmtpSettings {
            id: "mock_smtp".to_string(),
            host: "127.0.0.1".to_string(),
            port: addr.port(),
            security: SmtpSecurity::None,
            username: None,
            password: None,
            from_address: "noreply@mail.hgoj.ac".to_string(),
            from_alias: Some("HGOJ".to_string()),
            reply_to: None,
            timeout_secs: 5,
        })
        .unwrap();

        let msg = EmailMessage {
            to: "student@qq.com".to_string(),
            subject: "[HGOJ] Email Verification Code: 654321".to_string(),
            html_body: "<p>654321</p>".to_string(),
            text_body: "Your code is 654321".to_string(),
            purpose: EmailPurpose::Register,
            tag: None,
        };

        let receipt = provider.send(&msg).await.expect("SMTP send should succeed");
        assert_eq!(receipt.provider_id, "mock_smtp");
        assert_eq!(receipt.provider_kind, "smtp");
        assert!(receipt
            .message_id
            .as_deref()
            .unwrap_or("")
            .contains("MOCK-MSG-42"));

        let data = server.await.unwrap();
        assert!(data.contains("student@qq.com"));
        assert!(data.contains("654321"));
    }
}
