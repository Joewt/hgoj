use hgoj_domain::AppError;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

/// Safely read every file in a ZIP archive into memory (no directories, no symlinks,
/// no absolute/`..` paths, and hard caps on entry count and decompressed bytes).
pub fn read_zip_entries(
    raw: &[u8],
    max_bytes: u64,
    max_entries: usize,
) -> Result<HashMap<String, Vec<u8>>, AppError> {
    let mut archive = ZipArchive::new(Cursor::new(raw))
        .map_err(|e| AppError::bad_request("invalid_package", format!("无效的 ZIP：{e}")))?;
    if archive.len() > max_entries {
        return Err(AppError::bad_request("invalid_package", "ZIP 条目过多"));
    }
    let mut entries = HashMap::new();
    let mut total = 0u64;
    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?;
        let name = file
            .name()
            .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?
            .replace('\\', "/");
        if name.is_empty()
            || name.starts_with('/')
            || name.split('/').any(|part| part == ".." || part == ".")
            || name.contains('\0')
        {
            return Err(AppError::bad_request("invalid_package", "ZIP 包含非法路径"));
        }
        if let Some(mode) = file.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(AppError::bad_request("invalid_package", "ZIP 包含符号链接"));
            }
        }
        if file.is_dir() {
            continue;
        }
        if file.size() > max_bytes {
            return Err(AppError::bad_request("invalid_package", "单个文件过大"));
        }
        let remaining = max_bytes.saturating_sub(total);
        let mut bytes = Vec::with_capacity(file.size().min(remaining).min(1024 * 1024) as usize);
        file.take(remaining.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?;
        if bytes.len() as u64 > remaining {
            return Err(AppError::bad_request("invalid_package", "解压总大小超限"));
        }
        total = total.saturating_add(bytes.len() as u64);
        entries.insert(name, bytes);
    }
    Ok(entries)
}
