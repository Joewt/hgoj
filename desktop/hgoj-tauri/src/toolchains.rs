//! 工具链管理、惰性 sha256 校验、macOS Xcode CLT 检测与按包增量更新。
//!
//! 覆盖 HGOJ 全部 6 种判题语言（C / C++ / Python / Java / Go / Rust），打包为 5 套工具链包：
//! - `gcc`（C + C++，三平台统一 GCC 14 + clangd + clang-format；Win/Linux 含 gdb）
//! - `python`（CPython 3.13 + pylsp + ruff + debugpy）
//! - `java`（Temurin JDK 21 + jdtls + java-debug）
//! - `go`（Go 1.24 + gopls + dlv）
//! - `rust`（rustc 1.85 + cargo + rust-std + rust-src + rustfmt + rust-analyzer）

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::settings::app_config_dir;

pub const DEFAULT_TOOLCHAINS_BASE_URL: &str = "https://downloads.hgoj.ac/desktop/toolchains";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolchainManifest {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub packs: HashMap<String, PackManifest>,
}

fn default_schema() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackManifest {
    pub version: String,
    pub judge_version: String,
    #[serde(default)]
    pub install_mode: String,
    #[serde(default)]
    pub estimated_size_mb: u32,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub entries: HashMap<String, String>,
    #[serde(default)]
    pub checksums: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackStatus {
    pub pack: String,
    pub languages: Vec<String>,
    pub install_mode: String,
    pub estimated_size_mb: u32,
    pub can_uninstall: bool,
    pub available: bool,
    pub integrity_ok: bool,
    pub source: String,
    pub local_version: Option<String>,
    pub judge_version: String,
    pub version_mismatch: bool,
    pub compiler_path: Option<String>,
    pub lsp_path: Option<String>,
    pub dap_path: Option<String>,
    pub formatter_path: Option<String>,
    pub license: String,
    pub source_url: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CltStatus {
    pub required: bool,
    pub installed: bool,
    pub sdk_path: Option<String>,
    pub lldb_dap_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolchainOverview {
    pub arch: String,
    pub bundled_root: String,
    pub writable_root: String,
    pub env_override: Option<String>,
    pub clt: CltStatus,
    pub packs: Vec<PackStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePackArchive {
    pub version: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteToolchainManifest {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub packs: HashMap<String, RemotePackArchive>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolchainUpdateItem {
    pub pack: String,
    pub current_version: Option<String>,
    pub available_version: String,
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub needs_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolchainUpdateCheckResult {
    pub ok: bool,
    pub manifest_url: String,
    pub items: Vec<ToolchainUpdateItem>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedToolPaths {
    pub pack: String,
    pub compiler: Option<PathBuf>,
    pub runner: Option<PathBuf>,
    pub lsp: Option<PathBuf>,
    pub dap: Option<PathBuf>,
    pub formatter: Option<PathBuf>,
    pub bin_dirs: Vec<PathBuf>,
    pub sdk_root: Option<PathBuf>,
    pub integrity_ok: bool,
    pub error: Option<String>,
}

pub struct ToolchainManager {
    bundled_root: PathBuf,
    writable_root: PathBuf,
    env_override: Option<PathBuf>,
}

impl ToolchainManager {
    pub fn new(bundled_root: PathBuf) -> Self {
        let env_override = std::env::var("HGOJ_TOOLCHAIN_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let writable_root = app_config_dir().join("toolchains");
        Self {
            bundled_root,
            writable_root,
            env_override,
        }
    }

    pub fn from_roots(
        bundled_root: PathBuf,
        writable_root: PathBuf,
        env_override: Option<PathBuf>,
    ) -> Self {
        Self {
            bundled_root,
            writable_root,
            env_override,
        }
    }

    pub fn bundled_root(&self) -> &Path {
        &self.bundled_root
    }

    pub fn writable_root(&self) -> &Path {
        &self.writable_root
    }

    /// 按查找优先级返回生效工具链根目录：`HGOJ_TOOLCHAIN_DIR` → `<app_data>/toolchains` → 安装包内置目录。
    fn candidate_roots_for_pack(&self, pack: &str) -> Vec<(&'static str, PathBuf)> {
        let mut roots = Vec::new();
        if let Some(ref dir) = self.env_override {
            roots.push(("env", dir.clone()));
        }
        let updated = self.writable_root.join(pack).join("current");
        if updated.exists() {
            roots.push(("updated", updated));
        }
        if self.bundled_root.exists() {
            roots.push(("bundled", self.bundled_root.clone()));
        }
        roots
    }

    /// 惰性校验单个语言包 manifest 中的关键文件 sha256。
    pub fn verify_pack_integrity(
        &self,
        root: &Path,
        pack: &str,
    ) -> Result<Option<PackManifest>, String> {
        let manifest_path = root.join("manifest.json");
        if !manifest_path.exists() {
            return Ok(None);
        }
        let raw =
            fs::read_to_string(&manifest_path).map_err(|e| format!("读取工具链清单失败: {e}"))?;
        let manifest: ToolchainManifest =
            serde_json::from_str(&raw).map_err(|e| format!("工具链清单格式错误: {e}"))?;
        let Some(pack_manifest) = manifest.packs.get(pack).cloned() else {
            return Ok(None);
        };

        for (rel_path, expected_hex) in &pack_manifest.checksums {
            let full = root.join(rel_path);
            if !full.exists() {
                return Err(format!("工具链文件缺失: {rel_path}"));
            }
            let actual = sha256_file(&full)?;
            if !actual.eq_ignore_ascii_case(expected_hex) {
                return Err(format!("工具链文件校验失败: {rel_path}"));
            }
        }
        Ok(Some(pack_manifest))
    }

    /// 将损坏的可写语言包从安装包只读副本恢复。
    pub fn repair_pack(&self, pack: &str) -> Result<String, String> {
        let src = self.bundled_root.join(pack);
        if !src.exists() {
            return Err(format!(
                "安装包内未找到 {pack} 工具链副本，请重新安装或联网修复"
            ));
        }
        let dst = self.writable_root.join(pack).join("current");
        if dst.exists() {
            fs::remove_dir_all(&dst).map_err(|e| format!("清理损坏目录失败: {e}"))?;
        }
        copy_dir_recursive(&src, &dst)?;
        Ok(format!("已恢复 {pack} 工具链副本"))
    }

    /// 检测 macOS Xcode Command Line Tools（提供合法系统 SDK、`ld` 与 `lldb-dap`）。
    pub fn detect_clt(&self) -> CltStatus {
        #[cfg(target_os = "macos")]
        {
            let sdk_path = Command::new("xcrun")
                .arg("--show-sdk-path")
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty());

            let clt_lldb = PathBuf::from("/Library/Developer/CommandLineTools/usr/bin/lldb-dap");
            let lldb_dap_path = if clt_lldb.exists() {
                Some(clt_lldb.display().to_string())
            } else {
                which_in_path("lldb-dap").map(|p| p.display().to_string())
            };

            CltStatus {
                required: true,
                installed: sdk_path.is_some(),
                sdk_path,
                lldb_dap_path,
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            CltStatus {
                required: false,
                installed: true,
                sdk_path: None,
                lldb_dap_path: None,
            }
        }
    }

    /// 触发系统引导安装 Xcode Command Line Tools（仅 macOS）。
    pub fn trigger_clt_install(&self) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            Command::new("xcode-select")
                .arg("--install")
                .spawn()
                .map_err(|e| format!("无法拉起 xcode-select --install: {e}"))?;
            Ok("已弹出 macOS Command Line Tools 安装向导，请按系统提示完成后重试".to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok("当前平台无需安装 Xcode Command Line Tools".to_string())
        }
    }

    /// 解析指定判题语言（`c` / `cpp` / `python` / `java` / `go` / `rust`）的编译器、LSP、DAP、格式化器路径。
    pub fn resolve_language(&self, lang_code: &str) -> ResolvedToolPaths {
        let pack = pack_for_language(lang_code);
        let clt = self.detect_clt();
        let sdk_root = clt.sdk_path.as_deref().map(PathBuf::from);

        let mut integrity_ok = true;
        let mut integrity_err: Option<String> = None;
        let mut manifest_entries: HashMap<String, PathBuf> = HashMap::new();
        let mut bin_dirs = Vec::new();

        for (_, root) in self.candidate_roots_for_pack(pack) {
            match self.verify_pack_integrity(&root, pack) {
                Ok(Some(pm)) => {
                    for (k, rel) in pm.entries {
                        let p = root.join(&rel);
                        if p.exists() {
                            if let Some(parent) = p.parent()
                                && !bin_dirs.contains(&parent.to_path_buf())
                            {
                                bin_dirs.push(parent.to_path_buf());
                            }
                            manifest_entries.insert(k, p);
                        }
                    }
                    break;
                }
                Ok(None) => {
                    let pack_bin = root.join(pack).join("bin");
                    if pack_bin.exists() {
                        bin_dirs.push(pack_bin);
                    }
                }
                Err(err) => {
                    integrity_ok = false;
                    integrity_err = Some(err);
                    break;
                }
            }
        }

        let pick = |key: &str, fallbacks: &[&str]| -> Option<PathBuf> {
            if let Some(p) = manifest_entries.get(key) {
                return Some(p.clone());
            }
            for &bin in fallbacks {
                for dir in &bin_dirs {
                    let cand = dir.join(exe_name(bin));
                    if cand.exists() {
                        return Some(cand);
                    }
                }
                if let Some(sys) = which_in_path(bin)
                    && is_usable_system_binary(bin, &sys)
                {
                    return Some(sys);
                }
            }
            None
        };

        let (compiler, runner, lsp, dap, formatter) = match lang_code {
            "c" => (
                pick("gcc", &["gcc-14", "gcc"]),
                None,
                pick("clangd", &["clangd"]),
                resolve_native_dap(&pick, &clt),
                pick("clang-format", &["clang-format"]),
            ),
            "cpp" => (
                pick("g++", &["g++-14", "g++"]),
                None,
                pick("clangd", &["clangd"]),
                resolve_native_dap(&pick, &clt),
                pick("clang-format", &["clang-format"]),
            ),
            "python" => (
                pick("python3", &["python3", "python"]),
                pick("python3", &["python3", "python"]),
                pick("pylsp", &["pylsp"]),
                pick("debugpy", &["debugpy", "python3", "python"]),
                pick("ruff", &["ruff"]),
            ),
            "java" => (
                pick("javac", &["javac"]),
                pick("java", &["java"]),
                pick("jdtls", &["jdtls"]),
                pick("java-debug", &["jdtls"]),
                pick("jdtls", &["jdtls"]),
            ),
            "go" => (
                pick("go", &["go"]),
                pick("go", &["go"]),
                pick("gopls", &["gopls"]),
                pick("dlv", &["dlv"]),
                pick("gofmt", &["gofmt"]),
            ),
            "rust" => (
                pick("rustc", &["rustc"]),
                None,
                pick("rust-analyzer", &["rust-analyzer"]),
                resolve_native_dap(&pick, &clt),
                pick("rustfmt", &["rustfmt"]),
            ),
            _ => (None, None, None, None, None),
        };

        ResolvedToolPaths {
            pack: pack.to_string(),
            compiler,
            runner,
            lsp,
            dap,
            formatter,
            bin_dirs,
            sdk_root,
            integrity_ok,
            error: integrity_err,
        }
    }

    /// 收集全部 5 套工具链包的运行状态、安装模式（默认内置 C/C++，其余按需下载）、版本与许可信息。
    pub fn overview(&self) -> ToolchainOverview {
        let clt = self.detect_clt();
        struct PackSpec {
            pack: &'static str,
            langs: &'static [&'static str],
            install_mode: &'static str,
            estimated_size_mb: u32,
            judge_ver: &'static str,
            license: &'static str,
            source_url: &'static str,
        }

        const SPECS: &[PackSpec] = &[
            PackSpec {
                pack: "gcc",
                langs: &["c", "cpp"],
                install_mode: "bundled",
                estimated_size_mb: 220,
                judge_ver: "14.2.0",
                license: "GPL-3.0-or-later WITH GCC-exception-3.1",
                source_url: "https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/",
            },
            PackSpec {
                pack: "python",
                langs: &["python"],
                install_mode: "on_demand",
                estimated_size_mb: 65,
                judge_ver: "3.13.5",
                license: "PSF-2.0 / MIT (ruff, debugpy)",
                source_url: "https://www.python.org/downloads/source/",
            },
            PackSpec {
                pack: "java",
                langs: &["java"],
                install_mode: "on_demand",
                estimated_size_mb: 165,
                judge_ver: "21.0.x",
                license: "GPL-2.0-only WITH Classpath-exception-2.0 / EPL-2.0",
                source_url: "https://adoptium.net/",
            },
            PackSpec {
                pack: "go",
                langs: &["go"],
                install_mode: "on_demand",
                estimated_size_mb: 95,
                judge_ver: "1.24.4",
                license: "BSD-3-Clause / MIT (Delve)",
                source_url: "https://go.dev/dl/",
            },
            PackSpec {
                pack: "rust",
                langs: &["rust"],
                install_mode: "on_demand",
                estimated_size_mb: 240,
                judge_ver: "1.85.1",
                license: "MIT OR Apache-2.0",
                source_url: "https://www.rust-lang.org/",
            },
        ];

        let mut packs = Vec::new();
        for spec in SPECS {
            let PackSpec {
                pack,
                langs,
                install_mode,
                estimated_size_mb,
                judge_ver,
                license,
                source_url,
            } = *spec;
            let primary_lang = langs.last().copied().unwrap_or(pack);
            let resolved = self.resolve_language(primary_lang);
            let local_version = resolved
                .compiler
                .as_deref()
                .and_then(|p| probe_version_line(pack, p));
            let version_mismatch = local_version
                .as_deref()
                .is_some_and(|v| !major_matches(v, judge_ver));
            let downloaded_dir = self.writable_root.join(pack).join("current");
            let has_downloaded = downloaded_dir.exists();
            let source = if self
                .env_override
                .as_ref()
                .is_some_and(|d| d.join(pack).exists())
                && !resolved.bin_dirs.is_empty()
            {
                "env".to_string()
            } else if has_downloaded && !resolved.bin_dirs.is_empty() {
                "downloaded".to_string()
            } else if !resolved.bin_dirs.is_empty() {
                "bundled".to_string()
            } else if resolved.compiler.is_some() {
                "system".to_string()
            } else {
                "missing".to_string()
            };

            packs.push(PackStatus {
                pack: pack.to_string(),
                languages: langs.iter().map(|s| (*s).to_string()).collect(),
                install_mode: install_mode.to_string(),
                estimated_size_mb,
                can_uninstall: install_mode == "on_demand" && has_downloaded,
                available: resolved.compiler.is_some() && resolved.integrity_ok,
                integrity_ok: resolved.integrity_ok,
                source,
                local_version,
                judge_version: judge_ver.to_string(),
                version_mismatch,
                compiler_path: resolved.compiler.map(|p| p.display().to_string()),
                lsp_path: resolved.lsp.map(|p| p.display().to_string()),
                dap_path: resolved.dap.map(|p| p.display().to_string()),
                formatter_path: resolved.formatter.map(|p| p.display().to_string()),
                license: license.to_string(),
                source_url: source_url.to_string(),
                message: resolved.error,
            });
        }

        ToolchainOverview {
            arch: current_toolchain_arch().to_string(),
            bundled_root: self.bundled_root.display().to_string(),
            writable_root: self.writable_root.display().to_string(),
            env_override: self.env_override.as_ref().map(|p| p.display().to_string()),
            clt,
            packs,
        }
    }

    /// 按需一键下载并安装指定语言工具链包（从 `toolchains-<arch>.json` 解析地址与 SHA-256 并原子替换）。
    pub async fn install_pack_on_demand(
        &self,
        pack: &str,
        manifest_url: &str,
    ) -> Result<String, String> {
        if !matches!(pack, "gcc" | "python" | "java" | "go" | "rust") {
            return Err(format!("不支持的工具链包名称: {pack}"));
        }
        let raw_json = fetch_text_or_file(manifest_url)
            .await
            .map_err(|e| format!("拉取工具链清单失败（{manifest_url}）: {e}"))?;
        let remote: RemoteToolchainManifest = serde_json::from_str(&raw_json)
            .map_err(|e| format!("解析 toolchains.json 失败: {e}"))?;
        let Some(entry) = remote.packs.get(pack) else {
            return Err(format!(
                "当前清单（{manifest_url}）中未提供 {pack} 工具链包的下载地址"
            ));
        };
        self.install_pack_from_archive(pack, &entry.url, &entry.sha256)
            .await
    }

    /// 卸载已按需下载的语言包以释放磁盘空间（默认内置的 `gcc` C/C++ 包不允许卸载）。
    pub fn uninstall_pack(&self, pack: &str) -> Result<String, String> {
        if pack == "gcc" {
            return Err("C/C++（gcc）为默认内置核心工具链，不支持卸载".to_string());
        }
        if !matches!(pack, "python" | "java" | "go" | "rust") {
            return Err(format!("不支持的工具链包名称: {pack}"));
        }
        let pack_root = self.writable_root.join(pack);
        if !pack_root.exists() {
            return Err(format!("未找到已下载的 {pack} 按需工具链包"));
        }
        fs::remove_dir_all(&pack_root).map_err(|e| format!("卸载 {pack} 工具链包失败: {e}"))?;
        Ok(format!("已卸载 {pack} 按需工具链包并释放磁盘空间"))
    }

    /// 构造默认 `toolchains.json` 清单地址（支持按平台架构分流与自定义地址覆盖）。
    pub fn default_manifest_url(custom: Option<&str>) -> String {
        if let Some(url) = custom.map(str::trim).filter(|s| !s.is_empty()) {
            return url.to_string();
        }
        if let Ok(env_url) = std::env::var("HGOJ_TOOLCHAINS_MANIFEST_URL") {
            let trimmed = env_url.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        format!(
            "{DEFAULT_TOOLCHAINS_BASE_URL}/toolchains-{}.json",
            current_toolchain_arch()
        )
    }

    /// 检查 `toolchains.json` 解耦更新清单，逐包对比本地与远端版本（支持 `https://`、`http://` 及离线 `file://` 镜像）。
    pub async fn check_remote_updates(&self, manifest_url: &str) -> ToolchainUpdateCheckResult {
        let raw_json = match fetch_text_or_file(manifest_url).await {
            Ok(text) => text,
            Err(err) => {
                return ToolchainUpdateCheckResult {
                    ok: false,
                    manifest_url: manifest_url.to_string(),
                    items: Vec::new(),
                    message: format!("拉取工具链更新清单失败: {err}"),
                };
            }
        };

        let remote: RemoteToolchainManifest = match serde_json::from_str(&raw_json) {
            Ok(parsed) => parsed,
            Err(err) => {
                return ToolchainUpdateCheckResult {
                    ok: false,
                    manifest_url: manifest_url.to_string(),
                    items: Vec::new(),
                    message: format!("解析 toolchains.json 失败: {err}"),
                };
            }
        };

        let local = self.overview();
        let mut items = Vec::new();
        for pack in ["gcc", "python", "java", "go", "rust"] {
            let Some(remote_pack) = remote.packs.get(pack) else {
                continue;
            };
            let current = local.packs.iter().find(|p| p.pack == pack);
            let current_version = current.and_then(|p| p.local_version.clone());
            let needs_update = match current {
                None => true,
                Some(c) if !c.available || !c.integrity_ok => true,
                Some(c) => !c
                    .local_version
                    .as_deref()
                    .is_some_and(|v| v.contains(&remote_pack.version)),
            };
            items.push(ToolchainUpdateItem {
                pack: pack.to_string(),
                current_version,
                available_version: remote_pack.version.clone(),
                url: remote_pack.url.clone(),
                sha256: remote_pack.sha256.clone(),
                size_bytes: remote_pack.size_bytes,
                needs_update,
            });
        }

        let pending = items.iter().filter(|i| i.needs_update).count();
        let message = if pending > 0 {
            format!("检测到 {pending} 个可更新/待修复的工具链包")
        } else {
            "全部本地工具链包均为最新".to_string()
        };

        ToolchainUpdateCheckResult {
            ok: true,
            manifest_url: manifest_url.to_string(),
            items,
            message,
        }
    }

    /// 按语言包下载（或读取 `file://` 离线镜像）归档、严格校验 SHA-256、解压暂存并原子替换 `current`。
    pub async fn install_pack_from_archive(
        &self,
        pack: &str,
        archive_url: &str,
        expected_sha256: &str,
    ) -> Result<String, String> {
        if !matches!(pack, "gcc" | "python" | "java" | "go" | "rust") {
            return Err(format!("不支持的工具链包名称: {pack}"));
        }
        let expected_hex = expected_sha256.trim().to_ascii_lowercase();
        if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("工具链包 SHA-256 校验值格式无效".to_string());
        }

        let pack_root = self.writable_root.join(pack);
        let dl_dir = self.writable_root.join(".downloads");
        fs::create_dir_all(&pack_root).map_err(|e| format!("创建工具链目录失败: {e}"))?;
        fs::create_dir_all(&dl_dir).map_err(|e| format!("创建下载暂存目录失败: {e}"))?;

        let nonce = rand::random::<u64>();
        let archive_path = dl_dir.join(format!("{pack}-{nonce}.archive"));
        let actual_hex = download_and_hash(archive_url, &archive_path).await?;
        if actual_hex != expected_hex {
            let _ = fs::remove_file(&archive_path);
            return Err(format!(
                "工具链包 {pack} SHA-256 校验不匹配（期望 {expected_hex}，实际 {actual_hex}）"
            ));
        }

        let staging_dir = pack_root.join(format!(".staging-{nonce}"));
        fs::create_dir_all(&staging_dir).map_err(|e| format!("创建解压暂存目录失败: {e}"))?;
        let extract_status = Command::new("tar")
            .arg("-xf")
            .arg(&archive_path)
            .arg("-C")
            .arg(&staging_dir)
            .output();
        let _ = fs::remove_file(&archive_path);

        match extract_status {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let _ = fs::remove_dir_all(&staging_dir);
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!("解压 {pack} 工具链包失败: {stderr}"));
            }
            Err(err) => {
                let _ = fs::remove_dir_all(&staging_dir);
                return Err(format!("无法调用 tar 解压工具链包: {err}"));
            }
        }

        // 若归档携带 manifest.json，在切换前强制执行完整性校验
        if let Err(err) = self.verify_pack_integrity(&staging_dir, pack) {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!("解压后的 {pack} 工具链完整性校验失败: {err}"));
        }

        let current_dir = pack_root.join("current");
        let backup_dir = pack_root.join(format!(".backup-{nonce}"));
        let had_current = current_dir.exists();
        if had_current {
            fs::rename(&current_dir, &backup_dir).map_err(|e| {
                let _ = fs::remove_dir_all(&staging_dir);
                format!("备份旧工具链目录失败: {e}")
            })?;
        }

        if let Err(err) = fs::rename(&staging_dir, &current_dir) {
            if had_current {
                let _ = fs::rename(&backup_dir, &current_dir);
            }
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!("原子切换 {pack} 工具链目录失败: {err}"));
        }

        if had_current {
            let _ = fs::remove_dir_all(&backup_dir);
        }
        Ok(format!("已校验并原子更新 {pack} 工具链包"))
    }

    /// 汇总所有内置工具链的 bin 目录，注入到内置终端 PATH 前部。
    pub fn all_bin_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for lang in ["cpp", "python", "java", "go", "rust"] {
            for d in self.resolve_language(lang).bin_dirs {
                if !dirs.contains(&d) {
                    dirs.push(d);
                }
            }
        }
        dirs
    }
}

pub fn current_toolchain_arch() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "darwin-aarch64",
        ("macos", _) => "darwin-x64",
        ("windows", _) => "win-x64",
        _ => "linux-x64",
    }
}

async fn fetch_text_or_file(raw_url: &str) -> Result<String, String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|_| "清单地址格式无效".to_string())?;
    if parsed.scheme() == "file" {
        let path = parsed
            .to_file_path()
            .map_err(|_| "无效的本地文件清单路径".to_string())?;
        return fs::read_to_string(path).map_err(|e| format!("读取本地清单失败: {e}"));
    }
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("清单地址仅支持 http / https / file 协议".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;
    let resp = client
        .get(parsed)
        .send()
        .await
        .map_err(|e| format!("网络请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("远端返回 HTTP {}", resp.status()));
    }
    resp.text()
        .await
        .map_err(|e| format!("读取响应体失败: {e}"))
}

async fn download_and_hash(raw_url: &str, dest: &Path) -> Result<String, String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|_| "下载地址格式无效".to_string())?;
    if parsed.scheme() == "file" {
        let src = parsed
            .to_file_path()
            .map_err(|_| "无效的本地归档文件路径".to_string())?;
        fs::copy(&src, dest).map_err(|e| format!("复制本地工具链归档失败: {e}"))?;
        return sha256_file(dest);
    }
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("下载地址仅支持 http / https / file 协议".to_string());
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("创建下载客户端失败: {e}"))?;
    let resp = client
        .get(parsed)
        .send()
        .await
        .map_err(|e| format!("下载工具链包失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载服务器返回 HTTP {}", resp.status()));
    }
    let mut file = fs::File::create(dest).map_err(|e| format!("创建暂存文件失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("下载流中断: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("写入暂存文件失败: {e}"))?;
        hasher.update(&bytes);
    }
    file.flush().map_err(|e| format!("刷新暂存文件失败: {e}"))?;
    Ok(hex::encode(hasher.finalize()))
}

pub fn pack_for_language(lang_code: &str) -> &'static str {
    match lang_code {
        "c" | "cpp" => "gcc",
        "python" => "python",
        "java" => "java",
        "go" => "go",
        "rust" => "rust",
        _ => "gcc",
    }
}

fn resolve_native_dap<F>(pick: &F, clt: &CltStatus) -> Option<PathBuf>
where
    F: Fn(&str, &[&str]) -> Option<PathBuf>,
{
    #[cfg(target_os = "macos")]
    {
        if let Some(ref p) = clt.lldb_dap_path {
            return Some(PathBuf::from(p));
        }
        pick("lldb-dap", &["lldb-dap"])
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = clt;
        pick("gdb", &["gdb"])
    }
}

fn exe_name(base: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        if base.ends_with(".exe") {
            base.to_string()
        } else {
            format!("{base}.exe")
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        base.to_string()
    }
}

fn is_usable_system_binary(bin: &str, path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        if matches!(bin, "java" | "javac")
            && (path == Path::new("/usr/bin/java") || path == Path::new("/usr/bin/javac"))
        {
            return Command::new(path)
                .arg("-version")
                .output()
                .is_ok_and(|o| o.status.success());
        }
    }
    let _ = (bin, path);
    true
}

pub fn which_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let name = exe_name(bin);
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取文件失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for entry in walkdir::WalkDir::new(src) {
        let entry = entry.map_err(|e| format!("遍历目录失败: {e}"))?;
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| format!("路径计算失败: {e}"))?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| format!("创建子目录失败: {e}"))?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建父目录失败: {e}"))?;
            }
            fs::copy(entry.path(), &target).map_err(|e| format!("复制文件失败: {e}"))?;
        }
    }
    Ok(())
}

fn probe_version_line(pack: &str, bin: &Path) -> Option<String> {
    let arg = match pack {
        "go" => "version",
        "java" => "-version",
        _ => "--version",
    };
    let output = Command::new(bin).arg(arg).output().ok()?;
    let text = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).to_string()
    };
    text.lines().next().map(|s| s.trim().to_string())
}

fn major_matches(local_line: &str, judge_ver: &str) -> bool {
    let major = judge_ver.split('.').next().unwrap_or("");
    !major.is_empty() && local_line.contains(major)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_integrity_passes_and_detects_tampering() {
        let root = std::env::temp_dir().join(format!("hgoj-tc-test-{}", rand::random::<u64>()));
        let bin_dir = root.join("gcc/bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let fake_gpp = bin_dir.join("g++");
        fs::write(&fake_gpp, b"fake-g++-binary").unwrap();
        let digest = sha256_file(&fake_gpp).unwrap();

        let manifest = serde_json::json!({
            "schema": 1,
            "arch": "test",
            "packs": {
                "gcc": {
                    "version": "14.2.0",
                    "judge_version": "14.2.0",
                    "entries": { "g++": "gcc/bin/g++" },
                    "checksums": { "gcc/bin/g++": digest }
                }
            }
        });
        fs::write(root.join("manifest.json"), manifest.to_string()).unwrap();

        let mgr = ToolchainManager::from_roots(root.clone(), root.join("writable"), None);
        assert!(mgr.verify_pack_integrity(&root, "gcc").unwrap().is_some());

        // Tamper with binary -> integrity check must fail
        fs::write(&fake_gpp, b"corrupted").unwrap();
        assert!(mgr.verify_pack_integrity(&root, "gcc").is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn decoupled_toolchain_update_verifies_sha256_and_swaps_atomically() {
        let base = std::env::temp_dir().join(format!("hgoj-tc-upd-{}", rand::random::<u64>()));
        let src_pkg = base.join("pkg-src");
        let writable = base.join("writable");
        let bundled = base.join("bundled");
        fs::create_dir_all(src_pkg.join("python/bin")).unwrap();
        fs::create_dir_all(&bundled).unwrap();

        let fake_py = src_pkg.join("python/bin/python3");
        fs::write(&fake_py, b"#!/bin/sh\necho Python 3.13.5\n").unwrap();
        let py_digest = sha256_file(&fake_py).unwrap();
        let pkg_manifest = serde_json::json!({
            "schema": 1,
            "arch": current_toolchain_arch(),
            "packs": {
                "python": {
                    "version": "3.13.5",
                    "judge_version": "3.13.5",
                    "entries": { "python3": "python/bin/python3" },
                    "checksums": { "python/bin/python3": py_digest }
                }
            }
        });
        fs::write(src_pkg.join("manifest.json"), pkg_manifest.to_string()).unwrap();

        let archive_path = base.join("python-3.13.5.tar.gz");
        let tar_out = Command::new("tar")
            .arg("-czf")
            .arg(&archive_path)
            .arg("-C")
            .arg(&src_pkg)
            .arg("manifest.json")
            .arg("python")
            .output()
            .expect("tar must be available");
        assert!(tar_out.status.success());

        let archive_sha = sha256_file(&archive_path).unwrap();
        let archive_url = Url::from_file_path(&archive_path).unwrap().to_string();

        // Write a remote toolchains.json manifest pointing at file:// archive
        let remote_manifest_path = base.join("toolchains.json");
        let remote_manifest = serde_json::json!({
            "schema": 1,
            "arch": current_toolchain_arch(),
            "packs": {
                "python": {
                    "version": "3.13.5",
                    "url": archive_url,
                    "sha256": archive_sha,
                    "size_bytes": fs::metadata(&archive_path).unwrap().len()
                }
            }
        });
        fs::write(&remote_manifest_path, remote_manifest.to_string()).unwrap();
        let manifest_url = Url::from_file_path(&remote_manifest_path)
            .unwrap()
            .to_string();

        let mgr = ToolchainManager::from_roots(bundled, writable.clone(), None);

        // 1. Check remote updates detects python pack
        let check = mgr.check_remote_updates(&manifest_url).await;
        assert!(check.ok, "{}", check.message);
        assert_eq!(check.items.len(), 1);
        assert_eq!(check.items[0].pack, "python");

        // 2. Seed existing current/ sentinel and verify mismatched sha256 leaves current untouched
        let current_dir = writable.join("python/current");
        fs::create_dir_all(&current_dir).unwrap();
        fs::write(current_dir.join("sentinel.txt"), b"keep-me").unwrap();
        let bad_sha = "0".repeat(64);
        assert!(
            mgr.install_pack_from_archive("python", &archive_url, &bad_sha)
                .await
                .is_err()
        );
        assert!(current_dir.join("sentinel.txt").exists());

        // 3. Valid sha256 installs atomically and replaces current
        let ok_msg = mgr
            .install_pack_on_demand("python", &manifest_url)
            .await
            .expect("on-demand install should succeed");
        assert!(ok_msg.contains("python"));
        assert!(!current_dir.join("sentinel.txt").exists());
        assert!(current_dir.join("python/bin/python3").exists());
        assert!(
            mgr.verify_pack_integrity(&current_dir, "python")
                .unwrap()
                .is_some()
        );

        // 4. Overview marks gcc as bundled and python as on_demand + can_uninstall
        let ov = mgr.overview();
        let gcc_pack = ov.packs.iter().find(|p| p.pack == "gcc").unwrap();
        let py_pack = ov.packs.iter().find(|p| p.pack == "python").unwrap();
        assert_eq!(gcc_pack.install_mode, "bundled");
        assert!(!gcc_pack.can_uninstall);
        assert_eq!(py_pack.install_mode, "on_demand");
        assert!(py_pack.can_uninstall);

        // 5. Uninstall rejects gcc, succeeds for downloaded python pack
        assert!(mgr.uninstall_pack("gcc").is_err());
        let removed_msg = mgr.uninstall_pack("python").unwrap();
        assert!(removed_msg.contains("python"));
        assert!(!current_dir.exists());

        let _ = fs::remove_dir_all(&base);
    }
}
