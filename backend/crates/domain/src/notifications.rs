pub const DEFAULT_NOTIFICATION_RETENTION_DAYS: u32 = 90;
pub const MAX_NOTIFICATION_RETENTION_DAYS: u32 = 3_650;
pub const NOTIFICATION_PAGE_SIZE_MAX: i64 = 50;
pub const MAX_NOTIFICATION_LINK_LEN: usize = 256;

/// Extensible notification category strings (stored as plain `text` without DB CHECK constraints).
pub mod notification_kind {
    pub const COMMENT_REPLY: &str = "comment_reply";
    pub const SOLUTION_TIPPED: &str = "solution_tipped";
    pub const SOLUTION_FEATURED: &str = "solution_featured";
    pub const CONTENT_MODERATED: &str = "content_moderated";
    pub const POINTS_CHANGED: &str = "points_changed";
    pub const SECURITY_ALERT: &str = "security_alert";
    pub const AVATAR_APPROVED: &str = "avatar_approved";
    pub const AVATAR_REJECTED: &str = "avatar_rejected";
    pub const CLARIFICATION_REPLY: &str = "clarification_reply";
}

/// Sanitize an in-app relative link path to prevent open redirects or control-character injection.
/// Only accepts paths starting with `/` (and never `//` or `/\`), without backslashes or control chars.
pub fn sanitize_link_path(path: Option<&str>) -> Option<String> {
    let raw = path?.trim();
    if raw.is_empty() || raw.len() > MAX_NOTIFICATION_LINK_LEN {
        return None;
    }
    if !raw.starts_with('/') || raw.starts_with("//") || raw.starts_with("/\\") {
        return None;
    }
    if raw.contains('\\') || raw.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(raw.to_string())
}

/// Parse `NOTIFICATION_RETENTION_DAYS` env string into `0..=3650` (0 disables auto-pruning).
pub fn parse_notification_retention_days(raw: Option<&str>) -> u32 {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return DEFAULT_NOTIFICATION_RETENTION_DAYS;
    };
    match val.parse::<u32>() {
        Ok(days) if days <= MAX_NOTIFICATION_RETENTION_DAYS => days,
        _ => DEFAULT_NOTIFICATION_RETENTION_DAYS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_link_path_accepts_safe_relative_paths() {
        assert_eq!(
            sanitize_link_path(Some("/problems/1001?tab=solutions#solution-42")),
            Some("/problems/1001?tab=solutions#solution-42".to_string())
        );
        assert_eq!(
            sanitize_link_path(Some("  /profile/security  ")),
            Some("/profile/security".to_string())
        );
        assert_eq!(sanitize_link_path(None), None);
        assert_eq!(sanitize_link_path(Some("")), None);
        assert_eq!(sanitize_link_path(Some("https://evil.example/x")), None);
        assert_eq!(sanitize_link_path(Some("//evil.example/x")), None);
        assert_eq!(sanitize_link_path(Some("/\\evil.example")), None);
        assert_eq!(sanitize_link_path(Some("/foo\\bar")), None);
        assert_eq!(sanitize_link_path(Some("/foo\nbar")), None);
        let too_long = format!("/{}", "a".repeat(260));
        assert_eq!(sanitize_link_path(Some(&too_long)), None);
    }

    #[test]
    fn parse_retention_days_bounds() {
        assert_eq!(parse_notification_retention_days(None), 90);
        assert_eq!(parse_notification_retention_days(Some("")), 90);
        assert_eq!(parse_notification_retention_days(Some("0")), 0);
        assert_eq!(parse_notification_retention_days(Some("30")), 30);
        assert_eq!(parse_notification_retention_days(Some("3650")), 3650);
        assert_eq!(parse_notification_retention_days(Some("9999")), 90);
        assert_eq!(parse_notification_retention_days(Some("invalid")), 90);
    }
}
