pub mod aliyun_dm;
pub mod console;
pub mod smtp;

use crate::mail::config::ProviderConfig;
use crate::mail::{EmailProvider, MailError};
use std::sync::Arc;

pub fn build_provider(
    cfg: &ProviderConfig,
    http: reqwest::Client,
) -> Result<Arc<dyn EmailProvider>, MailError> {
    match cfg {
        ProviderConfig::Console { id } => Ok(Arc::new(console::ConsoleProvider::new(id.clone()))),
        ProviderConfig::Smtp {
            id,
            host,
            port,
            security,
            username,
            password,
            from_address,
            from_alias,
            reply_to,
            timeout_secs,
        } => {
            let provider = smtp::SmtpProvider::new(smtp::SmtpSettings {
                id: id.clone(),
                host: host.clone(),
                port: *port,
                security: *security,
                username: username.clone(),
                password: password.clone(),
                from_address: from_address.clone(),
                from_alias: from_alias.clone(),
                reply_to: reply_to.clone(),
                timeout_secs: *timeout_secs,
            })?;
            Ok(Arc::new(provider))
        }
        ProviderConfig::AliyunDm {
            id,
            endpoint,
            region,
            access_key_id,
            access_key_secret,
            from_address,
            from_alias,
            reply_to_address,
            tag_name,
        } => {
            let provider = aliyun_dm::AliyunDirectMailProvider::new(
                aliyun_dm::AliyunDmSettings {
                    id: id.clone(),
                    endpoint: endpoint.clone(),
                    region: region.clone(),
                    access_key_id: access_key_id.clone(),
                    access_key_secret: access_key_secret.clone(),
                    from_address: from_address.clone(),
                    from_alias: from_alias.clone(),
                    reply_to_address: *reply_to_address,
                    tag_name: tag_name.clone(),
                },
                http,
            )?;
            Ok(Arc::new(provider))
        }
    }
}
