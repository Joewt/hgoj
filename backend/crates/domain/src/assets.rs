//! v3.19.0 generic asset storage domain types (pure, no IO).
//!
//! All public identity is the UUID `public_id`; internal BIGSERIAL ids never cross the HTTP or
//! package-manifest boundary. This module owns enums, limits, URL builders, Markdown reference
//! parsing and the content-binding matrix so API and DB layers share one source of truth.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Maximum size of a regular image upload (5 MiB).
pub const IMAGE_MAX_BYTES: usize = 5 * 1024 * 1024;
/// Maximum size of a PDF/ZIP attachment upload (20 MiB).
pub const ATTACHMENT_MAX_BYTES: usize = 20 * 1024 * 1024;
/// Maximum size of an avatar source upload (2 MiB).
pub const AVATAR_MAX_BYTES: usize = 2 * 1024 * 1024;
/// Maximum image edge in pixels.
pub const MAX_IMAGE_EDGE: u32 = 4096;
/// Maximum total pixels accepted after sniffing (50 MP).
pub const MAX_IMAGE_PIXELS: u64 = 50_000_000;
/// Thumbnail longest edge.
pub const THUMB_EDGE: u32 = 256;
/// Avatar output edge (square).
pub const AVATAR_EDGE: u32 = 512;
/// Maximum original filename characters persisted.
pub const MAX_ORIGINAL_NAME_CHARS: usize = 200;
/// Maximum problem package ZIP size (256 MiB).
pub const PACKAGE_MAX_BYTES: usize = 256 * 1024 * 1024;
/// Default upload rate limit (per user / 60s).
pub const DEFAULT_UPLOAD_RATE_PER_MIN: i64 = 30;
/// Default avatar upload rate limit (per user / day).
pub const DEFAULT_AVATAR_RATE_PER_DAY: i64 = 5;
/// Default total storage quota (50 GiB).
pub const DEFAULT_MAX_TOTAL_BYTES: i64 = 50 * 1024 * 1024 * 1024;
/// Default warn threshold percentage.
pub const DEFAULT_WARN_PERCENT: i64 = 80;
/// Default local free-space reserve (1 GiB).
pub const DEFAULT_MIN_FREE_BYTES: i64 = 1024 * 1024 * 1024;
/// Default trash retention in days.
pub const DEFAULT_TRASH_RETENTION_DAYS: i64 = 30;
/// Default unbound asset TTL in hours.
pub const DEFAULT_UNBOUND_TTL_HOURS: i64 = 24;
/// Default pending avatar TTL in days.
pub const DEFAULT_AVATAR_PENDING_TTL_DAYS: i64 = 7;

/// Asset category. Images get re-encoded and thumbnailed; attachments are stored verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Image,
    Attachment,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Attachment => "attachment",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "image" => Some(Self::Image),
            "attachment" => Some(Self::Attachment),
            _ => None,
        }
    }
}

/// Content scope an asset belongs to. `Unbound` assets may be attached later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetScope {
    Unbound,
    Global,
    Problem,
    Announcement,
    Contest,
    Avatar,
}

impl AssetScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::Global => "global",
            Self::Problem => "problem",
            Self::Announcement => "announcement",
            Self::Contest => "contest",
            Self::Avatar => "avatar",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "unbound" => Some(Self::Unbound),
            "global" => Some(Self::Global),
            "problem" => Some(Self::Problem),
            "announcement" => Some(Self::Announcement),
            "contest" => Some(Self::Contest),
            "avatar" => Some(Self::Avatar),
            _ => None,
        }
    }

    /// Content scopes that can hold Markdown asset references.
    pub fn is_content(self) -> bool {
        matches!(self, Self::Problem | Self::Announcement | Self::Contest)
    }
}

/// Avatar review lifecycle (regular assets default to `Approved`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetReviewStatus {
    Approved,
    Pending,
    Rejected,
    Canceled,
}

impl AssetReviewStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Pending => "pending",
            Self::Rejected => "rejected",
            Self::Canceled => "canceled",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "approved" => Some(Self::Approved),
            "pending" => Some(Self::Pending),
            "rejected" => Some(Self::Rejected),
            "canceled" => Some(Self::Canceled),
            _ => None,
        }
    }
}

/// Physical storage backend for an asset or variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackend {
    Local,
    S3,
}

impl StorageBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::S3 => "s3",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => Some(Self::Local),
            "s3" => Some(Self::S3),
            _ => None,
        }
    }
}

/// S3-compatible provider preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum S3Provider {
    Minio,
    AliyunOss,
    /// RustFS (S3-compatible, path-style by default; MinIO-style layout).
    #[serde(rename = "rustfs", alias = "rust_fs", alias = "rust-fs")]
    RustFs,
    #[default]
    Generic,
}

impl S3Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minio => "minio",
            Self::AliyunOss => "aliyun_oss",
            Self::RustFs => "rustfs",
            Self::Generic => "generic",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "minio" => Some(Self::Minio),
            "aliyun_oss" | "aliyun" | "oss" => Some(Self::AliyunOss),
            "rustfs" | "rust_fs" | "rust-fs" => Some(Self::RustFs),
            "generic" | "s3" => Some(Self::Generic),
            _ => None,
        }
    }
}

/// S3 addressing style. Alibaba OSS only supports virtual-hosted-style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum S3AddressingStyle {
    #[default]
    Path,
    Virtual,
}

impl S3AddressingStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Virtual => "virtual",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "path" | "path_style" | "path-style" => Some(Self::Path),
            "virtual" | "virtual_hosted" | "virtual-hosted" => Some(Self::Virtual),
            _ => None,
        }
    }
}

/// Map an accepted MIME type to the asset category.
pub fn kind_for_mime(mime: &str) -> Option<AssetKind> {
    match mime {
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" => Some(AssetKind::Image),
        "application/pdf" | "application/zip" => Some(AssetKind::Attachment),
        _ => None,
    }
}

/// File extension persisted for an accepted MIME type.
pub fn ext_for_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "application/pdf" => Some("pdf"),
        "application/zip" => Some("zip"),
        _ => None,
    }
}

/// Whether the MIME table allows this image type for avatars.
pub fn is_avatar_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/webp" | "image/gif"
    )
}

/// Build the canonical reader URL for an asset.
pub fn asset_url(public_id: Uuid) -> String {
    format!("/api/v1/assets/{public_id}")
}

/// Build the canonical thumbnail URL for an asset.
pub fn asset_thumb_url(public_id: Uuid) -> String {
    format!("/api/v1/assets/{public_id}/thumb")
}

/// Markdown snippet inserted by the editor.
pub fn asset_markdown(public_id: Uuid, original_name: &str, kind: AssetKind) -> String {
    let label = original_name.replace(['[', ']'], "");
    match kind {
        AssetKind::Image => format!("![{label}]({})", asset_url(public_id)),
        AssetKind::Attachment => format!("[{label}]({})", asset_url(public_id)),
    }
}

/// Remove directories, control characters, CR/LF and quotes; keep at most 200 chars.
/// The extension is preserved when possible.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string();

    let mut cleaned = String::with_capacity(base.len());
    for ch in base.chars() {
        let drop =
            ch.is_control() || matches!(ch, '"' | '\'' | '<' | '>' | '|' | '?' | '*' | ':' | '\0');
        if !drop {
            cleaned.push(ch);
        }
    }
    let cleaned = cleaned.trim_matches([' ', '.']).to_string();
    if cleaned.is_empty() {
        return "file".to_string();
    }

    if cleaned.chars().count() <= MAX_ORIGINAL_NAME_CHARS {
        return cleaned;
    }
    // Preserve a reasonable extension while truncating the stem.
    let (stem, ext) = match cleaned.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 10 => (stem, Some(ext)),
        _ => (cleaned.as_str(), None),
    };
    let ext_len = ext.map(|e| e.chars().count() + 1).unwrap_or(0);
    let keep = MAX_ORIGINAL_NAME_CHARS.saturating_sub(ext_len);
    let truncated: String = stem.chars().take(keep).collect();
    match ext {
        Some(ext) if !truncated.is_empty() => format!("{truncated}.{ext}"),
        _ => truncated,
    }
}

/// Extract every distinct asset public id referenced by Markdown or HTML text.
///
/// Accepts both relative (`/api/v1/assets/{uuid}`) and absolute URLs, with an optional `/thumb`
/// suffix. Only syntactically valid UUIDs are returned; order is first-seen.
pub fn extract_asset_public_ids(text: &str) -> Vec<Uuid> {
    const MARKER: &str = "/api/v1/assets/";
    let bytes = text.as_bytes();
    let mut out: Vec<Uuid> = Vec::new();
    let mut cursor = 0usize;

    while let Some(rel) = text[cursor..].find(MARKER) {
        let start = cursor + rel + MARKER.len();
        cursor = start;
        if start >= bytes.len() {
            break;
        }
        // A UUID is exactly 36 bytes (8-4-4-4-12).
        let end = start + 36;
        if end > bytes.len() {
            continue;
        }
        let candidate = &text[start..end];
        // Reject a longer hex-ish continuation (e.g. 37+ chars) so partial matches do not parse.
        if let Some(next) = text[end..].chars().next() {
            if next.is_ascii_alphanumeric() || next == '-' {
                continue;
            }
        }
        if let Ok(id) = Uuid::parse_str(candidate) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// Result of checking whether an asset may be bound/read by a target content item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetBindingOutcome {
    /// Already bound to the target (or freshly bound): allowed.
    Allow,
    /// Unbound asset must be bound to the target in the same transaction.
    Bind,
    /// Rejected with a stable error code.
    Reject(&'static str),
}

/// Content binding matrix shared by upload, save and visibility checks.
///
/// - `asset_scope == target` with matching id → allow
/// - unbound → bind (Admin anywhere; Teacher only own contest enforced by the handler)
/// - global → allowed only for public content
/// - any other scope → mismatch
pub fn evaluate_asset_binding(
    asset_scope: AssetScope,
    asset_scope_id: Option<i64>,
    target_scope: AssetScope,
    target_id: i64,
    target_is_public: bool,
) -> AssetBindingOutcome {
    match asset_scope {
        AssetScope::Unbound => AssetBindingOutcome::Bind,
        AssetScope::Global => {
            if target_is_public {
                AssetBindingOutcome::Allow
            } else {
                AssetBindingOutcome::Reject("asset_public_scope_forbidden")
            }
        }
        scope if scope == target_scope => {
            if asset_scope_id == Some(target_id) {
                AssetBindingOutcome::Allow
            } else {
                AssetBindingOutcome::Reject("asset_scope_mismatch")
            }
        }
        // Materialized content scopes can never be re-bound to a different target.
        _ => AssetBindingOutcome::Reject("asset_scope_mismatch"),
    }
}

/// Convert a `users.avatar_asset_public_id` into the public avatar URL when present.
pub fn custom_avatar_url(public_id: Option<Uuid>) -> Option<String> {
    public_id.map(asset_url)
}

/// Map text-backed enums to PostgreSQL `TEXT` without introducing database ENUM types.
macro_rules! pg_text_enum {
    ($ty:ty) => {
        impl sqlx::Type<sqlx::Postgres> for $ty {
            fn type_info() -> sqlx::postgres::PgTypeInfo {
                <&str as sqlx::Type<sqlx::Postgres>>::type_info()
            }

            fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
                <&str as sqlx::Type<sqlx::Postgres>>::compatible(ty)
            }
        }

        impl<'q> sqlx::Encode<'q, sqlx::Postgres> for $ty {
            fn encode_by_ref(
                &self,
                buf: &mut sqlx::postgres::PgArgumentBuffer,
            ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
                <&str as sqlx::Encode<'q, sqlx::Postgres>>::encode(self.as_str(), buf)
            }
        }

        impl<'r> sqlx::Decode<'r, sqlx::Postgres> for $ty {
            fn decode(
                value: sqlx::postgres::PgValueRef<'r>,
            ) -> Result<Self, sqlx::error::BoxDynError> {
                let raw = <&str as sqlx::Decode<'r, sqlx::Postgres>>::decode(value)?;
                Self::parse(raw).ok_or_else(|| format!("invalid {}: {raw}", stringify!($ty)).into())
            }
        }
    };
}

pg_text_enum!(AssetKind);
pg_text_enum!(AssetScope);
pg_text_enum!(AssetReviewStatus);
pg_text_enum!(StorageBackend);
pg_text_enum!(S3Provider);
pg_text_enum!(S3AddressingStyle);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_parse_roundtrip() {
        for kind in [AssetKind::Image, AssetKind::Attachment] {
            assert_eq!(AssetKind::parse(kind.as_str()), Some(kind));
        }
        for scope in [
            AssetScope::Unbound,
            AssetScope::Global,
            AssetScope::Problem,
            AssetScope::Announcement,
            AssetScope::Contest,
            AssetScope::Avatar,
        ] {
            assert_eq!(AssetScope::parse(scope.as_str()), Some(scope));
        }
        for status in [
            AssetReviewStatus::Approved,
            AssetReviewStatus::Pending,
            AssetReviewStatus::Rejected,
            AssetReviewStatus::Canceled,
        ] {
            assert_eq!(AssetReviewStatus::parse(status.as_str()), Some(status));
        }
        for backend in [StorageBackend::Local, StorageBackend::S3] {
            assert_eq!(StorageBackend::parse(backend.as_str()), Some(backend));
        }
        for provider in [
            S3Provider::Minio,
            S3Provider::AliyunOss,
            S3Provider::Generic,
        ] {
            assert_eq!(S3Provider::parse(provider.as_str()), Some(provider));
        }
        for style in [S3AddressingStyle::Path, S3AddressingStyle::Virtual] {
            assert_eq!(S3AddressingStyle::parse(style.as_str()), Some(style));
        }
        assert_eq!(S3Provider::parse("aliyun"), Some(S3Provider::AliyunOss));
        assert_eq!(S3Provider::parse("rustfs"), Some(S3Provider::RustFs));
        assert_eq!(S3Provider::parse("RustFS"), Some(S3Provider::RustFs));
        assert_eq!(AssetScope::parse("unknown"), None);
    }

    #[test]
    fn mime_table_is_whitelist_only() {
        assert_eq!(kind_for_mime("image/png"), Some(AssetKind::Image));
        assert_eq!(
            kind_for_mime("application/pdf"),
            Some(AssetKind::Attachment)
        );
        assert_eq!(kind_for_mime("image/svg+xml"), None);
        assert_eq!(kind_for_mime("text/html"), None);
        assert_eq!(ext_for_mime("image/jpeg"), Some("jpg"));
        assert!(is_avatar_image_mime("image/gif"));
        assert!(!is_avatar_image_mime("application/pdf"));
    }

    #[test]
    fn filename_sanitization_strips_paths_and_controls() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("C:\\temp\\a b.png"), "a b.png");
        assert_eq!(
            sanitize_filename("bad\r\nname\u{0000}\".png"),
            "badname.png"
        );
        assert_eq!(sanitize_filename("   "), "file");
        assert_eq!(sanitize_filename("..."), "file");
        let long = format!("{}.png", "a".repeat(400));
        let out = sanitize_filename(&long);
        assert_eq!(out.chars().count(), MAX_ORIGINAL_NAME_CHARS);
        assert!(out.ends_with(".png"));
    }

    #[test]
    fn markdown_reference_extraction() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let text = format!(
            "see ![x](/api/v1/assets/{a}) and https://oj.example.com/api/v1/assets/{b}/thumb and again /api/v1/assets/{a}"
        );
        assert_eq!(extract_asset_public_ids(&text), vec![a, b]);
        assert!(extract_asset_public_ids("no refs here").is_empty());
        assert!(extract_asset_public_ids("/api/v1/assets/123").is_empty());
        assert!(extract_asset_public_ids("/api/v1/assets/{not-a-uuid-value-at-all}").is_empty());
        // Trailing longer token rejected
        assert!(extract_asset_public_ids(&format!("/api/v1/assets/{a}extra")).is_empty());
    }

    #[test]
    fn binding_matrix() {
        use AssetBindingOutcome::*;
        assert_eq!(
            evaluate_asset_binding(AssetScope::Unbound, None, AssetScope::Problem, 7, false),
            Bind
        );
        assert_eq!(
            evaluate_asset_binding(AssetScope::Global, None, AssetScope::Problem, 7, true),
            Allow
        );
        assert_eq!(
            evaluate_asset_binding(AssetScope::Global, None, AssetScope::Problem, 7, false),
            Reject("asset_public_scope_forbidden")
        );
        assert_eq!(
            evaluate_asset_binding(AssetScope::Problem, Some(7), AssetScope::Problem, 7, false),
            Allow
        );
        assert_eq!(
            evaluate_asset_binding(AssetScope::Problem, Some(8), AssetScope::Problem, 7, false),
            Reject("asset_scope_mismatch")
        );
        assert_eq!(
            evaluate_asset_binding(AssetScope::Contest, Some(8), AssetScope::Problem, 7, true),
            Reject("asset_scope_mismatch")
        );
    }

    #[test]
    fn url_builders_use_public_id_only() {
        let id = Uuid::new_v4();
        assert_eq!(asset_url(id), format!("/api/v1/assets/{id}"));
        assert_eq!(asset_thumb_url(id), format!("/api/v1/assets/{id}/thumb"));
        assert!(
            asset_markdown(id, "a.png", AssetKind::Image).starts_with("![a.png](/api/v1/assets/")
        );
        assert!(asset_markdown(id, "a.zip", AssetKind::Attachment)
            .starts_with("[a.zip](/api/v1/assets/"));
    }
}
