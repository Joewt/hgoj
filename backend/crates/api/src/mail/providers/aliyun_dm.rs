use crate::mail::{BoxFuture, EmailMessage, EmailProvider, MailError, SendReceipt};
use chrono::Utc;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, HOST};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const API_ACTION: &str = "SingleSendMail";
const API_VERSION: &str = "2015-11-23";
const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=utf-8";

#[derive(Debug, Clone)]
pub struct AliyunDmSettings {
    pub id: String,
    pub endpoint: String,
    pub region: Option<String>,
    pub access_key_id: String,
    pub access_key_secret: String,
    pub from_address: String,
    pub from_alias: Option<String>,
    pub reply_to_address: bool,
    pub tag_name: Option<String>,
}

pub struct AliyunDirectMailProvider {
    settings: AliyunDmSettings,
    host: String,
    url: String,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct AliyunOkResponse {
    #[serde(rename = "EnvId")]
    env_id: Option<String>,
    #[serde(rename = "RequestId")]
    request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AliyunErrResponse {
    #[serde(rename = "Code")]
    code: Option<String>,
    #[serde(rename = "Message")]
    message: Option<String>,
    #[serde(rename = "RequestId")]
    request_id: Option<String>,
}

impl AliyunDirectMailProvider {
    pub fn new(settings: AliyunDmSettings, http: reqwest::Client) -> Result<Self, MailError> {
        if settings.access_key_id.trim().is_empty() || settings.access_key_secret.trim().is_empty()
        {
            return Err(MailError::Config(format!(
                "aliyun_dm provider '{}' requires non-empty access_key_id and access_key_secret",
                settings.id
            )));
        }
        if settings.from_address.trim().is_empty() || !settings.from_address.contains('@') {
            return Err(MailError::Config(format!(
                "aliyun_dm provider '{}' has invalid from_address",
                settings.id
            )));
        }
        if let Some(ref alias) = settings.from_alias {
            if alias.chars().count() >= 15 {
                return Err(MailError::Config(format!(
                    "aliyun_dm provider '{}' from_alias must be shorter than 15 characters",
                    settings.id
                )));
            }
        }

        let endpoint = settings.endpoint.trim().trim_end_matches('/').to_string();
        let parsed = reqwest::Url::parse(&endpoint).map_err(|e| {
            MailError::Config(format!(
                "aliyun_dm provider '{}' has invalid endpoint '{}': {}",
                settings.id, endpoint, e
            ))
        })?;
        let host = parsed
            .host_str()
            .ok_or_else(|| {
                MailError::Config(format!(
                    "aliyun_dm provider '{}' endpoint missing host",
                    settings.id
                ))
            })?
            .to_string();
        let url = format!("{}/", endpoint);

        Ok(Self {
            settings,
            host,
            url,
            http,
        })
    }

    fn build_form_body(&self, msg: &EmailMessage) -> String {
        let mut pairs: Vec<(&str, String)> = vec![
            ("AccountName", self.settings.from_address.clone()),
            ("AddressType", "1".to_string()),
            (
                "ReplyToAddress",
                if self.settings.reply_to_address {
                    "true".to_string()
                } else {
                    "false".to_string()
                },
            ),
            ("ToAddress", msg.to.clone()),
            ("Subject", msg.subject.clone()),
            ("HtmlBody", msg.html_body.clone()),
            ("TextBody", msg.text_body.clone()),
            ("ClickTrace", "0".to_string()),
        ];

        if let Some(ref alias) = self.settings.from_alias {
            if !alias.trim().is_empty() {
                pairs.push(("FromAlias", alias.trim().to_string()));
            }
        }

        // Alibaba Cloud DirectMail rejects TagName unless the exact tag was pre-created in console,
        // so only send TagName when explicitly configured on the provider.
        if let Some(tag) = self
            .settings
            .tag_name
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            pairs.push(("TagName", tag.to_string()));
        }

        pairs
            .into_iter()
            .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(&v)))
            .collect::<Vec<_>>()
            .join("&")
    }
}

impl EmailProvider for AliyunDirectMailProvider {
    fn id(&self) -> &str {
        &self.settings.id
    }

    fn kind(&self) -> &'static str {
        "aliyun_dm"
    }

    fn send<'a>(&'a self, msg: &'a EmailMessage) -> BoxFuture<'a, Result<SendReceipt, MailError>> {
        Box::pin(async move {
            let body = self.build_form_body(msg);
            let date = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            let nonce = Uuid::new_v4().to_string();
            let payload_hash = sha256_hex(body.as_bytes());

            let auth_header = build_acs3_authorization(
                &self.settings.access_key_id,
                &self.settings.access_key_secret,
                &self.host,
                API_ACTION,
                API_VERSION,
                &date,
                &nonce,
                &payload_hash,
            );

            let mut headers = HeaderMap::new();
            headers.insert(CONTENT_TYPE, HeaderValue::from_static(FORM_CONTENT_TYPE));
            headers.insert(
                HOST,
                HeaderValue::from_str(&self.host).map_err(|e| MailError::Config(e.to_string()))?,
            );
            headers.insert("x-acs-action", HeaderValue::from_static(API_ACTION));
            headers.insert("x-acs-version", HeaderValue::from_static(API_VERSION));
            headers.insert(
                "x-acs-date",
                HeaderValue::from_str(&date).map_err(|e| MailError::Config(e.to_string()))?,
            );
            headers.insert(
                "x-acs-signature-nonce",
                HeaderValue::from_str(&nonce).map_err(|e| MailError::Config(e.to_string()))?,
            );
            headers.insert(
                "x-acs-content-sha256",
                HeaderValue::from_str(&payload_hash)
                    .map_err(|e| MailError::Config(e.to_string()))?,
            );
            headers.insert(
                "Authorization",
                HeaderValue::from_str(&auth_header)
                    .map_err(|e| MailError::Config(e.to_string()))?,
            );

            let resp = self
                .http
                .post(&self.url)
                .headers(headers)
                .body(body)
                .send()
                .await
                .map_err(|e| MailError::Transient {
                    provider: self.settings.id.clone(),
                    provider_kind: self.kind(),
                    message: format!("HTTP request failed: {}", e),
                })?;

            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();

            if status.is_success() {
                let parsed: AliyunOkResponse =
                    serde_json::from_str(&text).unwrap_or(AliyunOkResponse {
                        env_id: None,
                        request_id: None,
                    });
                let message_id = parsed.env_id.or(parsed.request_id);
                return Ok(SendReceipt {
                    provider_id: self.settings.id.clone(),
                    provider_kind: self.kind(),
                    message_id,
                });
            }

            let err_body: Option<AliyunErrResponse> = serde_json::from_str(&text).ok();
            let code = err_body
                .as_ref()
                .and_then(|e| e.code.as_deref())
                .unwrap_or("UnknownError");
            let detail = err_body
                .as_ref()
                .and_then(|e| e.message.as_deref())
                .unwrap_or(&text);
            let req_id = err_body
                .as_ref()
                .and_then(|e| e.request_id.as_deref())
                .unwrap_or("-");

            let summary = format!(
                "HTTP {} [{}] {} (req={})",
                status.as_u16(),
                code,
                detail,
                req_id
            );
            if is_transient_aliyun_error(status.as_u16(), code) {
                Err(MailError::Transient {
                    provider: self.settings.id.clone(),
                    provider_kind: self.kind(),
                    message: summary,
                })
            } else {
                Err(MailError::Permanent {
                    provider: self.settings.id.clone(),
                    provider_kind: self.kind(),
                    message: summary,
                })
            }
        })
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// RFC 3986 percent-encoding for Alibaba Cloud form/query values.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", b));
        }
    }
    out
}

/// Build Alibaba Cloud OpenAPI V3 (`ACS3-HMAC-SHA256`) Authorization header.
#[allow(clippy::too_many_arguments)]
pub fn build_acs3_authorization(
    access_key_id: &str,
    access_key_secret: &str,
    host: &str,
    action: &str,
    version: &str,
    date: &str,
    nonce: &str,
    payload_hash: &str,
) -> String {
    let canonical_headers = format!(
        "content-type:{}\nhost:{}\nx-acs-action:{}\nx-acs-content-sha256:{}\nx-acs-date:{}\nx-acs-signature-nonce:{}\nx-acs-version:{}\n",
        FORM_CONTENT_TYPE, host, action, payload_hash, date, nonce, version
    );
    let signed_headers = "content-type;host;x-acs-action;x-acs-content-sha256;x-acs-date;x-acs-signature-nonce;x-acs-version";

    let canonical_request = format!(
        "POST\n/\n\n{}\n{}\n{}",
        canonical_headers, signed_headers, payload_hash
    );
    let hashed_canonical_request = sha256_hex(canonical_request.as_bytes());
    let string_to_sign = format!("ACS3-HMAC-SHA256\n{}", hashed_canonical_request);

    let signature = hex::encode(hmac_sha256(
        access_key_secret.as_bytes(),
        string_to_sign.as_bytes(),
    ));

    format!(
        "ACS3-HMAC-SHA256 Credential={},SignedHeaders={},Signature={}",
        access_key_id, signed_headers, signature
    )
}

/// RFC 2104 HMAC-SHA256 using existing `sha2` crate (zero extra dependencies).
fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let digest = Sha256::digest(key);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

pub fn is_transient_aliyun_error(http_status: u16, code: &str) -> bool {
    if http_status >= 500 || http_status == 429 || http_status == 408 {
        return true;
    }
    let upper = code.to_ascii_uppercase();
    upper.contains("THROTTL")
        || upper.contains("QUOTA")
        || upper.contains("LIMIT")
        || upper.contains("SERVICEUNAVAILABLE")
        || upper.contains("INTERNALERROR")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_percent_encode_rfc3986() {
        assert_eq!(percent_encode("abc-_.~123"), "abc-_.~123");
        assert_eq!(percent_encode("a b+c@hgoj.ac"), "a%20b%2Bc%40hgoj.ac");
    }

    #[test]
    fn test_acs3_signature_deterministic() {
        let payload_hash = sha256_hex(b"AccountName=noreply%40mail.hgoj.ac");
        let auth = build_acs3_authorization(
            "LTAI_DEMO",
            "SECRET_DEMO",
            "dm.aliyuncs.com",
            "SingleSendMail",
            "2015-11-23",
            "2026-11-30T12:00:00Z",
            "00000000-0000-4000-8000-000000000001",
            &payload_hash,
        );
        assert!(auth.starts_with("ACS3-HMAC-SHA256 Credential=LTAI_DEMO,SignedHeaders="));
        assert!(auth.contains(",Signature="));
        let sig = auth.split(",Signature=").nth(1).unwrap();
        assert_eq!(sig.len(), 64);
        assert!(sig.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_error_classification() {
        assert!(is_transient_aliyun_error(500, "InternalError"));
        assert!(is_transient_aliyun_error(429, "Throttling"));
        assert!(is_transient_aliyun_error(400, "InvalidQuota.Exceed"));
        assert!(!is_transient_aliyun_error(
            400,
            "InvalidReceiverName.Malformed"
        ));
        assert!(!is_transient_aliyun_error(
            404,
            "InvalidMailAddress.NotFound"
        ));
    }
}
