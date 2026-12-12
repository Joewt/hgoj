pub const MAX_SESSION_UA_CHARS: usize = 512;

/// Metadata captured when creating or rotating an authenticated session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionMeta {
    pub ip: String,
    pub user_agent: String,
    pub auth_method: String,
    pub client_type: String,
    pub device_label: String,
}

impl Default for SessionMeta {
    fn default() -> Self {
        Self {
            ip: String::new(),
            user_agent: String::new(),
            auth_method: "password".to_string(),
            client_type: "web".to_string(),
            device_label: "Web Browser".to_string(),
        }
    }
}

impl SessionMeta {
    pub fn from_request(
        ip: Option<&str>,
        user_agent: Option<&str>,
        auth_method: &str,
        force_desktop: bool,
    ) -> Self {
        let ua = truncate_user_agent(user_agent.unwrap_or(""));
        let client_type = if force_desktop || infer_client_type(&ua) == "desktop" {
            "desktop".to_string()
        } else {
            "web".to_string()
        };
        let device_label = parse_device_label(&ua, &client_type);
        Self {
            ip: ip.unwrap_or("").trim().chars().take(64).collect(),
            user_agent: ua,
            auth_method: auth_method.to_string(),
            client_type,
            device_label,
        }
    }
}

pub fn truncate_user_agent(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_SESSION_UA_CHARS)
        .collect()
}

pub fn infer_client_type(user_agent: &str) -> &'static str {
    let lower = user_agent.to_ascii_lowercase();
    if lower.contains("hgojdesktop") || lower.contains("hgoj-desktop") || lower.contains("tauri") {
        "desktop"
    } else {
        "web"
    }
}

/// Lightweight, dependency-free User-Agent parser returning a friendly device label
/// (e.g., `Chrome · macOS`, `HGOJ Desktop · Windows`). Rules are ordered from most specific to most general.
pub fn parse_device_label(user_agent: &str, client_type: &str) -> String {
    let lower = user_agent.to_ascii_lowercase();

    let os = if lower.contains("iphone") || lower.contains("ipad") || lower.contains("ios") {
        Some("iOS")
    } else if lower.contains("android") {
        Some("Android")
    } else if lower.contains("mac os x") || lower.contains("macintosh") || lower.contains("macos") {
        Some("macOS")
    } else if lower.contains("windows") {
        Some("Windows")
    } else if lower.contains("linux") || lower.contains("x11") {
        Some("Linux")
    } else {
        None
    };

    let client = if client_type == "desktop"
        || lower.contains("hgojdesktop")
        || lower.contains("hgoj-desktop")
    {
        "HGOJ Desktop"
    } else if lower.contains("arc/") {
        "Arc"
    } else if lower.contains("edg/") || lower.contains("edge/") {
        "Edge"
    } else if lower.contains("opr/") || lower.contains("opera") {
        "Opera"
    } else if lower.contains("firefox/") || lower.contains("fxios/") {
        "Firefox"
    } else if lower.contains("chrome/") || lower.contains("crios/") || lower.contains("chromium/") {
        "Chrome"
    } else if lower.contains("safari/") {
        "Safari"
    } else if lower.contains("curl/") {
        "curl"
    } else if client_type == "desktop" {
        "Desktop Client"
    } else {
        "Web Browser"
    };

    match os {
        Some(platform) => format!("{} · {}", client, platform),
        None => client.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_device_label_orders_specific_browsers_first() {
        assert_eq!(
            parse_device_label(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Arc/1.70",
                "web"
            ),
            "Arc · macOS"
        );
        assert_eq!(
            parse_device_label(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
                "web"
            ),
            "Edge · Windows"
        );
        assert_eq!(
            parse_device_label(
                "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
                "web"
            ),
            "Firefox · Linux"
        );
        assert_eq!(
            parse_device_label(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 Version/17.5 Safari/605.1.15",
                "web"
            ),
            "Safari · macOS"
        );
        assert_eq!(
            parse_device_label("HGOJDesktop/3.18.0 (Windows NT 10.0)", "desktop"),
            "HGOJ Desktop · Windows"
        );
        assert_eq!(parse_device_label("", "web"), "Web Browser");
        assert_eq!(parse_device_label("", "desktop"), "HGOJ Desktop");
    }

    #[test]
    fn session_meta_truncates_and_infers_desktop() {
        let long_ua = format!("HGOJDesktop/3.18 {}", "x".repeat(600));
        let meta =
            SessionMeta::from_request(Some("127.0.0.1"), Some(&long_ua), "device_auth", true);
        assert_eq!(meta.client_type, "desktop");
        assert_eq!(meta.user_agent.chars().count(), MAX_SESSION_UA_CHARS);
        assert_eq!(meta.auth_method, "device_auth");
    }
}
