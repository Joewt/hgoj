use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use uuid::Uuid;

/// Static AAGUID -> human-readable authenticator / password manager provider lookup.
///
/// Reference: FIDO Alliance / passkeydeveloper/passkey-authenticator-aaguids.
pub fn lookup_provider_name(aaguid: Option<&str>) -> String {
    let Some(raw) = aaguid else {
        return String::new();
    };
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized == "00000000-0000-0000-0000-000000000000" {
        return String::new();
    }

    let name = match normalized.as_str() {
        "fbfc3007-154e-4ecc-8c0b-6e020557d7bd" | "dd4ec289-e01d-41c9-bb89-70fa845d4bf2" => {
            "Apple iCloud Keychain"
        }
        "bada5566-a7aa-401f-bd96-45619a55120d" => "1Password",
        "ea9b8d66-4d01-1d21-3ce4-b6b48cb575d4" => "Google Password Manager",
        "08987058-cadc-4b81-b6e1-30de50dcbe96"
        | "9ddd1817-af5a-4672-a2b9-3e3dd95000a9"
        | "6028b017-b1d4-4c02-b4b3-afcdafc96bb2" => "Windows Hello",
        "d548826e-79b4-db40-a3d8-11116f7e8349" => "Bitwarden",
        "531126d6-e717-415c-9320-3d9aa6981239" => "Dashlane",
        "53414d53-554e-4700-0000-000000000000" => "Samsung Pass",
        "fdb141b2-5d84-443e-8a35-4698c205a502" => "KeePassXC",
        "0ea242b4-43c4-4a1b-8b17-dd6d0b6baec6" => "KeePassDX",
        "50726f74-6f6e-5061-7373-506173736b65" => "Proton Pass",
        "de503f9c-21a4-4f76-b4b7-558eb55c6f89" => "NordPass",
        "f3809540-7f14-49c1-a8b3-8f813b225541" => "Enpass",
        "adce0002-35bc-c60a-648b-0b25f1f05503" => "Chrome Touch ID",
        "b5397666-4885-aa6b-cebf-e52262a439a2" => "Chromium",
        "cb69481e-8ff7-4039-93ec-0a2729a154a8"
        | "2fc0579f-8113-47ea-b116-bb5a8db9202a"
        | "73bb0cd4-e502-49b8-9c6f-b59445bf720b"
        | "ee882879-721c-4913-9775-3dfcce97072a"
        | "fa2b99dc-9e39-4257-8f92-4a30d23c4118"
        | "c5ef55ff-ad9a-4b9f-b580-adebafe026d0" => "YubiKey 5",
        "d8522d9f-575b-4866-88a9-ba99fa02f35b" => "YubiKey Bio",
        "149a2021-8ef6-4133-96b8-81f8d5b7f1f5" | "a4e9fc6d-4cbe-4758-b8ba-37598bb5bbaa" => {
            "Yubico Security Key"
        }
        _ => "",
    };
    name.to_string()
}

/// Normalize optional AAGUID string: lowercase, return `None` for empty or all-zero AAGUID.
pub fn normalize_aaguid(raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "00000000-0000-0000-0000-000000000000" {
        None
    } else {
        Some(trimmed)
    }
}

/// Extract AAGUID from a WebAuthn registration credential JSON payload.
///
/// Even when `attestation: "none"` is used (standard for Apple iCloud Keychain, 1Password,
/// Google Password Manager, Windows Hello, etc.), the 16-byte AAGUID is present in
/// `authenticatorData[37..53]` when the AT (0x40) flag is set.
pub fn extract_aaguid_from_registration_json(cred: &serde_json::Value) -> Option<String> {
    let response = cred.get("response")?;

    // Path 1: direct `response.authenticatorData` (base64url)
    if let Some(auth_data_b64) = response.get("authenticatorData").and_then(|v| v.as_str()) {
        if let Ok(auth_data) = decode_b64url(auth_data_b64) {
            if let Some(aaguid) = extract_aaguid_from_auth_data(&auth_data) {
                return Some(aaguid);
            }
        }
    }

    // Path 2: decode `authData` byte string from CBOR `response.attestationObject`
    if let Some(att_b64) = response.get("attestationObject").and_then(|v| v.as_str()) {
        if let Ok(att_bytes) = decode_b64url(att_b64) {
            if let Some(auth_data) = extract_cbor_auth_data(&att_bytes) {
                if let Some(aaguid) = extract_aaguid_from_auth_data(auth_data) {
                    return Some(aaguid);
                }
            }
        }
    }

    None
}

fn decode_b64url(input: &str) -> Result<Vec<u8>, base64::DecodeError> {
    URL_SAFE_NO_PAD.decode(input.trim().trim_end_matches('='))
}

/// Extract AAGUID from raw WebAuthn `authenticatorData` bytes.
/// Layout: rpIdHash(32) | flags(1) | signCount(4) | [attestedCredentialData: aaguid(16) | ...]
fn extract_aaguid_from_auth_data(auth_data: &[u8]) -> Option<String> {
    if auth_data.len() < 53 {
        return None;
    }
    let flags = auth_data[32];
    if (flags & 0x40) == 0 {
        return None;
    }
    let uuid = Uuid::from_slice(&auth_data[37..53]).ok()?;
    normalize_aaguid(Some(uuid.to_string()))
}

/// Minimal CBOR map field lookup for the `"authData"` byte string inside `attestationObject`.
fn extract_cbor_auth_data(cbor: &[u8]) -> Option<&[u8]> {
    // Key `"authData"` in CBOR text string encoding: 0x68 (len 8) + b"authData"
    const KEY: &[u8] = b"\x68authData";
    let pos = cbor.windows(KEY.len()).position(|w| w == KEY)?;
    let rest = cbor.get(pos + KEY.len()..)?;
    let first = *rest.first()?;
    // Major type 2 = byte string (top 3 bits == 0b010)
    if (first >> 5) != 2 {
        return None;
    }
    let additional = first & 0x1f;
    let (len, header_len) = match additional {
        0..=23 => (additional as usize, 1usize),
        24 => (*rest.get(1)? as usize, 2usize),
        25 => {
            let b = rest.get(1..3)?;
            (u16::from_be_bytes([b[0], b[1]]) as usize, 3usize)
        }
        26 => {
            let b = rest.get(1..5)?;
            (
                u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize,
                5usize,
            )
        }
        _ => return None,
    };
    rest.get(header_len..header_len.checked_add(len)?)
}

/// Lightweight User-Agent parser returning `(device_os, device_browser)`.
pub fn parse_user_agent(ua: Option<&str>) -> (String, String) {
    let Some(raw) = ua.map(str::trim).filter(|s| !s.is_empty()) else {
        return (String::new(), String::new());
    };
    let lower = raw.to_ascii_lowercase();

    let os = if lower.contains("iphone") || lower.contains("ipad") || lower.contains("ipod") {
        "iOS"
    } else if lower.contains("android") {
        "Android"
    } else if lower.contains("mac os x") || lower.contains("macintosh") {
        "macOS"
    } else if lower.contains("windows") {
        "Windows"
    } else if lower.contains("cros") {
        "ChromeOS"
    } else if lower.contains("linux") {
        "Linux"
    } else {
        ""
    };

    let browser = if lower.contains("edg/") || lower.contains("edga/") || lower.contains("edgios/")
    {
        "Edge"
    } else if lower.contains("opr/") || lower.contains("opera") {
        "Opera"
    } else if lower.contains("firefox/") || lower.contains("fxios/") {
        "Firefox"
    } else if lower.contains("chrome/") || lower.contains("crios/") {
        "Chrome"
    } else if lower.contains("safari/") && !lower.contains("chromium/") {
        "Safari"
    } else if lower.contains("chromium/") {
        "Chromium"
    } else {
        ""
    };

    (os.to_string(), browser.to_string())
}

/// Build a readable default passkey display name (<= 64 chars) when the user leaves it blank.
pub fn default_passkey_name(provider_name: &str, device_os: &str, device_browser: &str) -> String {
    let p = provider_name.trim();
    let o = device_os.trim();
    let b = device_browser.trim();

    let raw = match (!p.is_empty(), !o.is_empty(), !b.is_empty()) {
        (true, true, _) => format!("{p} ({o})"),
        (true, false, _) => p.to_string(),
        (false, true, true) => format!("{o} · {b}"),
        (false, true, false) => format!("{o} Passkey"),
        (false, false, true) => format!("{b} Passkey"),
        (false, false, false) => "Passkey".to_string(),
    };

    raw.chars().take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_aaguids_case_insensitively() {
        assert_eq!(
            lookup_provider_name(Some("FBFC3007-154E-4ECC-8C0B-6E020557D7BD")),
            "Apple iCloud Keychain"
        );
        assert_eq!(
            lookup_provider_name(Some("bada5566-a7aa-401f-bd96-45619a55120d")),
            "1Password"
        );
        assert_eq!(
            lookup_provider_name(Some("00000000-0000-0000-0000-000000000000")),
            ""
        );
        assert_eq!(lookup_provider_name(None), "");
    }

    #[test]
    fn parses_common_user_agents() {
        assert_eq!(
            parse_user_agent(Some(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"
            )),
            ("macOS".into(), "Safari".into())
        );
        assert_eq!(
            parse_user_agent(Some(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0"
            )),
            ("Windows".into(), "Edge".into())
        );
        assert_eq!(
            parse_user_agent(Some(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0 Mobile/15E148 Safari/604.1"
            )),
            ("iOS".into(), "Chrome".into())
        );
        assert_eq!(parse_user_agent(None), (String::new(), String::new()));
    }

    #[test]
    fn builds_default_passkey_names() {
        assert_eq!(
            default_passkey_name("1Password", "macOS", "Chrome"),
            "1Password (macOS)"
        );
        assert_eq!(
            default_passkey_name("Apple iCloud Keychain", "", "Safari"),
            "Apple iCloud Keychain"
        );
        assert_eq!(
            default_passkey_name("", "Windows", "Edge"),
            "Windows · Edge"
        );
        assert_eq!(default_passkey_name("", "", ""), "Passkey");
    }

    #[test]
    fn extracts_aaguid_from_auth_data_and_cbor_attestation() {
        let aaguid = Uuid::parse_str("bada5566-a7aa-401f-bd96-45619a55120d").unwrap();
        let mut auth_data = vec![0u8; 32]; // rpIdHash
        auth_data.push(0x45); // UP | UV | AT
        auth_data.extend_from_slice(&[0, 0, 0, 1]); // signCount
        auth_data.extend_from_slice(aaguid.as_bytes()); // aaguid (16 bytes)
        auth_data.extend_from_slice(&[0, 4, 1, 2, 3, 4]); // credIdLen + credId

        // Direct authenticatorData
        let cred_direct = serde_json::json!({
            "response": {
                "authenticatorData": URL_SAFE_NO_PAD.encode(&auth_data)
            }
        });
        assert_eq!(
            extract_aaguid_from_registration_json(&cred_direct).as_deref(),
            Some("bada5566-a7aa-401f-bd96-45619a55120d")
        );

        // CBOR attestationObject containing authData
        let mut cbor = vec![0xa1]; // map(1)
        cbor.extend_from_slice(b"\x68authData");
        cbor.push(0x58); // bytes(u8 len)
        cbor.push(auth_data.len() as u8);
        cbor.extend_from_slice(&auth_data);

        let cred_cbor = serde_json::json!({
            "response": {
                "attestationObject": URL_SAFE_NO_PAD.encode(&cbor)
            }
        });
        assert_eq!(
            extract_aaguid_from_registration_json(&cred_cbor).as_deref(),
            Some("bada5566-a7aa-401f-bd96-45619a55120d")
        );
    }
}
