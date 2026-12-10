//! Configurable audit retention policy.
//!
//! Global default plus per-category overrides:
//!   AUDIT_LOG_RETENTION_DAYS=180
//!   AUDIT_LOG_RETENTION_DAYS_AUTH=365
//!   AUDIT_LOG_RETENTION_DAYS_SECURITY=730
//! A value of 0 disables automatic pruning for that category (or globally).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::{info, warn};
use utoipa::ToSchema;

pub const RETENTION_ENV: &str = "AUDIT_LOG_RETENTION_DAYS";
pub const RETENTION_ENV_PREFIX: &str = "AUDIT_LOG_RETENTION_DAYS_";
pub const DEFAULT_RETENTION_DAYS: i64 = 180;
pub const MAX_RETENTION_DAYS: i64 = 3650;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionPolicy {
    pub default_days: i64,
    pub overrides: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditRetentionView {
    pub default_days: i64,
    pub overrides: BTreeMap<String, i64>,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            default_days: DEFAULT_RETENTION_DAYS,
            overrides: BTreeMap::new(),
        }
    }
}

impl RetentionPolicy {
    pub fn from_env() -> Self {
        let raw_default = std::env::var(RETENTION_ENV).ok();
        let default_days = match raw_default.as_deref().map(str::trim) {
            None | Some("") => DEFAULT_RETENTION_DAYS,
            Some(value) => match parse_days_checked(Some(value)) {
                Some(days) => days,
                None => {
                    warn!(
                        env = RETENTION_ENV,
                        value = %value,
                        fallback = DEFAULT_RETENTION_DAYS,
                        "ignoring invalid audit retention default"
                    );
                    DEFAULT_RETENTION_DAYS
                }
            },
        };
        let mut overrides = BTreeMap::new();
        for (key, value) in std::env::vars() {
            let Some(category) = key.strip_prefix(RETENTION_ENV_PREFIX) else {
                continue;
            };
            let category = category.trim().to_ascii_lowercase();
            if category.is_empty() || value.trim().is_empty() {
                continue;
            }
            if let Some(days) = parse_days_checked(Some(&value)) {
                overrides.insert(category, days);
            } else {
                warn!(
                    env = %key,
                    value = %value,
                    "ignoring invalid audit retention override"
                );
            }
        }
        Self {
            default_days,
            overrides,
        }
    }

    pub fn days_for(&self, category: &str) -> i64 {
        self.overrides
            .get(category)
            .copied()
            .unwrap_or(self.default_days)
    }

    pub fn is_enabled(&self) -> bool {
        self.default_days > 0 || self.overrides.values().any(|days| *days > 0)
    }

    pub fn view(&self) -> AuditRetentionView {
        AuditRetentionView {
            default_days: self.default_days,
            overrides: self.overrides.clone(),
        }
    }
}

/// Parse a retention value. Missing/invalid values fall back to the default; 0 is preserved.
pub fn parse_days(raw: Option<&str>, fallback: i64) -> i64 {
    parse_days_checked(raw).unwrap_or(fallback)
}

pub fn parse_days_checked(raw: Option<&str>) -> Option<i64> {
    let value = raw?.trim();
    if value.is_empty() {
        return None;
    }
    let days = value.parse::<i64>().ok()?;
    if (0..=MAX_RETENTION_DAYS).contains(&days) {
        Some(days)
    } else {
        None
    }
}

/// Prune every currently observed category using its effective policy.
/// Returns the (category, deleted) pairs for logging/tests.
pub async fn prune_all_categories(
    pool: &PgPool,
    policy: &RetentionPolicy,
) -> Result<Vec<(String, u64)>, sqlx::Error> {
    let categories = hgoj_db::audit::list_audit_categories(pool).await?;
    let mut deleted = Vec::with_capacity(categories.len());
    for category in categories {
        let days = policy.days_for(&category);
        if days <= 0 {
            continue;
        }
        let removed =
            hgoj_db::audit::prune_audit_logs(pool, days as i32, Some(&category), None).await?;
        if removed > 0 {
            info!(category = %category, days, removed, "pruned audit logs");
        }
        deleted.push((category, removed));
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_days_with_bounds_and_zero() {
        assert_eq!(parse_days_checked(Some("180")), Some(180));
        assert_eq!(parse_days_checked(Some("0")), Some(0));
        assert_eq!(parse_days_checked(Some("3650")), Some(3650));
        assert_eq!(parse_days_checked(Some("3651")), None);
        assert_eq!(parse_days_checked(Some("-1")), None);
        assert_eq!(parse_days_checked(Some("abc")), None);
        assert_eq!(parse_days_checked(None), None);
        assert_eq!(parse_days(Some("bad"), 90), 90);
    }

    #[test]
    fn category_override_wins_over_default() {
        let policy = RetentionPolicy {
            default_days: 180,
            overrides: BTreeMap::from([("auth".to_string(), 365), ("security".to_string(), 0)]),
        };
        assert_eq!(policy.days_for("admin"), 180);
        assert_eq!(policy.days_for("auth"), 365);
        assert_eq!(policy.days_for("security"), 0);
        assert!(policy.is_enabled());
        assert_eq!(policy.view().default_days, 180);
        assert_eq!(policy.view().overrides.get("auth"), Some(&365));
    }

    #[test]
    fn disabled_when_every_category_is_zero() {
        let policy = RetentionPolicy {
            default_days: 0,
            overrides: BTreeMap::new(),
        };
        assert!(!policy.is_enabled());
    }
}
