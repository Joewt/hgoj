use anyhow::{bail, Context, Result};
use webauthn_rs::prelude::{
    AuthenticationResult, CreationChallengeResponse, CredentialID, DiscoverableAuthentication,
    Passkey, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential,
    RequestChallengeResponse, Url, Uuid, Webauthn, WebauthnBuilder, WebauthnResult,
};

#[derive(Debug, Clone)]
pub struct WebAuthnConfig {
    pub rp_id: String,
    pub rp_origins: Vec<Url>,
    pub rp_name: String,
}

impl WebAuthnConfig {
    pub fn from_env() -> Result<Option<Self>> {
        let rp_id = std::env::var("WEBAUTHN_RP_ID").ok();
        let rp_origins = std::env::var("WEBAUTHN_RP_ORIGINS").ok();
        let rp_name = std::env::var("WEBAUTHN_RP_NAME").ok();
        Self::from_values(rp_id.as_deref(), rp_origins.as_deref(), rp_name.as_deref())
    }

    pub fn from_values(
        rp_id_raw: Option<&str>,
        rp_origins_raw: Option<&str>,
        rp_name_raw: Option<&str>,
    ) -> Result<Option<Self>> {
        let rp_id = rp_id_raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());
        let origins_raw = rp_origins_raw.map(str::trim).filter(|s| !s.is_empty());

        match (rp_id, origins_raw) {
            (None, None) => Ok(None),
            (Some(_), None) => {
                bail!("WEBAUTHN_RP_ID is set but WEBAUTHN_RP_ORIGINS is empty")
            }
            (None, Some(_)) => {
                bail!("WEBAUTHN_RP_ORIGINS is set but WEBAUTHN_RP_ID is empty")
            }
            (Some(rp_id), Some(origins_str)) => {
                validate_rp_id(&rp_id)?;
                let mut rp_origins = Vec::new();
                for part in origins_str.split(',') {
                    let trimmed = part.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let url = Url::parse(trimmed)
                        .with_context(|| format!("Invalid WEBAUTHN_RP_ORIGINS entry: {trimmed}"))?;
                    validate_origin_for_rp(&rp_id, &url)?;
                    rp_origins.push(url);
                }
                if rp_origins.is_empty() {
                    bail!("WEBAUTHN_RP_ORIGINS contains no valid origin URLs");
                }
                let rp_name = rp_name_raw
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("HGOJ")
                    .to_string();
                Ok(Some(Self {
                    rp_id,
                    rp_origins,
                    rp_name,
                }))
            }
        }
    }
}

fn validate_rp_id(rp_id: &str) -> Result<()> {
    if rp_id.contains("://")
        || rp_id.contains('/')
        || rp_id.contains(':')
        || rp_id.chars().any(char::is_whitespace)
    {
        bail!(
            "WEBAUTHN_RP_ID must be a bare hostname without scheme, port, or path (got: {rp_id})"
        );
    }
    Ok(())
}

fn validate_origin_for_rp(rp_id: &str, origin: &Url) -> Result<()> {
    let scheme = origin.scheme();
    let host = origin
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("Origin {origin} is missing host"))?
        .to_ascii_lowercase();

    if host != "localhost" && scheme != "https" {
        bail!("Origin {origin} must use https:// (only localhost may use http://)");
    }
    if scheme != "https" && scheme != "http" {
        bail!("Origin {origin} must use http:// or https://");
    }
    if origin.path() != "/" || origin.query().is_some() || origin.fragment().is_some() {
        bail!("Origin {origin} must not include path, query, or fragment");
    }
    let suffix = format!(".{rp_id}");
    if host != rp_id && !host.ends_with(&suffix) {
        bail!("Origin host {host} does not match WEBAUTHN_RP_ID {rp_id}");
    }
    Ok(())
}

pub struct WebAuthnService {
    webauthn: Webauthn,
    rp_id: String,
    rp_origins: Vec<String>,
    rp_name: String,
}

impl WebAuthnService {
    pub fn from_config(cfg: WebAuthnConfig) -> Result<Self> {
        let primary = cfg
            .rp_origins
            .first()
            .ok_or_else(|| anyhow::anyhow!("WEBAUTHN_RP_ORIGINS cannot be empty"))?;
        let mut builder = WebauthnBuilder::new(&cfg.rp_id, primary)
            .map_err(|e| anyhow::anyhow!("Failed to initialize WebauthnBuilder: {e}"))?
            .rp_name(&cfg.rp_name);

        for extra in cfg.rp_origins.iter().skip(1) {
            builder = builder.append_allowed_origin(extra);
        }

        let webauthn = builder
            .build()
            .map_err(|e| anyhow::anyhow!("Failed to build Webauthn instance: {e}"))?;

        let rp_origins = cfg
            .rp_origins
            .iter()
            .map(|u| u.origin().ascii_serialization())
            .collect();

        Ok(Self {
            webauthn,
            rp_id: cfg.rp_id,
            rp_origins,
            rp_name: cfg.rp_name,
        })
    }

    pub fn rp_id(&self) -> &str {
        &self.rp_id
    }

    pub fn rp_origins(&self) -> &[String] {
        &self.rp_origins
    }

    pub fn rp_name(&self) -> &str {
        &self.rp_name
    }

    /// Start passkey registration ensuring discoverable (resident) key creation while leaving
    /// `authenticator_attachment` unset so Apple Passwords, 1Password, Windows Hello, and
    /// hardware keys all work seamlessly.
    pub fn start_passkey_registration(
        &self,
        user_unique_id: Uuid,
        user_name: &str,
        user_display_name: &str,
        exclude_credentials: Option<Vec<CredentialID>>,
    ) -> WebauthnResult<(CreationChallengeResponse, PasskeyRegistration)> {
        let (mut ccr, state) = self.webauthn.start_passkey_registration(
            user_unique_id,
            user_name,
            user_display_name,
            exclude_credentials,
        )?;
        if let Some(ref mut sel) = ccr.public_key.authenticator_selection {
            sel.authenticator_attachment = None;
            sel.resident_key = serde_json::from_str("\"required\"").ok();
            sel.require_resident_key = true;
        }
        Ok((ccr, state))
    }

    pub fn finish_passkey_registration(
        &self,
        reg: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
    ) -> WebauthnResult<Passkey> {
        self.webauthn.finish_passkey_registration(reg, state)
    }

    /// Start modal (non-conditional) discoverable passkey authentication.
    pub fn start_discoverable_authentication(
        &self,
    ) -> WebauthnResult<(RequestChallengeResponse, DiscoverableAuthentication)> {
        let (mut rcr, state) = self.webauthn.start_discoverable_authentication()?;
        // Clear Conditional UI mediation since login is explicitly triggered by a button click.
        rcr.mediation = None;
        Ok((rcr, state))
    }

    pub fn identify_discoverable_authentication<'a>(
        &self,
        cred: &'a PublicKeyCredential,
    ) -> WebauthnResult<(Uuid, &'a [u8])> {
        self.webauthn.identify_discoverable_authentication(cred)
    }

    pub fn finish_discoverable_authentication(
        &self,
        cred: &PublicKeyCredential,
        state: DiscoverableAuthentication,
        passkey: &Passkey,
    ) -> WebauthnResult<AuthenticationResult> {
        self.webauthn
            .finish_discoverable_authentication_v2(cred, state, passkey)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_when_both_env_vars_empty() {
        let cfg = WebAuthnConfig::from_values(None, None, None).unwrap();
        assert!(cfg.is_none());
        let cfg2 = WebAuthnConfig::from_values(Some("  "), Some(""), Some("HGOJ")).unwrap();
        assert!(cfg2.is_none());
    }

    #[test]
    fn rejects_partial_or_mismatched_config() {
        assert!(WebAuthnConfig::from_values(Some("hgoj.ac"), None, None).is_err());
        assert!(WebAuthnConfig::from_values(None, Some("https://hgoj.ac"), None).is_err());
        assert!(WebAuthnConfig::from_values(
            Some("https://hgoj.ac"),
            Some("https://hgoj.ac"),
            None
        )
        .is_err());
        assert!(
            WebAuthnConfig::from_values(Some("hgoj.ac"), Some("http://hgoj.ac"), None).is_err()
        );
        assert!(
            WebAuthnConfig::from_values(Some("hgoj.ac"), Some("https://evil.com"), None).is_err()
        );
        assert!(
            WebAuthnConfig::from_values(Some("hgoj.ac"), Some("https://myhgoj.ac"), None).is_err()
        );
    }

    #[test]
    fn builds_service_for_prod_subdomains_and_localhost() {
        let prod_cfg = WebAuthnConfig::from_values(
            Some("hgoj.ac"),
            Some("https://hgoj.ac, https://www.hgoj.ac"),
            Some("HGOJ"),
        )
        .unwrap()
        .unwrap();
        let prod_svc = WebAuthnService::from_config(prod_cfg).unwrap();
        assert_eq!(prod_svc.rp_id(), "hgoj.ac");
        assert_eq!(
            prod_svc.rp_origins(),
            &["https://hgoj.ac", "https://www.hgoj.ac"]
        );

        let local_cfg = WebAuthnConfig::from_values(
            Some("localhost"),
            Some("http://localhost:5173,http://localhost:8080"),
            None,
        )
        .unwrap()
        .unwrap();
        let local_svc = WebAuthnService::from_config(local_cfg).unwrap();
        assert_eq!(local_svc.rp_name(), "HGOJ");

        let (ccr, _reg) = local_svc
            .start_passkey_registration(Uuid::new_v4(), "alice", "Alice", None)
            .unwrap();
        let sel = ccr.public_key.authenticator_selection.unwrap();
        assert_eq!(
            serde_json::to_value(sel.resident_key).unwrap(),
            serde_json::json!("required")
        );
        assert!(sel.require_resident_key);
        assert!(sel.authenticator_attachment.is_none());

        let (rcr, _auth) = local_svc.start_discoverable_authentication().unwrap();
        assert!(rcr.mediation.is_none());
    }
}
