//! 工作台本地工作区管理：
//! - 所有文件严格限制在 `<app_data>/workspaces/<workspace_id>/` 内（防路径穿越）；
//! - 区分公开题（`p-{problemId}`）与比赛题（`c-{contestId}-{label}`）；
//! - 支持 6 语言默认主文件、原子保存、一次性旧草稿迁移、本地 `#include "..."` 检测，
//!   以及自动生成 `compile_commands.json`（C11/C++17）与 `.hgoj/rust-project.json`。

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings::app_config_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceFileEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_main: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInitResponse {
    pub workspace_id: String,
    pub root_dir: String,
    pub main_file: String,
    pub files: Vec<WorkspaceFileEntry>,
    pub migrated_from_legacy: bool,
}

pub struct WorkspaceManager {
    base_dir: PathBuf,
}

impl WorkspaceManager {
    pub fn new_default() -> Self {
        Self {
            base_dir: app_config_dir().join("workspaces"),
        }
    }

    pub fn from_base_dir(base_dir: PathBuf) -> Self {
        Self { base_dir }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// 校验工作区 ID 仅包含安全字符，返回规范化目录。
    pub fn resolve_workspace_dir(&self, workspace_id: &str) -> Result<PathBuf, String> {
        validate_workspace_id(workspace_id)?;
        let dir = self.base_dir.join(workspace_id);
        fs::create_dir_all(&dir).map_err(|e| format!("创建工作区目录失败: {e}"))?;
        let base_canon = strip_windows_verbatim_prefix(
            self.base_dir
                .canonicalize()
                .map_err(|e| format!("工作区根目录不可访问: {e}"))?,
        );
        let dir_canon = strip_windows_verbatim_prefix(
            dir.canonicalize()
                .map_err(|e| format!("工作区目录不可访问: {e}"))?,
        );
        if !dir_canon.starts_with(&base_canon) {
            return Err("检测到非法工作区路径".to_string());
        }
        Ok(dir_canon)
    }

    /// 安全解析工作区内的相对路径（严格防 `..` / 绝对路径 / 符号链接逃逸）。
    pub fn resolve_file_path(&self, workspace_id: &str, rel_path: &str) -> Result<PathBuf, String> {
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        let rel = validate_relative_path(rel_path)?;
        let target = ws_dir.join(&rel);
        if target.exists() {
            let canon = strip_windows_verbatim_prefix(
                target
                    .canonicalize()
                    .map_err(|e| format!("文件路径解析失败: {e}"))?,
            );
            if !canon.starts_with(&ws_dir) {
                return Err("文件路径超出工作区范围".to_string());
            }
            return Ok(canon);
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
            let parent_canon = strip_windows_verbatim_prefix(
                parent
                    .canonicalize()
                    .map_err(|e| format!("父目录解析失败: {e}"))?,
            );
            if !parent_canon.starts_with(&ws_dir) {
                return Err("目标路径超出工作区范围".to_string());
            }
        }
        Ok(target)
    }

    /// 初始化题目/比赛题工作区；若目录为空，导入一次性旧草稿或写入语言骨架。
    pub fn init_workspace(
        &self,
        workspace_id: &str,
        lang_code: &str,
        starter_code: &str,
        legacy_draft: Option<&str>,
    ) -> Result<WorkspaceInitResponse, String> {
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        fs::create_dir_all(ws_dir.join(".hgoj")).map_err(|e| format!("初始化 .hgoj 失败: {e}"))?;

        let main_name = default_main_file(lang_code);
        let existing = self.list_files(workspace_id, Some(main_name))?;
        let mut migrated = false;

        if existing.is_empty() {
            let content = if let Some(draft) = legacy_draft.filter(|s| !s.trim().is_empty()) {
                migrated = true;
                draft
            } else {
                starter_code
            };
            self.write_file(workspace_id, main_name, content)?;
        } else if !ws_dir.join(main_name).exists() {
            self.write_file(workspace_id, main_name, starter_code)?;
        }

        let files = self.list_files(workspace_id, Some(main_name))?;
        Ok(WorkspaceInitResponse {
            workspace_id: workspace_id.to_string(),
            root_dir: ws_dir.display().to_string(),
            main_file: main_name.to_string(),
            files,
            migrated_from_legacy: migrated,
        })
    }

    pub fn list_files(
        &self,
        workspace_id: &str,
        main_file: Option<&str>,
    ) -> Result<Vec<WorkspaceFileEntry>, String> {
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        let mut items = Vec::new();
        for entry in walkdir::WalkDir::new(&ws_dir)
            .min_depth(1)
            .max_depth(3)
            .into_iter()
            .filter_entry(|e| !is_hidden_meta(e.file_name().to_str().unwrap_or("")))
        {
            let Ok(entry) = entry else {
                continue;
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(&ws_dir) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let name = entry.file_name().to_string_lossy().to_string();
            items.push(WorkspaceFileEntry {
                is_main: main_file == Some(rel_str.as_str()),
                name,
                path: rel_str,
                size,
            });
        }
        items.sort_by(|a, b| b.is_main.cmp(&a.is_main).then(a.path.cmp(&b.path)));
        Ok(items)
    }

    pub fn read_file(&self, workspace_id: &str, rel_path: &str) -> Result<String, String> {
        let target = self.resolve_file_path(workspace_id, rel_path)?;
        fs::read_to_string(&target).map_err(|e| format!("读取文件失败: {e}"))
    }

    /// 原子写入工作区文件（临时文件 + rename）。
    pub fn write_file(
        &self,
        workspace_id: &str,
        rel_path: &str,
        content: &str,
    ) -> Result<(), String> {
        let target = self.resolve_file_path(workspace_id, rel_path)?;
        let tmp = target.with_extension(format!("hgoj-tmp-{}", rand::random::<u32>()));
        fs::write(&tmp, content).map_err(|e| format!("写入临时文件失败: {e}"))?;
        fs::rename(&tmp, &target).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("保存文件失败: {e}")
        })
    }

    pub fn rename_file(
        &self,
        workspace_id: &str,
        old_path: &str,
        new_path: &str,
    ) -> Result<(), String> {
        let src = self.resolve_file_path(workspace_id, old_path)?;
        let dst = self.resolve_file_path(workspace_id, new_path)?;
        if !src.exists() {
            return Err("原文件不存在".to_string());
        }
        if dst.exists() {
            return Err("目标文件名已存在".to_string());
        }
        fs::rename(&src, &dst).map_err(|e| format!("重命名失败: {e}"))
    }

    pub fn delete_file(&self, workspace_id: &str, rel_path: &str) -> Result<(), String> {
        let target = self.resolve_file_path(workspace_id, rel_path)?;
        if !target.exists() {
            return Ok(());
        }
        // 先移入工作区 `.hgoj/trash/` 做安全可恢复删除
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        let trash_dir = ws_dir.join(".hgoj").join("trash");
        fs::create_dir_all(&trash_dir).map_err(|e| format!("创建回收目录失败: {e}"))?;
        let fname = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("deleted");
        let archived = trash_dir.join(format!("{}-{fname}", chrono::Utc::now().timestamp()));
        fs::rename(&target, &archived).map_err(|e| format!("删除文件失败: {e}"))
    }

    /// 为 clangd 生成对齐判题机标准（C11 / C++17 + `-DONLINE_JUDGE`）的 `compile_commands.json`。
    pub fn write_compile_commands(
        &self,
        workspace_id: &str,
        lang_code: &str,
        main_file: &str,
        compiler_path: &Path,
        sdk_root: Option<&Path>,
    ) -> Result<PathBuf, String> {
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        let src_path = self.resolve_file_path(workspace_id, main_file)?;

        let mut args = vec![compiler_path.display().to_string()];
        if lang_code == "c" {
            args.extend(["-std=c11".to_string(), "-Wall".to_string()]);
        } else {
            args.extend(["-std=c++17".to_string(), "-Wall".to_string()]);
        }
        args.push("-DONLINE_JUDGE".to_string());
        if let Some(sdk) = sdk_root {
            args.push("-isysroot".to_string());
            args.push(sdk.display().to_string());
        }
        args.push(src_path.display().to_string());

        let db = serde_json::json!([{
            "directory": ws_dir.display().to_string(),
            "file": src_path.display().to_string(),
            "arguments": args
        }]);
        let out_path = ws_dir.join("compile_commands.json");
        fs::write(&out_path, serde_json::to_string_pretty(&db).unwrap())
            .map_err(|e| format!("写入 compile_commands.json 失败: {e}"))?;
        Ok(out_path)
    }

    /// 为 `rust-analyzer` 生成最小 `rust-project.json`（edition 2021 + sysroot 源码），避免单文件模式丢失 std 补全。
    pub fn write_rust_project_json(
        &self,
        workspace_id: &str,
        main_file: &str,
        sysroot_src: Option<&Path>,
    ) -> Result<PathBuf, String> {
        let ws_dir = self.resolve_workspace_dir(workspace_id)?;
        let src_path = self.resolve_file_path(workspace_id, main_file)?;

        let mut obj = serde_json::Map::new();
        if let Some(sys) = sysroot_src {
            obj.insert(
                "sysroot_src".to_string(),
                serde_json::Value::String(sys.display().to_string()),
            );
        }
        obj.insert(
            "crates".to_string(),
            serde_json::json!([{
                "root_module": src_path.display().to_string(),
                "edition": "2021",
                "deps": []
            }]),
        );

        let out_path = ws_dir.join("rust-project.json");
        fs::write(
            &out_path,
            serde_json::to_string_pretty(&serde_json::Value::Object(obj)).unwrap(),
        )
        .map_err(|e| format!("写入 rust-project.json 失败: {e}"))?;
        Ok(out_path)
    }
}

pub fn default_main_file(lang_code: &str) -> &'static str {
    match lang_code {
        "c" => "main.c",
        "cpp" => "main.cpp",
        "python" => "main.py",
        "java" => "Main.java",
        "go" => "main.go",
        "rust" => "main.rs",
        _ => "main.cpp",
    }
}

/// 检测 C/C++ 代码中的本地相对 `#include "..."`（提交前预警用）。
pub fn detect_local_includes(lang_code: &str, source: &str) -> Vec<String> {
    if !matches!(lang_code, "c" | "cpp") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#include") {
            let rest = rest.trim();
            if let Some(inner) = rest.strip_prefix('"')
                && let Some(end) = inner.find('"')
            {
                let header = inner[..end].trim();
                if !header.is_empty() && !found.iter().any(|h| h == header) {
                    found.push(header.to_string());
                }
            }
        }
    }
    found
}

pub fn validate_workspace_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 80
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("工作区标识格式非法".to_string());
    }
    Ok(())
}

pub fn validate_relative_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') {
        return Err("文件路径非法".to_string());
    }
    let path = Path::new(trimmed);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => {
                let s = part
                    .to_str()
                    .ok_or_else(|| "文件名含非法编码".to_string())?;
                if s == ".hgoj" {
                    return Err("不允许直接操作内部元数据目录".to_string());
                }
                clean.push(s);
            }
            _ => return Err("不允许使用绝对路径或路径穿越字符".to_string()),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err("文件路径不能为空".to_string());
    }
    Ok(clean)
}

/// 剥离 Windows `Path::canonicalize()` 产生的扩展长度前缀（`\\?\C:\...` / `\\?\UNC\...`），
/// 避免 MinGW GCC (`cc1.exe`)、javac、go、clangd、explorer 等外部工具因 verbatim 路径报错。
pub fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    let Some(s) = path.to_str() else {
        return path;
    };
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

fn is_hidden_meta(name: &str) -> bool {
    name.starts_with('.') || name == "compile_commands.json" || name == "rust-project.json"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_blocks_path_traversal_and_supports_atomic_crud() {
        let base = std::env::temp_dir().join(format!("hgoj-ws-test-{}", rand::random::<u64>()));
        let mgr = WorkspaceManager::from_base_dir(base.clone());

        let init = mgr
            .init_workspace("p-1", "cpp", "int main(){}", Some("// old draft"))
            .unwrap();
        assert!(init.migrated_from_legacy);
        assert_eq!(init.main_file, "main.cpp");
        assert_eq!(mgr.read_file("p-1", "main.cpp").unwrap(), "// old draft");

        assert!(mgr.read_file("p-1", "../escape.txt").is_err());
        assert!(mgr.read_file("p-1", "/etc/passwd").is_err());
        assert!(mgr.read_file("../evil", "main.cpp").is_err());
        assert!(mgr.write_file("p-1", ".hgoj/meta.json", "{}").is_err());

        mgr.write_file("p-1", "notes.md", "# notes").unwrap();
        mgr.rename_file("p-1", "notes.md", "plan.md").unwrap();
        assert_eq!(mgr.read_file("p-1", "plan.md").unwrap(), "# notes");
        mgr.delete_file("p-1", "plan.md").unwrap();
        assert!(mgr.read_file("p-1", "plan.md").is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn detect_local_includes_finds_quoted_headers_only() {
        let src = "#include <bits/stdc++.h>\n#include \"helper.h\"\n#include \"utils/math.hpp\"\n";
        assert_eq!(
            detect_local_includes("cpp", src),
            vec!["helper.h", "utils/math.hpp"]
        );
        assert!(detect_local_includes("python", src).is_empty());
    }

    #[test]
    fn strip_windows_verbatim_prefix_handles_drive_and_unc_paths() {
        assert_eq!(
            strip_windows_verbatim_prefix(PathBuf::from(r"\\?\C:\Users\demo\main.c")),
            PathBuf::from(r"C:\Users\demo\main.c")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(PathBuf::from(r"\\?\UNC\server\share\main.c")),
            PathBuf::from(r"\\server\share\main.c")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(PathBuf::from("/tmp/hgoj/main.c")),
            PathBuf::from("/tmp/hgoj/main.c")
        );
    }
}
