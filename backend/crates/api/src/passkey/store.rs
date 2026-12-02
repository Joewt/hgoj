use crate::redis_bus::RedisBus;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use webauthn_rs::prelude::{DiscoverableAuthentication, PasskeyRegistration};

pub const PASSKEY_TICKET_TTL_SECS: u64 = 300;
pub const PASSKEY_CHALLENGE_TTL_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredBindTicket {
    user_id: i64,
    session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredRegChallenge {
    user_id: i64,
    state: PasskeyRegistration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredAuthChallenge {
    state: DiscoverableAuthentication,
}

pub struct PasskeyStateStore {
    redis: Option<RedisBus>,
    fallback: Mutex<HashMap<String, (String, Instant)>>,
}

impl PasskeyStateStore {
    pub fn new(redis: Option<RedisBus>) -> Self {
        Self {
            redis,
            fallback: Mutex::new(HashMap::new()),
        }
    }

    fn ticket_key(ticket: &str) -> String {
        format!("hgoj:passkey:ticket:{ticket}")
    }

    fn reg_key(challenge_id: &str) -> String {
        format!("hgoj:passkey:reg:{challenge_id}")
    }

    fn auth_key(challenge_id: &str) -> String {
        format!("hgoj:passkey:auth:{challenge_id}")
    }

    /// Issue a 5-minute retryable passkey binding ticket bound to `(user_id, session_id)`.
    pub async fn issue_bind_ticket(&self, user_id: i64, session_id: &str) -> String {
        let ticket = random_token_hex(32);
        let payload = StoredBindTicket {
            user_id,
            session_id: session_id.to_string(),
        };
        let json = serde_json::to_string(&payload).expect("StoredBindTicket serialization");
        self.set_raw(&Self::ticket_key(&ticket), &json, PASSKEY_TICKET_TTL_SECS)
            .await;
        ticket
    }

    /// Check whether a binding ticket is valid for `(user_id, session_id)` without consuming it.
    pub async fn verify_bind_ticket(&self, ticket: &str, user_id: i64, session_id: &str) -> bool {
        let trimmed = ticket.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Some(raw) = self.get_raw(&Self::ticket_key(trimmed)).await else {
            return false;
        };
        let Ok(stored) = serde_json::from_str::<StoredBindTicket>(&raw) else {
            return false;
        };
        stored.user_id == user_id && stored.session_id == session_id
    }

    /// Destroy a binding ticket after registration completes.
    pub async fn consume_bind_ticket(&self, ticket: &str, user_id: i64, session_id: &str) -> bool {
        if !self.verify_bind_ticket(ticket, user_id, session_id).await {
            return false;
        }
        self.delete_raw(&Self::ticket_key(ticket.trim())).await;
        true
    }

    /// Store a WebAuthn registration state in Redis (TTL 300s) and return its challenge_id.
    pub async fn save_reg_challenge(&self, user_id: i64, state: &PasskeyRegistration) -> String {
        let challenge_id = random_token_hex(24);
        let payload = StoredRegChallenge {
            user_id,
            state: state.clone(),
        };
        let json = serde_json::to_string(&payload).expect("StoredRegChallenge serialization");
        self.set_raw(
            &Self::reg_key(&challenge_id),
            &json,
            PASSKEY_CHALLENGE_TTL_SECS,
        )
        .await;
        challenge_id
    }

    /// Atomically consume a registration challenge and ensure it belongs to `user_id`.
    pub async fn take_reg_challenge(
        &self,
        challenge_id: &str,
        user_id: i64,
    ) -> Option<PasskeyRegistration> {
        let trimmed = challenge_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        let raw = self.get_del_raw(&Self::reg_key(trimmed)).await?;
        let stored = serde_json::from_str::<StoredRegChallenge>(&raw).ok()?;
        if stored.user_id != user_id {
            return None;
        }
        Some(stored.state)
    }

    /// Store a WebAuthn discoverable authentication state in Redis (TTL 300s).
    pub async fn save_auth_challenge(&self, state: &DiscoverableAuthentication) -> String {
        let challenge_id = random_token_hex(24);
        let payload = StoredAuthChallenge {
            state: state.clone(),
        };
        let json = serde_json::to_string(&payload).expect("StoredAuthChallenge serialization");
        self.set_raw(
            &Self::auth_key(&challenge_id),
            &json,
            PASSKEY_CHALLENGE_TTL_SECS,
        )
        .await;
        challenge_id
    }

    /// Atomically consume a discoverable authentication challenge.
    pub async fn take_auth_challenge(
        &self,
        challenge_id: &str,
    ) -> Option<DiscoverableAuthentication> {
        let trimmed = challenge_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        let raw = self.get_del_raw(&Self::auth_key(trimmed)).await?;
        let stored = serde_json::from_str::<StoredAuthChallenge>(&raw).ok()?;
        Some(stored.state)
    }

    async fn set_raw(&self, key: &str, val: &str, ttl_secs: u64) {
        if let Some(ref redis) = self.redis {
            if redis.set_kv_ex(key, val, ttl_secs).await.is_some() {
                return;
            }
        }
        let now = Instant::now();
        let mut map = self.fallback.lock().unwrap();
        map.retain(|_, (_, exp)| *exp > now);
        map.insert(
            key.to_string(),
            (val.to_string(), now + Duration::from_secs(ttl_secs)),
        );
    }

    async fn get_raw(&self, key: &str) -> Option<String> {
        if let Some(ref redis) = self.redis {
            if let Some(val_opt) = redis.get_kv(key).await {
                return val_opt;
            }
        }
        let now = Instant::now();
        let mut map = self.fallback.lock().unwrap();
        if let Some((val, exp)) = map.get(key) {
            if *exp > now {
                return Some(val.clone());
            }
            map.remove(key);
        }
        None
    }

    async fn get_del_raw(&self, key: &str) -> Option<String> {
        if let Some(ref redis) = self.redis {
            if let Some(val_opt) = redis.get_del_kv(key).await {
                return val_opt;
            }
        }
        let now = Instant::now();
        let mut map = self.fallback.lock().unwrap();
        let (val, exp) = map.remove(key)?;
        if exp > now {
            Some(val)
        } else {
            None
        }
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

fn random_token_hex(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passkey::config::{WebAuthnConfig, WebAuthnService};
    use webauthn_rs::prelude::Uuid;

    fn sample_service() -> WebAuthnService {
        let cfg = WebAuthnConfig::from_values(
            Some("localhost"),
            Some("http://localhost:5173"),
            Some("HGOJ"),
        )
        .unwrap()
        .unwrap();
        WebAuthnService::from_config(cfg).unwrap()
    }

    #[tokio::test]
    async fn bind_ticket_supports_retry_and_enforces_user_and_session_isolation() {
        let store = PasskeyStateStore::new(None);
        let ticket = store.issue_bind_ticket(42, "sess-a").await;

        // Reusable across verification checks (allows retrying after WebAuthn modal cancel)
        assert!(store.verify_bind_ticket(&ticket, 42, "sess-a").await);
        assert!(store.verify_bind_ticket(&ticket, 42, "sess-a").await);

        // Wrong user or wrong session rejected
        assert!(!store.verify_bind_ticket(&ticket, 99, "sess-a").await);
        assert!(!store.verify_bind_ticket(&ticket, 42, "sess-b").await);

        // Consuming destroys the ticket
        assert!(store.consume_bind_ticket(&ticket, 42, "sess-a").await);
        assert!(!store.verify_bind_ticket(&ticket, 42, "sess-a").await);
        assert!(!store.consume_bind_ticket(&ticket, 42, "sess-a").await);
    }

    #[tokio::test]
    async fn reg_and_auth_challenges_are_single_use() {
        let store = PasskeyStateStore::new(None);
        let svc = sample_service();

        let (_ccr, reg_state) = svc
            .start_passkey_registration(Uuid::new_v4(), "alice", "Alice", None)
            .unwrap();
        let reg_id = store.save_reg_challenge(7, &reg_state).await;

        // Wrong user cannot consume without burning? Wait: GETDEL consumes on take, so verify user isolation
        let wrong_id = store.save_reg_challenge(7, &reg_state).await;
        assert!(store.take_reg_challenge(&wrong_id, 8).await.is_none());

        // Right user succeeds once, second replay fails
        assert!(store.take_reg_challenge(&reg_id, 7).await.is_some());
        assert!(store.take_reg_challenge(&reg_id, 7).await.is_none());

        let (_rcr, auth_state) = svc.start_discoverable_authentication().unwrap();
        let auth_id = store.save_auth_challenge(&auth_state).await;
        assert!(store.take_auth_challenge(&auth_id).await.is_some());
        assert!(store.take_auth_challenge(&auth_id).await.is_none());
    }
}
