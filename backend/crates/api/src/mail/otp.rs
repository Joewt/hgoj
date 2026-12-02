use crate::mail::EmailPurpose;
use crate::redis_bus::RedisBus;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub const OTP_TTL_SECS: u64 = 600;
pub const OTP_COOLDOWN_SECS: u64 = 60;
pub const OTP_MAX_ATTEMPTS: u8 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredOtp {
    code_hash: String,
    salt: String,
    attempts_left: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpVerifyError {
    ExpiredOrMissing,
    InvalidCode,
}

pub struct EmailOtpStore {
    redis: Option<RedisBus>,
    fallback: Mutex<HashMap<String, (String, Instant)>>,
}

impl EmailOtpStore {
    pub fn new(redis: Option<RedisBus>) -> Self {
        Self {
            redis,
            fallback: Mutex::new(HashMap::new()),
        }
    }

    fn otp_key(purpose: EmailPurpose, email: &str) -> String {
        format!(
            "hgoj:email_otp:{}:{}",
            purpose.as_str(),
            email.trim().to_ascii_lowercase()
        )
    }

    fn cooldown_key(purpose: EmailPurpose, email: &str) -> String {
        format!(
            "hgoj:email_cd:{}:{}",
            purpose.as_str(),
            email.trim().to_ascii_lowercase()
        )
    }

    /// Atomically acquire the 60s send cooldown for `(purpose, email)`.
    /// Returns `true` if acquired, `false` if still cooling down.
    pub async fn acquire_cooldown(&self, purpose: EmailPurpose, email: &str) -> bool {
        let key = Self::cooldown_key(purpose, email);
        if let Some(ref redis) = self.redis {
            if let Some(ok) = redis.set_kv_nx_ex(&key, "1", OTP_COOLDOWN_SECS).await {
                return ok;
            }
        }
        let now = Instant::now();
        let mut map = self.fallback.lock().unwrap();
        if let Some((_, exp)) = map.get(&key) {
            if *exp > now {
                return false;
            }
        }
        map.insert(
            key,
            (
                "1".to_string(),
                now + Duration::from_secs(OTP_COOLDOWN_SECS),
            ),
        );
        true
    }

    pub async fn clear_cooldown(&self, purpose: EmailPurpose, email: &str) {
        let key = Self::cooldown_key(purpose, email);
        if let Some(ref redis) = self.redis {
            if redis.del_kv(&key).await.is_some() {
                return;
            }
        }
        let mut map = self.fallback.lock().unwrap();
        map.remove(&key);
    }

    pub async fn clear_otp(&self, purpose: EmailPurpose, email: &str) {
        let key = Self::otp_key(purpose, email);
        self.delete_raw(&key).await;
    }

    /// Generate a cryptographic 6-digit OTP, store its salted SHA-256 hash with 10-min TTL,
    /// and return the plaintext code for delivery.
    pub async fn issue_code(&self, purpose: EmailPurpose, email: &str) -> String {
        let code = generate_six_digit_code();
        let mut salt_bytes = [0u8; 16];
        OsRng.fill_bytes(&mut salt_bytes);
        let salt = hex::encode(salt_bytes);
        let code_hash = hash_otp(&salt, &code);

        let record = StoredOtp {
            code_hash,
            salt,
            attempts_left: OTP_MAX_ATTEMPTS,
        };
        let json = serde_json::to_string(&record).expect("StoredOtp serialization");
        let key = Self::otp_key(purpose, email);

        if let Some(ref redis) = self.redis {
            if redis.set_kv_ex(&key, &json, OTP_TTL_SECS).await.is_some() {
                return code;
            }
        }

        let mut map = self.fallback.lock().unwrap();
        map.insert(
            key,
            (json, Instant::now() + Duration::from_secs(OTP_TTL_SECS)),
        );
        code
    }

    /// Verify and atomically consume an OTP code. Decrements remaining attempts on mismatch
    /// and deletes the entry once attempts reach 0.
    pub async fn verify_and_consume(
        &self,
        purpose: EmailPurpose,
        email: &str,
        candidate: &str,
    ) -> Result<(), OtpVerifyError> {
        let key = Self::otp_key(purpose, email);
        let trimmed = candidate.trim();
        if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return Err(OtpVerifyError::InvalidCode);
        }

        let (raw, remaining_ttl) = self
            .get_raw_with_ttl(&key)
            .await
            .ok_or(OtpVerifyError::ExpiredOrMissing)?;
        let mut stored: StoredOtp =
            serde_json::from_str(&raw).map_err(|_| OtpVerifyError::ExpiredOrMissing)?;

        let expected = hex::decode(&stored.code_hash).unwrap_or_default();
        let actual = hex::decode(hash_otp(&stored.salt, trimmed)).unwrap_or_default();
        let matched = expected.len() == actual.len() && bool::from(expected.ct_eq(&actual));

        if matched {
            self.delete_raw(&key).await;
            return Ok(());
        }

        if stored.attempts_left <= 1 {
            self.delete_raw(&key).await;
            return Err(OtpVerifyError::ExpiredOrMissing);
        }

        stored.attempts_left -= 1;
        let updated_json = serde_json::to_string(&stored).expect("StoredOtp serialization");
        self.set_raw(&key, &updated_json, remaining_ttl.max(1))
            .await;
        Err(OtpVerifyError::InvalidCode)
    }

    async fn get_raw_with_ttl(&self, key: &str) -> Option<(String, u64)> {
        if let Some(ref redis) = self.redis {
            if let Some(val_opt) = redis.get_kv(key).await {
                let val = val_opt?;
                let ttl = redis.ttl_kv(key).await.unwrap_or(OTP_TTL_SECS as i64);
                return Some((val, ttl.max(1) as u64));
            }
        }
        let now = Instant::now();
        let mut map = self.fallback.lock().unwrap();
        if let Some((val, exp)) = map.get(key) {
            if *exp > now {
                let rem = exp.saturating_duration_since(now).as_secs().max(1);
                return Some((val.clone(), rem));
            }
            map.remove(key);
        }
        None
    }

    async fn set_raw(&self, key: &str, val: &str, ttl_secs: u64) {
        if let Some(ref redis) = self.redis {
            if redis.set_kv_ex(key, val, ttl_secs).await.is_some() {
                return;
            }
        }
        let mut map = self.fallback.lock().unwrap();
        map.insert(
            key.to_string(),
            (
                val.to_string(),
                Instant::now() + Duration::from_secs(ttl_secs),
            ),
        );
    }

    async fn delete_raw(&self, key: &str) {
        if let Some(ref redis) = self.redis {
            if redis.del_kv(key).await.is_some() {
                return;
            }
        }
        let mut map = self.fallback.lock().unwrap();
        map.remove(key);
    }
}

fn generate_six_digit_code() -> String {
    let mut bytes = [0u8; 4];
    OsRng.fill_bytes(&mut bytes);
    let n = u32::from_be_bytes(bytes) % 1_000_000;
    format!("{:06}", n)
}

fn hash_otp(salt: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_otp_issue_verify_and_consume() {
        let store = EmailOtpStore::new(None);
        let code = store
            .issue_code(EmailPurpose::VerifyEmail, "Alice@QQ.com")
            .await;
        assert_eq!(code.len(), 6);

        // Isolated by purpose namespace
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::ResetPassword, "alice@qq.com", &code)
                .await,
            Err(OtpVerifyError::ExpiredOrMissing)
        );

        // Wrong code decrements attempts
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::VerifyEmail, "alice@qq.com", "000000")
                .await,
            Err(OtpVerifyError::InvalidCode)
        );

        // Correct code succeeds and consumes
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::VerifyEmail, "alice@qq.com", &code)
                .await,
            Ok(())
        );

        // Replay fails
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::VerifyEmail, "alice@qq.com", &code)
                .await,
            Err(OtpVerifyError::ExpiredOrMissing)
        );
    }

    #[tokio::test]
    async fn test_otp_max_attempts_lockout_cooldown_and_clear() {
        let store = EmailOtpStore::new(None);
        assert!(
            store
                .acquire_cooldown(EmailPurpose::ResetPassword, "u@hgoj.ac")
                .await
        );
        assert!(
            !store
                .acquire_cooldown(EmailPurpose::ResetPassword, "u@hgoj.ac")
                .await
        );
        store
            .clear_cooldown(EmailPurpose::ResetPassword, "u@hgoj.ac")
            .await;
        assert!(
            store
                .acquire_cooldown(EmailPurpose::ResetPassword, "u@hgoj.ac")
                .await
        );

        let code = store
            .issue_code(EmailPurpose::ResetPassword, "u@hgoj.ac")
            .await;
        let wrong = if code == "111111" { "222222" } else { "111111" };
        for _ in 0..(OTP_MAX_ATTEMPTS - 1) {
            assert_eq!(
                store
                    .verify_and_consume(EmailPurpose::ResetPassword, "u@hgoj.ac", wrong)
                    .await,
                Err(OtpVerifyError::InvalidCode)
            );
        }
        // 5th wrong attempt invalidates the OTP
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::ResetPassword, "u@hgoj.ac", wrong)
                .await,
            Err(OtpVerifyError::ExpiredOrMissing)
        );
        // Even correct code now fails
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::ResetPassword, "u@hgoj.ac", &code)
                .await,
            Err(OtpVerifyError::ExpiredOrMissing)
        );

        // clear_otp deletes pending code
        let c2 = store
            .issue_code(EmailPurpose::VerifyEmail, "u@hgoj.ac")
            .await;
        store
            .clear_otp(EmailPurpose::VerifyEmail, "u@hgoj.ac")
            .await;
        assert_eq!(
            store
                .verify_and_consume(EmailPurpose::VerifyEmail, "u@hgoj.ac", &c2)
                .await,
            Err(OtpVerifyError::ExpiredOrMissing)
        );
    }
}
