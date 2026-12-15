use gpui::{prelude::*, px, svg, IntoElement, Rgba};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum IconName {
    Grid,
    Server,
    Terminal,
    Archive,
    Sliders,
    Play,
    Stop,
    Rotate,
    Save,
    Copy,
    External,
    More,
    Check,
    Alert,
    X,
    Refresh,
    Download,
    Folder,
    Trash,
    Restore,
    Sun,
    Moon,
    Monitor,
    Tray,
    Scale,
    Search,
    Database,
    Cache,
    Web,
    Judge,
    Api,
    Cpu,
    Memory,
    Disk,
    Users,
    Key,
    Arrow,
    Clock,
    Shield,
    Plus,
    Info,
    Eye,
    EyeOff,
    Globe,
    ChevronDown,
    ChevronRight,
    FileCode,
}

macro_rules! icon_svg {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            r#"</svg>"#
        )
        .as_bytes()
    };
}

impl IconName {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            IconName::Grid => icon_svg!(
                r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#
            ),
            IconName::Server => icon_svg!(
                r#"<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><circle cx="7" cy="7.5" r="0.8" fill="black"/><circle cx="7" cy="16.5" r="0.8" fill="black"/>"#
            ),
            IconName::Terminal => {
                icon_svg!(r#"<path d="M4 17l6-5-6-5"/><path d="M12 19h8"/>"#)
            }
            IconName::Archive => icon_svg!(
                r#"<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9"/><path d="M10 13h4"/>"#
            ),
            IconName::Sliders => icon_svg!(
                r#"<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="8" cy="18" r="2"/>"#
            ),
            IconName::Play => icon_svg!(r#"<path d="M7 4l12 8-12 8z"/>"#),
            IconName::Stop => icon_svg!(r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#),
            IconName::Rotate => {
                icon_svg!(r#"<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>"#)
            }
            IconName::Save => icon_svg!(
                r#"<path d="M5 3h11l3 3v15H5z"/><path d="M8 3v6h8"/><path d="M8 14h8v7H8z"/>"#
            ),
            IconName::Copy => icon_svg!(
                r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>"#
            ),
            IconName::External => icon_svg!(
                r#"<path d="M14 4h6v6"/><path d="M20 4l-9 9"/><path d="M18 14v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h5"/>"#
            ),
            IconName::More => icon_svg!(
                r#"<circle cx="5" cy="12" r="1.2" fill="black"/><circle cx="12" cy="12" r="1.2" fill="black"/><circle cx="19" cy="12" r="1.2" fill="black"/>"#
            ),
            IconName::Check => icon_svg!(r#"<path d="M20 6L9 17l-5-5"/>"#),
            IconName::Alert => icon_svg!(
                r#"<path d="M12 3l9 16H3z"/><path d="M12 9v5"/><circle cx="12" cy="17" r="0.8" fill="black"/>"#
            ),
            IconName::X => icon_svg!(r#"<path d="M6 6l12 12M18 6L6 18"/>"#),
            IconName::Refresh => {
                icon_svg!(r#"<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>"#)
            }
            IconName::Download => {
                icon_svg!(r#"<path d="M12 3v12"/><path d="M7 10l5 5 5-5"/><path d="M4 21h16"/>"#)
            }
            IconName::Folder => icon_svg!(
                r#"<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
            ),
            IconName::Trash => icon_svg!(
                r#"<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 14h10l1-14"/>"#
            ),
            IconName::Restore => icon_svg!(
                r#"<path d="M4 11a8 8 0 1 1 2.3 5.7"/><path d="M4 4v7h7"/><path d="M12 8v5l3 2"/>"#
            ),
            IconName::Sun => icon_svg!(
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#
            ),
            IconName::Moon => {
                icon_svg!(r#"<path d="M21 12.8A8.5 8.5 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>"#)
            }
            IconName::Monitor => icon_svg!(
                r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/>"#
            ),
            IconName::Tray => icon_svg!(
                r#"<path d="M4 13h4l2 3h4l2-3h4"/><path d="M5 5h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"/>"#
            ),
            IconName::Scale => {
                icon_svg!(r#"<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>"#)
            }
            IconName::Search => {
                icon_svg!(r#"<circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/>"#)
            }
            IconName::Database => icon_svg!(
                r#"<ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v7c0 1.7 3.6 3 8 3s8-1.3 8-3V5"/><path d="M4 12v7c0 1.7 3.6 3 8 3s8-1.3 8-3v-7"/>"#
            ),
            IconName::Cache => icon_svg!(
                r#"<path d="M4 7h16M4 12h16M4 17h16"/><circle cx="8" cy="7" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="10" cy="17" r="1"/>"#
            ),
            IconName::Web => icon_svg!(
                r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>"#
            ),
            IconName::Judge => {
                icon_svg!(r#"<path d="M9 3h6l1 3h3v15H5V6h3z"/><path d="M9 12l2 2 4-4"/>"#)
            }
            IconName::Api => {
                icon_svg!(r#"<path d="M8 9l-4 3 4 3M16 9l4 3-4 3M13 5l-2 14"/>"#)
            }
            IconName::Cpu => icon_svg!(
                r#"<rect x="7" y="7" width="10" height="10" rx="2"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/>"#
            ),
            IconName::Memory => icon_svg!(
                r#"<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10M19 7v10"/>"#
            ),
            IconName::Disk => icon_svg!(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 14h18"/><circle cx="8" cy="17" r="1"/>"#
            ),
            IconName::Users => icon_svg!(
                r#"<circle cx="9" cy="8" r="3"/><path d="M3 20a6 6 0 0 1 12 0"/><path d="M16 5a3 3 0 0 1 0 6M18 20a6 6 0 0 0-3-5.2"/>"#
            ),
            IconName::Key => icon_svg!(
                r#"<circle cx="8" cy="15" r="4"/><path d="M11 12l8-8M16 4l4 4M14 6l3 3"/>"#
            ),
            IconName::Arrow => icon_svg!(r#"<path d="M5 12h14M13 6l6 6-6 6"/>"#),
            IconName::Clock => {
                icon_svg!(r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#)
            }
            IconName::Shield => icon_svg!(
                r#"<path d="M12 3l7 3v6c0 4.4-3 7.4-7 9-4-1.6-7-4.6-7-9V6z"/><path d="M9 12l2 2 4-4"/>"#
            ),
            IconName::Plus => icon_svg!(r#"<path d="M12 5v14M5 12h14"/>"#),
            IconName::Info => icon_svg!(
                r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v6"/><circle cx="12" cy="7.5" r="0.8" fill="black"/>"#
            ),
            IconName::Eye => icon_svg!(
                r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/>"#
            ),
            IconName::EyeOff => icon_svg!(
                r#"<path d="M3 3l18 18"/><path d="M10.6 10.6a2 2 0 0 0 2.8 2.8"/><path d="M9.9 5.1A10.6 10.6 0 0 1 12 5c6.5 0 10 7 10 7a18.5 18.5 0 0 1-3.3 4.3"/><path d="M6.6 6.6C4 8.5 2 12 2 12s3.5 7 10 7a10.4 10.4 0 0 0 5.4-1.5"/>"#
            ),
            IconName::Globe => icon_svg!(
                r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>"#
            ),
            IconName::ChevronDown => icon_svg!(r#"<path d="M6 9l6 6 6-6"/>"#),
            IconName::ChevronRight => icon_svg!(r#"<path d="M9 6l6 6-6 6"/>"#),
            IconName::FileCode => icon_svg!(
                r#"<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/><path d="M10 13l-2 2 2 2M14 13l2 2-2 2"/>"#
            ),
        }
    }

    pub fn for_service(id: &str) -> Self {
        match id {
            "web" => IconName::Web,
            "api" => IconName::Api,
            "postgres" => IconName::Database,
            "redis" => IconName::Cache,
            "rustfs" => IconName::Disk,
            _ if id.starts_with("judge") => IconName::Judge,
            _ => IconName::Server,
        }
    }
}

pub fn icon(name: IconName, size_px: f32, color: Rgba) -> impl IntoElement {
    svg()
        .data(name.bytes())
        .size(px(size_px))
        .flex_none()
        .text_color(color)
}
