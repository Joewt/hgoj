use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};

use hgoj_deploy_core::models::{CheckLevel, EnvironmentCheck};
use hgoj_deploy_core::{ErrorPayload, TaskLogEvent};
use serde_json::Value;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn detect_default_lang() -> Lang {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.to_lowercase();
            if value.contains("zh") {
                return Lang::Zh;
            }
            if value.contains("en") {
                return Lang::En;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(output) = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
    {
        let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
        if text.contains("zh") {
            return Lang::Zh;
        }
        if text.contains("en") {
            return Lang::En;
        }
    }
    Lang::Zh
}

pub fn init_lang() {
    set_lang(detect_default_lang());
}

pub fn apply_saved_lang(saved: Option<&str>) {
    match saved {
        Some("zh") | Some("zh-CN") | Some("zh-Hans") => set_lang(Lang::Zh),
        Some("en") | Some("en-US") => set_lang(Lang::En),
        _ => {}
    }
}

pub fn set_lang(lang: Lang) {
    LANG.store(
        match lang {
            Lang::Zh => 0,
            Lang::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 0 {
        Lang::Zh
    } else {
        Lang::En
    }
}

pub fn lang_code(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "zh",
        Lang::En => "en",
    }
}

pub fn toggle_lang() -> Lang {
    let next = match lang() {
        Lang::Zh => Lang::En,
        Lang::En => Lang::Zh,
    };
    set_lang(next);
    next
}

pub fn zh_en(zh: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

pub fn pick(zh: impl Into<String>, en: impl Into<String>) -> String {
    match lang() {
        Lang::Zh => zh.into(),
        Lang::En => en.into(),
    }
}

pub fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => value.to_string(),
    }
}

pub fn interp(template: &str, params: &BTreeMap<String, Value>) -> String {
    let mut result = template.to_string();
    for (key, value) in params {
        result = result.replace(&format!("{{{key}}}"), &value_text(value));
    }
    result
}

pub fn error_text(payload: &ErrorPayload) -> String {
    let params = &payload.params;
    let template = match payload.code.as_str() {
        "io.error" => zh_en("I/O 错误：{error}", "I/O error: {error}"),
        "json.error" => zh_en("JSON 错误：{error}", "JSON error: {error}"),
        "yaml.error" => zh_en("YAML 错误：{error}", "YAML error: {error}"),
        "http.error" => zh_en("HTTP 错误：{error}", "HTTP error: {error}"),
        "internal.error" => zh_en("内部错误", "Internal error"),
        "config.error" => zh_en("配置错误", "Configuration error"),
        "compose.source_missing" => zh_en(
            "HGOJ 源码目录未配置；仅拉取镜像模式不需要源码目录",
            "HGOJ source directory is not configured; image-only mode does not require one",
        ),
        "compose.source_invalid" => zh_en(
            "{path} 不是 HGOJ 源码根目录",
            "{path} is not an HGOJ source root",
        ),
        "compose.judge_token_missing" => zh_en(
            "判题机 {name} 缺少令牌",
            "Judge \"{name}\" is missing its token",
        ),
        "compose.unresolved_variable" => zh_en(
            "compose 文件包含未替换变量",
            "Compose file contains unresolved variables",
        ),
        "url.invalid" => zh_en("主控端地址无效：{error}", "Invalid master server URL: {error}"),
        "url.unsupported_protocol" => {
            zh_en("不支持的协议：{protocol}", "Unsupported protocol: {protocol}")
        }
        "url.missing_host" => zh_en("主控端地址缺少主机名", "Master server URL is missing a host"),
        "url.invalid_api_path" => zh_en("API 路径无效：{error}", "Invalid API path: {error}"),
        "auth.invalid_cookie" => zh_en("Cookie 无效：{error}", "Invalid session cookie: {error}"),
        "docker.not_found" => zh_en(
            "未找到 {program}，请先安装 Docker",
            "{program} was not found; install Docker first",
        ),
        "docker.command_failed" => zh_en(
            "命令 `{command}` 执行失败，退出码 {exitCode}",
            "Command `{command}` failed with exit code {exitCode}",
        ),
        "docker.compose_failed" => zh_en(
            "Docker Compose 执行失败，退出码 {exitCode}",
            "Docker Compose failed with exit code {exitCode}",
        ),
        "docker.health_timeout" => zh_en(
            "等待 HGOJ API 就绪超时（{seconds}s）",
            "Timed out waiting for HGOJ API after {seconds}s",
        ),
        "docker.io_unavailable" => zh_en(
            "无法读取 Docker 输出（{stream}）",
            "Unable to read Docker output ({stream})",
        ),
        "docker.backup_failed" => zh_en("pg_dump 执行失败", "pg_dump failed"),
        "docker.restore_failed" => zh_en(
            "恢复数据库失败，退出码 {exitCode}",
            "Restoring the database failed with exit code {exitCode}",
        ),
        "docker.psql_failed" => zh_en(
            "psql 查询失败，退出码 {exitCode}",
            "psql query failed with exit code {exitCode}",
        ),
        "github.timeout" => zh_en("请求 GitHub 超时", "GitHub request timed out"),
        "github.request_failed" => zh_en("GitHub API 请求失败", "GitHub API request failed"),
        "versions.empty" => zh_en(
            "无法读取 HGOJ 版本：{warnings}",
            "Unable to read HGOJ versions: {warnings}",
        ),
        "version.required" => zh_en("请选择 HGOJ 版本", "Please select an HGOJ version"),
        "version.invalid_tag" => zh_en(
            "无效的 HGOJ 版本标签：{tag}",
            "Invalid HGOJ version tag: {tag}",
        ),
        "version.download_timeout" => zh_en("下载源码超时", "Source download timed out"),
        "version.download_failed" => zh_en("下载 {tag} 源码失败", "Failed to download {tag} source"),
        "version.source_invalid" => zh_en(
            "{tag} 源码包结构异常",
            "{tag} source archive has an unexpected structure",
        ),
        "backup.file_not_found" => zh_en("找不到备份文件：{path}", "Backup file was not found: {path}"),
        "admin.session_required" => zh_en(
            "需要管理员登录：请在设置中使用浏览器登录，或保存账号密码。",
            "Administrator login required: use browser login in Settings, or save an admin password.",
        ),
        "admin.credentials_required" => zh_en(
            "请输入管理员账号与密码",
            "Enter the administrator username and password",
        ),
        "admin.password_mismatch" => zh_en(
            "管理员密码与已有 HGOJ 数据卷不一致。若这是全新环境，请删除 {volume} 数据卷后重试；否则请使用原管理员密码。",
            "Administrator credentials do not match the existing HGOJ data volume ({volume}). Use the original password, or remove the volume only for a fresh environment.",
        ),
        "admin.token_empty_response" => zh_en(
            "创建令牌返回空响应",
            "Creating a judge token returned an empty response",
        ),
        "admin.token_missing_raw" => zh_en(
            "创建令牌响应缺少 raw_token",
            "Token response did not include raw_token",
        ),
        "admin.device_missing_cookie" => zh_en(
            "设备授权成功但未返回会话 Cookie",
            "Device login succeeded without a session cookie",
        ),
        "admin.token_name_required" => zh_en("请填写判题机名称", "Please enter a judge name first"),
        "judge.wrong_role" => zh_en(
            "当前是判题机角色，不能添加主控端判题机",
            "This judge node cannot add master server judges",
        ),
        "judge.name_required" => zh_en("请填写判题机名称", "Please enter a judge name"),
        "judge.invalid_location" => zh_en(
            "运行位置只能是本机或远程",
            "Location must be local or remote",
        ),
        "judge.address_required" => zh_en("请填写主控端地址", "Please enter the master server address"),
        "judge.missing_credentials" => zh_en(
            "判题机需要填写主控端地址和令牌",
            "A judge node requires the master server URL and token",
        ),
        "api.rate_limited" => zh_en(
            "HGOJ API 请求过于频繁（429）。请等待约 1 分钟后重试；若持续，请确认管理员密码与现有实例一致。",
            "HGOJ API rate limit exceeded (429). Wait about 1 minute and retry; verify the admin password matches the existing instance.",
        ),
        "api.captcha_invalid" => zh_en(
            "需要完成登录验证码；请稍后重试",
            "Captcha verification is required",
        ),
        "api.invalid_credentials" => zh_en("账号或密码错误", "Invalid username or password"),
        "api.account_disabled" => zh_en("该账号已被禁用", "This account has been disabled"),
        "api.csrf_invalid" => zh_en("CSRF 校验失败，请重试", "CSRF token is invalid or expired"),
        "api.forbidden" => zh_en("没有权限执行该操作", "Permission denied"),
        "api.unauthorized" => zh_en("需要登录后才能执行该操作", "Authentication is required"),
        "api.http_error" => zh_en("HGOJ API 请求失败", "HGOJ API request failed"),
        "port.in_use" => zh_en("端口已被占用：{error}", "Port is already in use: {error}"),
        "env.invalid_service" => zh_en("不支持编辑该服务的环境变量：{service}", "Unsupported service for env editing: {service}"),
        "env.invalid_key" => zh_en("环境变量名无效（仅支持字母、数字与下划线且不能以数字开头）：{key}", "Invalid env var name (letters, digits, underscore, non-digit start): {key}"),
        "env.invalid_line" => zh_en("第 {line} 行不是合法的 KEY=VALUE 格式", "Line {line} is not a valid KEY=VALUE pair"),
        "env.not_found" => zh_en("未找到环境变量：{key}", "Environment variable not found: {key}"),
        _ => return interp(&payload.message, params),
    };
    interp(template, params)
}

pub fn error_with_detail(payload: &ErrorPayload) -> String {
    let base = error_text(payload);
    match &payload.detail {
        Some(detail) if !detail.trim().is_empty() => format!("{base}\n{}", detail.trim()),
        _ => base,
    }
}

pub fn task_text(event: &TaskLogEvent) -> String {
    match event {
        TaskLogEvent::Raw { line } => strip_ansi(line).trim_end().to_string(),
        TaskLogEvent::Message { code, params } => {
            let template = match code.as_str() {
                "task.first_run.using_release_images" => zh_en(
                    "拉取 HGOJ {version} 镜像（不本地构建）…",
                    "Pulling HGOJ {version} images (no local build)…",
                ),
                "task.first_run.starting_judge_container" => zh_en(
                    "启动判题容器并连接主控端…",
                    "Starting judge container and connecting to the master…",
                ),
                "task.first_run.judge_container_started" => zh_en(
                    "判题容器已启动，等待节点注册…",
                    "Judge container started; waiting for node registration…",
                ),
                "task.first_run.using_bootstrap_token" => zh_en(
                    "使用 HGOJ bootstrap 令牌启动本机判题（不依赖 admin 登录）…",
                    "Starting local judge with the HGOJ bootstrap token (no admin login required)…",
                ),
                "task.first_run.local_judge_started" => {
                    zh_en("本机判题容器已启动", "Local judge container started")
                }
                "task.server.starting_compose" => zh_en(
                    "启动 Docker Compose：{services}",
                    "Starting Docker Compose: {services}",
                ),
                "task.server.starting_local_judges" => {
                    zh_en("启动本机判题容器", "Starting local judge containers")
                }
                "task.server.ensuring_rustfs_bucket" => zh_en(
                    "初始化 RustFS 对象存储桶（hgoj-assets）…",
                    "Ensuring RustFS S3 bucket (hgoj-assets)…",
                ),
                "task.server.seeding_rustfs_settings" => zh_en(
                    "同步 RustFS S3 存储设置到 HGOJ 后台数据库…",
                    "Syncing RustFS S3 storage settings into HGOJ database…",
                ),
                "task.env.applying" => zh_en(
                    "正在使用最新环境变量重建 {service} 容器…",
                    "Recreating {service} container with updated environment variables…",
                ),
                "task.env.applied" => zh_en(
                    "环境变量已应用到容器",
                    "Environment variables applied to container",
                ),
                "task.server.waiting_health" => {
                    zh_en("等待 HGOJ API 健康检查…", "Waiting for HGOJ API health check…")
                }
                "task.server.ready" => zh_en("HGOJ API 已就绪", "HGOJ API is ready"),
                "task.judge.starting_judge_container" => {
                    zh_en("启动本机判题容器…", "Starting local judge container…")
                }
                "task.version.using_release_images" => zh_en(
                    "切换到 HGOJ {version} 发布镜像（仅拉取，不本地构建）…",
                    "Switching to HGOJ {version} release images (pull only, no local build)…",
                ),
                "task.admin.rate_limited_wait" => zh_en(
                    "HGOJ 登录被限流（429），等待 {seconds} 秒后重试一次…",
                    "HGOJ login rate limited (429); waiting {seconds}s and retrying once…",
                ),
                "task.docker.keychain_retry" => zh_en(
                    "Docker keychain 凭据不可用，切换到临时 Docker 配置重试…",
                    "Docker keychain credential helper unavailable; retrying with a temporary Docker config…",
                ),
                "task.docker.anonymous_retry" => zh_en(
                    "本地 Docker 凭据被镜像仓库拒绝（可能已过期），尝试以匿名方式拉取公开镜像…",
                    "Local Docker credentials were rejected by the registry (possibly expired); retrying anonymously for public images…",
                ),
                "task.reset.stopping_containers" => zh_en(
                    "正在停止并移除 HGOJ Deploy 容器与数据卷…",
                    "Stopping and removing HGOJ Deploy containers and data volumes…",
                ),
                "task.reset.docker_offline" => zh_en(
                    "Docker 守护进程未运行，跳过容器/数据卷清理，仅清理本地数据文件…",
                    "Docker daemon is offline; skipping container/volume purge and cleaning local files…",
                ),
                "task.reset.cleaning_files" => zh_en(
                    "正在清理本地配置、密钥、编排文件、日志与备份…",
                    "Cleaning local config, secrets, compose files, logs, and backups…",
                ),
                "task.reset.done" => zh_en(
                    "数据已全部清除，正在重新进入初始化向导…",
                    "All data cleared; restarting setup wizard…",
                ),
                other => {
                    let fallback = zh_en("任务：{code}", "Task: {code}");
                    let mut result = interp(fallback, params);
                    result = result.replace("{code}", other);
                    return result;
                }
            };
            interp(template, params)
        }
    }
}

pub fn port_reason_text(code: &str, reason: &str, params: &BTreeMap<String, String>) -> String {
    let template = match code {
        "port.available" => zh_en("端口可用", "Port is available"),
        "port.permission_denied" => zh_en(
            "没有权限绑定该端口（1024 以下端口通常需要特权）",
            "No permission to bind this port (ports below 1024 usually require privileges)",
        ),
        "port.in_use" => zh_en("端口已被占用：{error}", "Port is already in use: {error}"),
        "env.invalid_service" => zh_en(
            "不支持编辑该服务的环境变量：{service}",
            "Unsupported service for env editing: {service}",
        ),
        "env.invalid_key" => zh_en(
            "环境变量名无效（仅支持字母、数字与下划线且不能以数字开头）：{key}",
            "Invalid env var name (letters, digits, underscore, non-digit start): {key}",
        ),
        "env.invalid_line" => zh_en(
            "第 {line} 行不是合法的 KEY=VALUE 格式",
            "Line {line} is not a valid KEY=VALUE pair",
        ),
        "env.not_found" => zh_en(
            "未找到环境变量：{key}",
            "Environment variable not found: {key}",
        ),
        "port.current_stack" => zh_en(
            "当前 HGOJ 服务正在使用该端口",
            "The running HGOJ service is using this port",
        ),
        _ => return reason.to_string(),
    };
    let mut result = template.to_string();
    for (key, value) in params {
        result = result.replace(&format!("{{{key}}}"), value);
    }
    result
}

pub fn doctor_label(check: &EnvironmentCheck) -> String {
    let key = check.label_code.as_deref().unwrap_or("");
    match key {
        "doctor.docker.label" => pick("Docker 引擎", "Docker Engine"),
        "doctor.compose.label" => "Docker Compose".to_string(),
        "doctor.port.label" => pick("端口", "Port"),
        "doctor.memory.label" => pick("可用内存", "Available memory"),
        "doctor.disk.label" => pick("数据盘空间", "Data disk space"),
        "doctor.source.label" => pick("HGOJ 镜像", "HGOJ Images"),
        _ => check.label.clone(),
    }
}

pub fn doctor_detail(check: &EnvironmentCheck) -> String {
    let key = check.detail_code.as_deref().unwrap_or("");
    if key == "doctor.port.unavailable" {
        let code = check
            .detail_params
            .get("reasonCode")
            .cloned()
            .unwrap_or_default();
        if !code.is_empty() {
            let reason = port_reason_text(
                &code,
                check
                    .detail_params
                    .get("reason")
                    .map(String::as_str)
                    .unwrap_or(""),
                &check.detail_params,
            );
            return pick(
                format!("{reason}；启动前请确认不是 HGOJ Deploy 自己"),
                format!(
                    "{reason}; before starting, make sure this is not the HGOJ Deploy stack itself"
                ),
            );
        }
    }
    let template = match key {
        "doctor.docker.ready" => zh_en("{version} · 已就绪", "{version} · Ready"),
        "doctor.docker.notRunning" => zh_en(
            "未连接 Docker daemon，请启动 Docker Desktop / OrbStack / Docker 服务",
            "Docker daemon is not connected. Start Docker Desktop, OrbStack, or the Docker service",
        ),
        "doctor.compose.missing" => zh_en("未找到 docker compose", "docker compose was not found"),
        "doctor.port.available" => zh_en("端口 {port} 可用", "Port {port} is available"),
        "doctor.port.unavailable" => zh_en(
            "{reason}；启动前请确认不是 HGOJ Deploy 自己",
            "{reason}; before starting, make sure this is not the HGOJ Deploy stack itself",
        ),
        "doctor.memory.ok" | "doctor.memory.low" => zh_en(
            "{gb} GB（建议 ≥ 6 GB；每台本机判题约 2 GB）",
            "{gb} GB (recommended >= 6 GB; each local judge uses about 2 GB)",
        ),
        "doctor.disk.ok" | "doctor.disk.low" => zh_en("{gb} GB 可用", "{gb} GB available"),
        "doctor.source.present" => "{path}",
        "doctor.source.missing" => zh_en(
            "将拉取远程镜像；无需本地源码目录",
            "Pulling remote images; local source directory is not required",
        ),
        _ => return check.detail.clone(),
    };
    let mut result = template.to_string();
    for (key, value) in &check.detail_params {
        result = result.replace(&format!("{{{key}}}"), value);
    }
    result
}

pub fn level_text(level: &CheckLevel) -> &'static str {
    match level {
        CheckLevel::Ok => zh_en("通过", "OK"),
        CheckLevel::Warn => zh_en("警告", "Warning"),
        CheckLevel::Error => zh_en("失败", "Error"),
    }
}

pub fn strip_ansi(text: &str) -> String {
    if !text.contains('\u{1B}') {
        return text.to_string();
    }
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1B}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if next == 'm' {
                        break;
                    }
                }
                continue;
            }
            continue;
        }
        result.push(ch);
    }
    result
}

pub fn format_clock(time: chrono::DateTime<chrono::Local>) -> String {
    time.format("%H:%M:%S").to_string()
}

pub fn format_short_clock(time: chrono::DateTime<chrono::Local>) -> String {
    time.format("%H:%M").to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut index = 0usize;
    while value >= 1024.0 && index + 1 < units.len() {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 || value >= 100.0 {
        format!("{:.0} {}", value, units[index])
    } else {
        format!("{:.1} {}", value, units[index])
    }
}

pub fn format_uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    format!("{hours:02}:{minutes:02}:{secs:02}")
}

pub fn format_timestamp(value: Option<&str>) -> String {
    let Some(text) = value.filter(|v| !v.is_empty()) else {
        return "—".to_string();
    };
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(text) {
        return parsed
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
    }
    text.to_string()
}

pub fn format_relative(value: Option<&str>) -> String {
    let Some(text) = value.filter(|v| !v.is_empty()) else {
        return "—".to_string();
    };
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(text) else {
        return text.to_string();
    };
    let now = chrono::Utc::now();
    let secs = (now - parsed.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    if secs < 5 {
        zh_en("刚刚", "Just now").to_string()
    } else if secs < 60 {
        pick(format!("{secs} 秒前"), format!("{secs}s ago"))
    } else if secs < 3600 {
        pick(
            format!("{} 分钟前", secs / 60),
            format!("{}m ago", secs / 60),
        )
    } else if secs < 86400 {
        pick(
            format!("{} 小时前", secs / 3600),
            format!("{}h ago", secs / 3600),
        )
    } else {
        pick(
            format!("{} 天前", secs / 86400),
            format!("{}d ago", secs / 86400),
        )
    }
}

pub fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if parts.len() <= 2 {
        return path.to_string();
    }
    format!("…/{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

pub fn versions_equal(left: &str, right: &str) -> bool {
    fn norm(v: &str) -> String {
        v.trim().trim_start_matches(['v', 'V']).to_string()
    }
    let a = norm(left);
    let b = norm(right);
    !a.is_empty() && a == b
}

pub fn firewall_command(port: u16) -> (String, &'static str) {
    if cfg!(target_os = "windows") {
        (
            format!(
                "netsh advfirewall firewall add rule name=\"HGOJ Deploy {port}\" dir=in action=allow protocol=TCP localport={port}"
            ),
            zh_en("复制 Windows 防火墙命令", "Copy Windows firewall command"),
        )
    } else if cfg!(target_os = "macos") {
        (
            format!("echo \"pass in proto tcp from any to any port {port}\" | sudo pfctl -ef -"),
            zh_en("复制 macOS 放行命令", "Copy macOS firewall command"),
        )
    } else {
        (
            format!("sudo ufw allow {port}/tcp"),
            zh_en("复制 Linux 防火墙命令", "Copy Linux firewall command"),
        )
    }
}
