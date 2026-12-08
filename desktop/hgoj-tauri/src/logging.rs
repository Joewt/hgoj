//! 滚动文件日志与强制脱敏（5 × 2 MB），绝不记录 Cookie / CSRF / 设备授权码 / Authorization / 源码。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ROTATED_FILES: usize = 5;

pub struct DesktopLogger {
    dir: PathBuf,
    debug_enabled: bool,
    lock: Mutex<()>,
}

impl DesktopLogger {
    pub fn new(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let debug_enabled = std::env::var("HGOJ_LOG")
            .map(|v| v.eq_ignore_ascii_case("debug"))
            .unwrap_or(false);
        Self {
            dir,
            debug_enabled,
            lock: Mutex::new(()),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn active_log_path(&self) -> PathBuf {
        self.dir.join("hgoj-desktop.log")
    }

    pub fn info(&self, module: &str, message: &str) {
        self.write_line("INFO", module, message);
    }

    pub fn warn(&self, module: &str, message: &str) {
        self.write_line("WARN", module, message);
    }

    pub fn error(&self, module: &str, message: &str) {
        self.write_line("ERROR", module, message);
    }

    pub fn debug(&self, module: &str, message: &str) {
        if self.debug_enabled {
            self.write_line("DEBUG", module, message);
        }
    }

    fn write_line(&self, level: &str, module: &str, message: &str) {
        let clean = redact_sensitive(message);
        let ts = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let line = format!("{ts} [{level}] [{module}] {clean}\n");

        let _guard = self.lock.lock().expect("logger lock");
        let path = self.active_log_path();
        if let Ok(meta) = fs::metadata(&path)
            && meta.len() >= MAX_FILE_BYTES
        {
            self.rotate(&path);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn rotate(&self, active: &Path) {
        for idx in (1..MAX_ROTATED_FILES).rev() {
            let src = self.dir.join(format!("hgoj-desktop.log.{idx}"));
            let dst = self.dir.join(format!("hgoj-desktop.log.{}", idx + 1));
            if src.exists() {
                let _ = fs::rename(&src, &dst);
            }
        }
        let first = self.dir.join("hgoj-desktop.log.1");
        let _ = fs::rename(active, first);
    }

    /// 读取最近 `max_lines` 行脱敏日志，供诊断包导出使用。
    pub fn tail_redacted(&self, max_lines: usize) -> Vec<String> {
        let _guard = self.lock.lock().expect("logger lock");
        let Ok(content) = fs::read_to_string(self.active_log_path()) else {
            return Vec::new();
        };
        let lines: Vec<String> = content.lines().map(redact_sensitive).collect();
        let start = lines.len().saturating_sub(max_lines);
        lines[start..].to_vec()
    }
}

/// 脱敏所有已知敏感凭证片段，防止日志或诊断包泄露。
pub fn redact_sensitive(input: &str) -> String {
    let mut out = input.to_string();
    for key in [
        "hgoj_sid",
        "hgoj_desktop_auth",
        "device_code",
        "x-csrf-token",
        "csrf_token",
        "authorization",
        "password",
    ] {
        out = redact_key_value(&out, key);
    }
    out
}

fn redact_key_value(text: &str, key: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let key_lower = key.to_ascii_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut cursor = 0usize;

    while let Some(rel) = lower[cursor..].find(&key_lower) {
        let idx = cursor + rel;
        let after_key = idx + key_lower.len();
        result.push_str(&text[cursor..after_key]);

        let rest = &text[after_key..];
        // Handle JSON `"key":"val"` or query/cookie `key=val` or header `key: val`
        let mut sep_len = 0usize;
        let bytes = rest.as_bytes();
        while sep_len < bytes.len() && matches!(bytes[sep_len], b'"' | b'\'' | b':' | b'=' | b' ') {
            sep_len += 1;
        }
        if sep_len == 0 {
            cursor = after_key;
            continue;
        }
        result.push_str(&rest[..sep_len]);
        let val_start = after_key + sep_len;
        let val_rest = &text[val_start..];
        let val_end_rel = val_rest
            .find([';', '&', '"', '\'', ' ', '\r', '\n', ',', '}'])
            .unwrap_or(val_rest.len());
        if val_end_rel > 0 {
            result.push_str("***");
        }
        cursor = val_start + val_end_rel;
    }

    result.push_str(&text[cursor..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_sensitive_strips_cookies_tokens_and_json_fields() {
        let raw = "Cookie: hgoj_sid=secret123; hgoj_desktop_auth=local999; x-csrf-token: tok_abc {\"device_code\":\"dev_xyz\"}";
        let clean = redact_sensitive(raw);
        assert!(!clean.contains("secret123"));
        assert!(!clean.contains("local999"));
        assert!(!clean.contains("tok_abc"));
        assert!(!clean.contains("dev_xyz"));
        assert!(clean.contains("***"));
    }
}
