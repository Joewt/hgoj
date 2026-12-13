//! AES-256-GCM encryption for S3 credentials with current + historical key support.
//!
//! Ciphertext format: `v1:` + base64(nonce || ciphertext || tag). A fresh 12-byte nonce is used
//! per encryption. Decryption tries the current key first, then `STORAGE_ENCRYPTION_KEYS_PREVIOUS`
//! in order. Saving and rotation always use the current key.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use rand::Rng;
use std::env;

const PREFIX: &str = "v1:";
const NONCE_LEN: usize = 12;
const AAD: &[u8] = b"hgoj-storage-credentials-v1";

#[derive(Debug, thiserror::Error)]
pub enum StorageKeyError {
    #[error("STORAGE_ENCRYPTION_KEY is missing or invalid")]
    MissingCurrentKey,
    #[error("invalid ciphertext")]
    InvalidCiphertext,
    #[error("decryption failed (no matching key)")]
    Decrypt,
    #[error("encryption failed")]
    Encrypt,
}

#[derive(Debug, Clone, Default)]
pub struct StorageKeyring {
    current: Option<[u8; 32]>,
    previous: Vec<[u8; 32]>,
}

impl StorageKeyring {
    pub fn from_env() -> Self {
        let current = env::var("STORAGE_ENCRYPTION_KEY")
            .ok()
            .and_then(|raw| parse_key(&raw));
        let previous = env::var("STORAGE_ENCRYPTION_KEYS_PREVIOUS")
            .ok()
            .map(|raw| {
                raw.split(',')
                    .filter_map(|part| parse_key(part.trim()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Self { current, previous }
    }

    pub fn with_keys(current: Option<[u8; 32]>, previous: Vec<[u8; 32]>) -> Self {
        Self { current, previous }
    }

    pub fn is_writable(&self) -> bool {
        self.current.is_some()
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String, StorageKeyError> {
        let key = self.current.ok_or(StorageKeyError::MissingCurrentKey)?;
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| StorageKeyError::Encrypt)?;
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from(nonce_bytes);
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: AAD,
                },
            )
            .map_err(|_| StorageKeyError::Encrypt)?;
        let mut blob = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);
        Ok(format!(
            "{PREFIX}{}",
            base64::engine::general_purpose::STANDARD.encode(blob)
        ))
    }

    pub fn decrypt(&self, payload: &str) -> Result<String, StorageKeyError> {
        let encoded = payload
            .strip_prefix(PREFIX)
            .ok_or(StorageKeyError::InvalidCiphertext)?;
        let blob = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| StorageKeyError::InvalidCiphertext)?;
        if blob.len() <= NONCE_LEN {
            return Err(StorageKeyError::InvalidCiphertext);
        }
        let (nonce_bytes, ciphertext) = blob.split_at(NONCE_LEN);
        let nonce_array: [u8; NONCE_LEN] = nonce_bytes
            .try_into()
            .map_err(|_| StorageKeyError::InvalidCiphertext)?;
        let nonce = Nonce::from(nonce_array);

        let mut keys: Vec<&[u8; 32]> = Vec::with_capacity(1 + self.previous.len());
        if let Some(current) = self.current.as_ref() {
            keys.push(current);
        }
        keys.extend(self.previous.iter());

        for key in keys {
            let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| StorageKeyError::Decrypt)?;
            if let Ok(plaintext) = cipher.decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad: AAD,
                },
            ) {
                return String::from_utf8(plaintext).map_err(|_| StorageKeyError::Decrypt);
            }
        }
        Err(StorageKeyError::Decrypt)
    }
}

/// Parse a 32-byte key from hex (64 chars) or standard base64 (44 chars incl. padding).
pub fn parse_key(raw: &str) -> Option<[u8; 32]> {
    let trimmed = raw.trim();
    if trimmed.len() == 64 {
        let mut out = [0u8; 32];
        for (i, chunk) in trimmed.as_bytes().chunks(2).enumerate() {
            let s = std::str::from_utf8(chunk).ok()?;
            out[i] = u8::from_str_radix(s, 16).ok()?;
        }
        return Some(out);
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .ok()?;
    if decoded.len() != 32 {
        return None;
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&decoded);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    #[test]
    fn roundtrip_and_prefix() {
        let keyring = StorageKeyring::with_keys(Some(key(7)), vec![]);
        let ciphertext = keyring.encrypt("AKID-example-secret").unwrap();
        assert!(ciphertext.starts_with("v1:"));
        assert_ne!(ciphertext, "AKID-example-secret");
        assert_eq!(keyring.decrypt(&ciphertext).unwrap(), "AKID-example-secret");
        // Non-deterministic nonce
        assert_ne!(ciphertext, keyring.encrypt("AKID-example-secret").unwrap());
    }

    #[test]
    fn previous_keys_decrypt_and_current_is_required_to_encrypt() {
        let old = StorageKeyring::with_keys(Some(key(1)), vec![]);
        let old_ciphertext = old.encrypt("old-secret").unwrap();

        let rotated = StorageKeyring::with_keys(Some(key(2)), vec![key(1)]);
        assert_eq!(rotated.decrypt(&old_ciphertext).unwrap(), "old-secret");
        let new_ciphertext = rotated.encrypt("old-secret").unwrap();
        assert_ne!(old_ciphertext, new_ciphertext);

        let no_current = StorageKeyring::with_keys(None, vec![key(1)]);
        assert!(no_current.encrypt("x").is_err());
        assert_eq!(no_current.decrypt(&old_ciphertext).unwrap(), "old-secret");
    }

    #[test]
    fn invalid_payloads_and_keys_rejected() {
        let keyring = StorageKeyring::with_keys(Some(key(3)), vec![]);
        assert!(keyring.decrypt("plain-secret").is_err());
        assert!(keyring.decrypt("v1:not-base64").is_err());
        assert!(keyring.decrypt("v1:").is_err());
        let other = StorageKeyring::with_keys(Some(key(4)), vec![]);
        let ct = keyring.encrypt("x").unwrap();
        assert!(other.decrypt(&ct).is_err());

        assert_eq!(parse_key(&"11".repeat(32)), Some(key(0x11)));
        assert!(parse_key("short").is_none());
    }
}
