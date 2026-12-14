//! v3.20.0 theme identifiers shared by the API, database read/write and OpenAPI contract.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Built-in visual themes. The id is the only stable contract between backend and frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ThemeId {
    /// Existing blue/white visual language (pixel-identical after v3.20.0).
    #[default]
    Classic,
    /// Monochrome, square corners, monospace, outline-first.
    Geek,
    /// Warm paper canvas with serif headings.
    Paper,
    /// Solarized official palette with corrected text/border contrast.
    Solarized,
    /// Nord cold gray-blue with frost accents.
    Nord,
}

impl ThemeId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Geek => "geek",
            Self::Paper => "paper",
            Self::Solarized => "solarized",
            Self::Nord => "nord",
        }
    }

    /// Parse a persisted/API value. Unknown values return `None` so callers can fall back to
    /// `Classic` on reads and reject bad input on writes.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "classic" => Some(Self::Classic),
            "geek" => Some(Self::Geek),
            "paper" => Some(Self::Paper),
            "solarized" => Some(Self::Solarized),
            "nord" => Some(Self::Nord),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_roundtrip_and_trim() {
        for id in [
            ThemeId::Classic,
            ThemeId::Geek,
            ThemeId::Paper,
            ThemeId::Solarized,
            ThemeId::Nord,
        ] {
            assert_eq!(ThemeId::parse(id.as_str()), Some(id));
            assert_eq!(
                ThemeId::parse(&format!(" {} ", id.as_str().to_uppercase())),
                Some(id)
            );
        }
        assert_eq!(ThemeId::parse("unknown"), None);
        assert_eq!(ThemeId::parse(""), None);
    }

    #[test]
    fn default_is_classic() {
        assert_eq!(ThemeId::default(), ThemeId::Classic);
    }

    #[test]
    fn serde_uses_lowercase_ids() {
        assert_eq!(
            serde_json::to_string(&ThemeId::Classic).unwrap(),
            "\"classic\""
        );
        assert_eq!(serde_json::to_string(&ThemeId::Geek).unwrap(), "\"geek\"");
        assert_eq!(serde_json::to_string(&ThemeId::Paper).unwrap(), "\"paper\"");
        assert_eq!(
            serde_json::to_string(&ThemeId::Solarized).unwrap(),
            "\"solarized\""
        );
        assert_eq!(serde_json::to_string(&ThemeId::Nord).unwrap(), "\"nord\"");
        assert!(serde_json::from_str::<ThemeId>("\"neon\"").is_err());
    }
}
