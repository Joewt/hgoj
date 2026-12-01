pub mod aliyun_dm;
pub mod console;

use crate::mail::config::ProviderConfig;
use crate::mail::{EmailProvider, MailError};
use std::sync::Arc;

pub fn build_provider(
    cfg: &ProviderConfig,
    http: reqwest::Client,
) -> Result<Arc<dyn EmailProvider>, MailError> {
    match cfg {
        ProviderConfig::Console { id } => Ok(Arc::new(console::ConsoleProvider::new(id.clone()))),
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
