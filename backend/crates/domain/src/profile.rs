//! v3.9.0 user profile helpers: email-hash avatar provider, bio limits and activity streaks (pure, no IO).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

/// Maximum bio length in Unicode scalar values.
pub const BIO_MAX_CHARS: usize = 160;

/// Gravatar-compatible avatar service used to resolve `avatar_url` from the account email.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AvatarProvider {
    /// No external avatar; clients render a local identicon.
    None,
    /// https://cravatar.cn (Gravatar compatible, reachable in mainland China).
    #[default]
    Cravatar,
    /// https://gravatar.com
    Gravatar,
}

impl AvatarProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Cravatar => "cravatar",
            Self::Gravatar => "gravatar",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "cravatar" => Some(Self::Cravatar),
            "gravatar" => Some(Self::Gravatar),
            _ => None,
        }
    }
}

/// Build the avatar URL for a user. A custom, approved asset public id always wins; otherwise the
/// configured Gravatar-compatible provider is used (SHA-256 of the trimmed, lowercased email with
/// `d=404` so clients can detect "no avatar" and fall back to a local identicon).
pub fn avatar_url(
    provider: AvatarProvider,
    email: &str,
    custom_asset_public_id: Option<uuid::Uuid>,
) -> Option<String> {
    if let Some(public_id) = custom_asset_public_id {
        return Some(crate::assets::asset_url(public_id));
    }
    let normalized = email.trim().to_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let base = match provider {
        AvatarProvider::None => return None,
        AvatarProvider::Cravatar => "https://cravatar.cn/avatar",
        AvatarProvider::Gravatar => "https://www.gravatar.com/avatar",
    };
    let hash = hex::encode(Sha256::digest(normalized.as_bytes()));
    Some(format!("{base}/{hash}?d=404&s=320"))
}

/// Compute `(max_streak, current_streak)` from ascending, de-duplicated active dates.
/// `current_streak` counts consecutive active days ending at `today` (or yesterday, so an
/// unfinished current day does not break the streak).
pub fn activity_streaks(active_days: &[NaiveDate], today: NaiveDate) -> (i32, i32) {
    let mut max_streak = 0;
    let mut run = 0;
    let mut prev: Option<NaiveDate> = None;
    for &d in active_days {
        run = match prev {
            Some(p) if d.signed_duration_since(p).num_days() == 1 => run + 1,
            Some(p) if d == p => run,
            _ => 1,
        };
        max_streak = max_streak.max(run);
        prev = Some(d);
    }

    let mut current = 0;
    if let Some(&last) = active_days.last() {
        let gap = today.signed_duration_since(last).num_days();
        if gap == 0 || gap == 1 {
            current = 1;
            let mut cursor = last;
            for &d in active_days.iter().rev().skip(1) {
                if cursor.signed_duration_since(d).num_days() == 1 {
                    current += 1;
                    cursor = d;
                } else if d != cursor {
                    break;
                }
            }
        }
    }
    (max_streak, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn avatar_url_normalizes_and_respects_provider() {
        let a = avatar_url(AvatarProvider::Cravatar, "  Foo@Example.COM ", None).unwrap();
        let b = avatar_url(AvatarProvider::Cravatar, "foo@example.com", None).unwrap();
        assert_eq!(a, b);
        assert!(a.starts_with("https://cravatar.cn/avatar/"));
        assert!(a.ends_with("?d=404&s=320"));
        // sha256 hex = 64 chars
        let hash = a
            .trim_start_matches("https://cravatar.cn/avatar/")
            .split('?')
            .next()
            .unwrap();
        assert_eq!(hash.len(), 64);
        assert!(!a.contains("example"));

        let g = avatar_url(AvatarProvider::Gravatar, "foo@example.com", None).unwrap();
        assert!(g.starts_with("https://www.gravatar.com/avatar/"));
        assert_eq!(
            avatar_url(AvatarProvider::None, "foo@example.com", None),
            None
        );
        assert_eq!(avatar_url(AvatarProvider::Cravatar, "   ", None), None);

        // Approved custom asset always wins over the provider fallback.
        let public_id = uuid::Uuid::new_v4();
        assert_eq!(
            avatar_url(AvatarProvider::None, "foo@example.com", Some(public_id)),
            Some(format!("/api/v1/assets/{public_id}"))
        );
        assert_eq!(
            avatar_url(AvatarProvider::Cravatar, "foo@example.com", Some(public_id)),
            Some(format!("/api/v1/assets/{public_id}"))
        );
    }

    #[test]
    fn avatar_provider_parse_roundtrip() {
        for p in [
            AvatarProvider::None,
            AvatarProvider::Cravatar,
            AvatarProvider::Gravatar,
        ] {
            assert_eq!(AvatarProvider::parse(p.as_str()), Some(p));
        }
        assert_eq!(
            AvatarProvider::parse(" GRAVATAR "),
            Some(AvatarProvider::Gravatar)
        );
        assert_eq!(AvatarProvider::parse("other"), None);
    }

    #[test]
    fn streaks_basic() {
        let days = vec![
            d("2026-11-01"),
            d("2026-11-02"),
            d("2026-11-03"),
            d("2026-11-10"),
            d("2026-11-29"),
            d("2026-11-30"),
        ];
        assert_eq!(activity_streaks(&days, d("2026-12-01")), (3, 2));
        assert_eq!(activity_streaks(&days, d("2026-11-30")), (3, 2));
        assert_eq!(activity_streaks(&days, d("2026-12-02")), (3, 0));
        assert_eq!(activity_streaks(&[], d("2026-12-02")), (0, 0));
    }

    #[test]
    fn streaks_handle_duplicates_and_single_day() {
        let dup_days = vec![
            d("2026-12-01"),
            d("2026-12-01"),
            d("2026-12-02"),
            d("2026-12-02"),
            d("2026-12-03"),
        ];
        assert_eq!(activity_streaks(&dup_days, d("2026-12-03")), (3, 3));
        assert_eq!(
            activity_streaks(&[d("2026-12-04")], d("2026-12-04")),
            (1, 1)
        );
        // Future date relative to `today` does not count as current streak
        assert_eq!(
            activity_streaks(&[d("2026-12-10")], d("2026-12-04")),
            (1, 0)
        );
    }
}
