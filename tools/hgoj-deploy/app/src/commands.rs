use std::path::{Path, PathBuf};
use std::time::Instant;

use hgoj_deploy_core::admin::AdminClient;
use hgoj_deploy_core::backup;
use hgoj_deploy_core::compose::{self, PROJECT_NAME};
use hgoj_deploy_core::config::{detect_hgoj_dir, load_secrets, normalize_config};
use hgoj_deploy_core::docker;
use hgoj_deploy_core::doctor::{self, PortCheck};
use hgoj_deploy_core::error::DeployError;
use hgoj_deploy_core::models::{
    BackupInfo, CreatedToken, CustomImages, DeployConfig, DeployStatus, EnvironmentCheck,
    ImageMode, JudgeOverview, JudgeTokenInfo, LocalJudge, LocalJudgeView, RemoteJudge, Role,
    Secrets, StackStatus,
};
use hgoj_deploy_core::paths::AppPaths;
use hgoj_deploy_core::versions;
use hgoj_deploy_core::Result as DeployResult;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, watch};

use crate::state::{AdminSession, AppState, LogHandle};

fn to_err(error: DeployError) -> String {
    error.to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    pub config: DeployConfig,
    pub admin_password_set: bool,
    pub local_token_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstRunInput {
    pub role: String,
    pub port: u16,
    pub data_dir: String,
    pub admin_username: String,
    pub admin_email: String,
    pub admin_password: String,
    pub auto_local_judge: bool,
    pub local_concurrency: u8,
    pub judge_server_url: String,
    pub judge_token: String,
    pub judge_name: String,
    pub judge_concurrency: u8,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub custom_images: Option<CustomImages>,
    #[serde(default)]
    pub image_platform: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddJudgeInput {
    pub location: String,
    pub name: String,
    pub address: String,
    pub token: String,
    pub concurrency: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessInfo {
    pub name: String,
    pub address: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddJudgeResult {
    pub location: String,
    pub id: String,
    pub access: Option<AccessInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminLoginResult {
    pub username: String,
}

async fn config_and_secrets(state: &AppState) -> (DeployConfig, Secrets) {
    (
        state.config.lock().await.clone(),
        state.secrets.lock().await.clone(),
    )
}

async fn login_admin_client_password(
    state: &AppState,
    mut client: AdminClient,
    username: &str,
    password: &str,
) -> DeployResult<AdminClient> {
    match client.login(username, password).await {
        Ok(()) => Ok(client),
        Err(DeployError::Api { code, .. }) if code == "captcha_invalid" => {
            let paths = state.paths().await;
            let previous = docker::captcha_enabled(&paths.compose_dir, PROJECT_NAME)
                .await
                .unwrap_or(true);
            docker::set_captcha_enabled(&paths.compose_dir, PROJECT_NAME, false).await?;
            let result = client.login(username, password).await;
            let restore =
                docker::set_captcha_enabled(&paths.compose_dir, PROJECT_NAME, previous).await;
            result?;
            restore?;
            Ok(client)
        }
        Err(error) => Err(error),
    }
}

async fn login_admin_client(
    state: &AppState,
    client: AdminClient,
    username: &str,
) -> DeployResult<AdminClient> {
    let password = state.secrets.lock().await.admin_password.clone();
    login_admin_client_password(state, client, username, &password).await
}

async fn remember_admin_session(state: &AppState, client: &AdminClient) {
    let (Some(cookie), Some(user)) = (client.cookie(), client.user()) else {
        return;
    };
    *state.admin_session.lock().await = Some(AdminSession {
        cookie: cookie.to_string(),
        csrf: client.csrf().to_string(),
        username: user.to_string(),
    });
}

async fn admin_for(state: &AppState) -> DeployResult<AdminClient> {
    let (config, secrets) = config_and_secrets(state).await;
    if let Some(session) = state.admin_session.lock().await.clone() {
        return AdminClient::from_cookie(
            &config.server_url,
            &session.cookie,
            &session.csrf,
            Some(&session.username),
        );
    }
    if secrets.admin_password.trim().is_empty() {
        return Err(DeployError::config(
            "需要管理员登录：请在“设置 → HGOJ 管理员”使用浏览器登录，或保存账号密码。",
        ));
    }
    let client = AdminClient::connect(&config.server_url).await?;
    let client = login_admin_client(state, client, &config.admin.username).await?;
    remember_admin_session(state, &client).await;
    Ok(client)
}

#[allow(dead_code)]
async fn wait_for_admin_login(app: &AppHandle, state: &AppState) -> DeployResult<AdminClient> {
    let (config, _) = config_and_secrets(state).await;
    let mut last_error = None;
    let mut waited_rate_limit = false;
    for attempt in 0..20 {
        match AdminClient::connect(&config.server_url).await {
            Ok(client) => match login_admin_client(state, client, &config.admin.username).await {
                Ok(client) => return Ok(client),
                Err(error) => {
                    let api_code = match &error {
                        DeployError::Api { code, .. } => Some(code.as_str()),
                        _ => None,
                    };
                    if api_code == Some("rate_limited") {
                        if waited_rate_limit {
                            return Err(error);
                        }
                        waited_rate_limit = true;
                        task_log(
                            app,
                            "HGOJ 登录被限流（429），等待 65 秒后重试；请勿关闭应用…",
                        );
                        tokio::time::sleep(std::time::Duration::from_secs(65)).await;
                        continue;
                    }
                    if api_code == Some("invalid_credentials") {
                        task_log(
                            app,
                            "管理员密码与已有数据卷中的账号不一致；HGOJ 只在空数据库时创建初始管理员。",
                        );
                        return Err(DeployError::config(
                            "管理员密码与已有 HGOJ 数据卷不一致。若这是全新环境，请删除 hgoj-deploy_pgdata 数据卷后重试；否则请使用原管理员密码。",
                        ));
                    }
                    if matches!(
                        api_code,
                        Some("account_disabled")
                            | Some("captcha_invalid")
                            | Some("csrf_invalid")
                            | Some("forbidden")
                            | Some("unauthorized")
                    ) {
                        task_log(app, format!("HGOJ 管理员登录失败：{error}"));
                        return Err(error);
                    }
                    last_error = Some(error);
                    if attempt == 0 {
                        task_log(app, "HGOJ API 尚未就绪，正在重试管理员登录…");
                    }
                }
            },
            Err(error) => {
                let api_code = match &error {
                    DeployError::Api { code, .. } => Some(code.as_str()),
                    _ => None,
                };
                if api_code == Some("rate_limited") {
                    if waited_rate_limit {
                        return Err(error);
                    }
                    waited_rate_limit = true;
                    task_log(
                        app,
                        "HGOJ 登录被限流（429），等待 65 秒后重试；请勿关闭应用…",
                    );
                    tokio::time::sleep(std::time::Duration::from_secs(65)).await;
                    continue;
                }
                last_error = Some(error);
                if attempt == 0 {
                    task_log(app, "HGOJ API 尚未就绪，正在重试管理员登录…");
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    Err(last_error.unwrap_or_else(|| DeployError::other("管理员登录失败")))
}

async fn build_status(state: &AppState) -> DeployResult<DeployStatus> {
    let config = state.config.lock().await.clone();
    let docker_status = docker::detect_docker().await;
    let paths = state.paths().await;
    let mut stack = StackStatus {
        running: false,
        services: Vec::new(),
        uptime_secs: 0,
    };
    let (compose_file, project) = if config.role == Role::Judge {
        ("judge-compose.yml", "hgoj-deploy-judge")
    } else {
        ("docker-compose.yml", PROJECT_NAME)
    };
    if paths.compose_dir.join(compose_file).exists() {
        if let Ok(value) =
            docker::stack_status_file(&paths.compose_dir, project, Some(compose_file)).await
        {
            stack = value;
        }
    }
    if let Some(started) = *state.started_at.lock().await {
        stack.uptime_secs = started.elapsed().as_secs();
    }
    let local_judges = config
        .local_judges
        .iter()
        .map(|judge| {
            let service = stack
                .services
                .iter()
                .find(|service| service.service == judge.id);
            LocalJudgeView {
                id: judge.id.clone(),
                name: judge.name.clone(),
                status: service
                    .map(|s| s.state.clone())
                    .unwrap_or_else(|| "stopped".into()),
                concurrency: judge.concurrency,
                instances: judge.instances,
                container_name: judge.container_name.clone(),
                version: config.image_tag.clone(),
            }
        })
        .collect();
    Ok(DeployStatus {
        docker: docker_status,
        stack,
        local_judges,
        admin_logged_in: state.admin_session.lock().await.is_some(),
        server_url: config.server_url.clone(),
        lan_url: hgoj_deploy_core::network::lan_url(config.port),
        role: config.role,
    })
}

async fn write_server_plan(state: &AppState) -> DeployResult<AppPaths> {
    let (mut config, secrets) = config_and_secrets(state).await;
    normalize_config(&mut config);
    let paths = AppPaths::resolve(&config.data_dir);
    paths.ensure()?;
    let plan = compose::server_plan(&config, &secrets)?;
    compose::write_plan(&paths.compose_dir, &plan, "docker-compose.yml")?;
    Ok(paths)
}

fn task_log(app: &AppHandle, line: impl Into<String>) {
    let _ = app.emit("deploy://task-log", line.into());
}

async fn start_server_stack(
    app: &AppHandle,
    state: &AppState,
    include_judges: bool,
) -> DeployResult<()> {
    let paths = write_server_plan(state).await?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let app_for_logs = app.clone();
    let logger = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            let _ = app_for_logs.emit("deploy://task-log", line);
        }
    });
    task_log(app, "启动 Docker Compose：postgres / redis / api / web");
    docker::start_stack_streamed(&paths.compose_dir, PROJECT_NAME, &[], None, tx.clone()).await?;
    if include_judges {
        let (config, _) = config_and_secrets(state).await;
        if !config.local_judges.is_empty() {
            task_log(app, "启动本机判题容器");
            docker::start_stack_streamed(
                &paths.compose_dir,
                PROJECT_NAME,
                &[],
                Some("judge"),
                tx.clone(),
            )
            .await?;
        }
    }
    drop(tx);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), logger).await;
    task_log(app, "等待 HGOJ API 健康检查…");
    docker::wait_health(&config_server_url(state).await, 180).await?;
    task_log(app, "HGOJ API 已就绪");
    *state.started_at.lock().await = Some(Instant::now());
    Ok(())
}

async fn config_server_url(state: &AppState) -> String {
    state.config.lock().await.server_url.clone()
}

async fn next_local_judge_id(state: &AppState) -> String {
    let config = state.config.lock().await;
    let mut next = 1usize;
    loop {
        let id = format!("judge-{next}");
        if !config.local_judges.iter().any(|judge| judge.id == id) {
            return id;
        }
        next += 1;
    }
}

#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> Result<ConfigView, String> {
    let (config, secrets) = config_and_secrets(&state).await;
    let local_token_ids = secrets.local_tokens.keys().cloned().collect();
    Ok(ConfigView {
        config,
        admin_password_set: !secrets.admin_password.trim().is_empty(),
        local_token_ids,
    })
}

#[tauri::command(rename_all = "camelCase")]
pub async fn save_config(
    state: State<'_, AppState>,
    mut config: DeployConfig,
    admin_password: Option<String>,
    judge_token: Option<String>,
) -> Result<ConfigView, String> {
    normalize_config(&mut config);
    *state.config.lock().await = config;
    if let Some(password) = admin_password {
        if !password.trim().is_empty() {
            let mut secrets = state.secrets.lock().await;
            secrets.admin_password = password;
        }
    }
    if let Some(token) = judge_token {
        if !token.trim().is_empty() {
            state.secrets.lock().await.judge_token = token;
        }
    }
    state.save().await.map_err(to_err)?;
    get_config(state).await
}

#[tauri::command]
pub async fn detect_environment(
    state: State<'_, AppState>,
) -> Result<Vec<EnvironmentCheck>, String> {
    let config = state.config.lock().await.clone();
    doctor::run_checks(&config).await.map_err(to_err)
}

#[tauri::command]
pub async fn doctor_checks(state: State<'_, AppState>) -> Result<Vec<EnvironmentCheck>, String> {
    let config = state.config.lock().await.clone();
    doctor::run_checks(&config).await.map_err(to_err)
}

#[tauri::command]
pub async fn check_port(state: State<'_, AppState>, port: u16) -> Result<PortCheck, String> {
    let paths = state.paths().await;
    let base = doctor::check_port(port);
    if base.available {
        return Ok(base);
    }
    let args = [
        "-p".to_string(),
        PROJECT_NAME.to_string(),
        "port".to_string(),
        "web".to_string(),
        "80".to_string(),
    ];
    if let Ok(mapping) = docker::compose(&args, &paths.compose_dir).await {
        let suffix = format!(":{port}");
        if mapping.lines().any(|line| line.trim().ends_with(&suffix)) {
            return Ok(PortCheck {
                port,
                available: true,
                current_stack: true,
                reason: "当前 HGOJ 服务正在使用该端口".into(),
            });
        }
    }
    Ok(base)
}

#[tauri::command]
pub async fn first_run(
    app: AppHandle,
    state: State<'_, AppState>,
    input: FirstRunInput,
) -> Result<DeployStatus, String> {
    let role = if input.role == "judge" {
        Role::Judge
    } else {
        Role::Server
    };
    let configured_source = state.config.lock().await.hgoj_dir.clone();
    let current_source: Option<PathBuf> = configured_source
        .map(PathBuf::from)
        .or_else(detect_hgoj_dir);
    let selected_version = input
        .version
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DeployConfig::default().image_tag);
    versions::validate_tag(&selected_version).map_err(to_err)?;
    let mut custom_images = input.custom_images.clone().unwrap_or_default();
    custom_images.api = custom_images.api.and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    custom_images.judge = custom_images.judge.and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    custom_images.web = custom_images.web.and_then(|value| {
        let value = value.trim().to_string();
        (!value.is_empty()).then_some(value)
    });
    let all_custom = custom_images.all_set();
    task_log(
        &app,
        format!("准备 HGOJ {selected_version} 源码（自定义镜像齐全时跳过下载）…"),
    );
    let mut source_dir = current_source.clone();
    if role == Role::Server && !all_custom {
        let source = versions::ensure_source(
            &selected_version,
            Path::new(&input.data_dir),
            current_source.as_deref(),
        )
        .await
        .map_err(to_err)?;
        source_dir = Some(PathBuf::from(source.path));
        task_log(&app, "版本源码已就绪");
    }
    let release_requested = std::env::var("HGOJ_IMAGE_MODE").ok().as_deref() == Some("release");
    let image_mode = if role == Role::Server {
        if all_custom || release_requested {
            ImageMode::Release
        } else {
            ImageMode::Build
        }
    } else {
        ImageMode::Release
    };
    let mut config = DeployConfig {
        role,
        port: input.port,
        data_dir: input.data_dir,
        hgoj_dir: source_dir.map(|path| path.to_string_lossy().into_owned()),
        image_mode,
        image_tag: selected_version,
        image_platform: input
            .image_platform
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "auto")
            .map(str::to_string),
        custom_images,
        wizard_completed: false,
        ..DeployConfig::default()
    };
    let judge_name = if input.judge_name.trim().is_empty() {
        "本机判题 1".to_string()
    } else {
        input.judge_name.clone()
    };
    config.admin.username = input.admin_username.clone();
    config.admin.email = input.admin_email.clone();
    config.server_url = format!("http://127.0.0.1:{}", input.port);
    config.server.auto_local_judge = input.auto_local_judge;
    config.server.local_judge_concurrency = input.local_concurrency.max(1);
    config.judge.name = judge_name.clone();
    config.judge.server_url = input.judge_server_url.clone();
    config.judge.concurrency = input.judge_concurrency.max(1);
    normalize_config(&mut config);
    let paths = AppPaths::resolve(&config.data_dir);
    paths.ensure().map_err(to_err)?;
    let mut secrets = load_secrets(&paths.secrets_file).unwrap_or_default();
    secrets.admin_password = input.admin_password.clone();
    if secrets.db_password.is_empty() {
        secrets.db_password = format!("hgoj_db_{}", uuid::Uuid::new_v4().simple());
    }
    if secrets.bootstrap_token.is_empty() {
        secrets.bootstrap_token = format!("hgoj_boot_{}", uuid::Uuid::new_v4().simple());
    }
    if role == Role::Judge {
        if input.judge_server_url.trim().is_empty() || input.judge_token.trim().is_empty() {
            return Err("判题机需要填写主控端地址和令牌".into());
        }
        secrets.judge_token = input.judge_token.clone();
    }
    *state.config.lock().await = config.clone();
    *state.secrets.lock().await = secrets.clone();
    state.save().await.map_err(to_err)?;
    if role == Role::Judge {
        let paths = AppPaths::resolve(&config.data_dir);
        paths.ensure().map_err(to_err)?;
        let plan = compose::judge_plan(&config, &input.judge_token).map_err(to_err)?;
        compose::write_plan(&paths.compose_dir, &plan, "judge-compose.yml").map_err(to_err)?;
        task_log(&app, "启动判题容器并连接主控端…");
        let (tx, mut rx) = mpsc::unbounded_channel();
        let app_for_logs = app.clone();
        let logger = tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                let _ = app_for_logs.emit("deploy://task-log", line);
            }
        });
        docker::compose_stream(
            &[
                "-f".into(),
                "judge-compose.yml".into(),
                "-p".into(),
                "hgoj-deploy-judge".into(),
                "up".into(),
                "-d".into(),
            ],
            &paths.compose_dir,
            tx,
        )
        .await
        .map_err(to_err)?;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), logger).await;
        task_log(&app, "判题容器已启动，等待节点注册…");
        state.config.lock().await.wizard_completed = true;
        state.save().await.map_err(to_err)?;
        return build_status(&state).await.map_err(to_err);
    }
    start_server_stack(&app, &state, false)
        .await
        .map_err(to_err)?;
    if input.auto_local_judge {
        task_log(
            &app,
            "使用 HGOJ bootstrap 令牌启动本机判题（不依赖 admin 登录）…",
        );
        let id = "judge-1".to_string();
        let concurrency = input.local_concurrency.max(1);
        let judge = LocalJudge {
            id: id.clone(),
            name: judge_name.clone(),
            concurrency,
            instances: 1,
            token_ref: id.clone(),
            token_id: None,
            container_name: format!("hgoj-deploy-{id}-1"),
        };
        let bootstrap_token = state.secrets.lock().await.bootstrap_token.clone();
        {
            let mut config = state.config.lock().await;
            config.local_judges.retain(|existing| existing.id != id);
            config.local_judges.push(judge);
        }
        {
            let mut secrets = state.secrets.lock().await;
            secrets.local_tokens.insert(id.clone(), bootstrap_token);
        }
        state.save().await.map_err(to_err)?;
        let paths = write_server_plan(&state).await.map_err(to_err)?;
        let (tx, mut rx) = mpsc::unbounded_channel();
        let app_for_logs = app.clone();
        let logger = tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                let _ = app_for_logs.emit("deploy://task-log", line);
            }
        });
        docker::start_stack_streamed(&paths.compose_dir, PROJECT_NAME, &[id], Some("judge"), tx)
            .await
            .map_err(to_err)?;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), logger).await;
        task_log(&app, "本机判题容器已启动");
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    state.config.lock().await.wizard_completed = true;
    state.save().await.map_err(to_err)?;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn start_server(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DeployStatus, String> {
    start_server_stack(&app, &state, true)
        .await
        .map_err(to_err)?;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn stop_server(state: State<'_, AppState>) -> Result<DeployStatus, String> {
    let paths = state.paths().await;
    docker::stop_stack(&paths.compose_dir, PROJECT_NAME)
        .await
        .map_err(to_err)?;
    *state.started_at.lock().await = None;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn server_status(state: State<'_, AppState>) -> Result<DeployStatus, String> {
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn add_judge(
    state: State<'_, AppState>,
    input: AddJudgeInput,
) -> Result<AddJudgeResult, String> {
    let (config, _) = config_and_secrets(&state).await;
    if config.role != Role::Server {
        return Err("当前是判题机角色，不能添加主控端判题机".into());
    }
    if input.name.trim().is_empty() {
        return Err("请填写判题机名称".into());
    }
    if input.location != "local" && input.location != "remote" {
        return Err("运行位置只能是本机或远程".into());
    }
    let mut token = input.token.trim().to_string();
    let mut token_id = None;
    if token.is_empty() {
        let client = admin_for(&state).await.map_err(to_err)?;
        let created = client.create_token(&input.name).await.map_err(to_err)?;
        token = created.raw_token;
        token_id = Some(created.token.id);
    }
    if input.location == "local" {
        let id = next_local_judge_id(&state).await;
        let judge = LocalJudge {
            id: id.clone(),
            name: input.name.clone(),
            concurrency: input.concurrency.max(1),
            instances: 1,
            token_ref: id.clone(),
            token_id,
            container_name: format!("hgoj-deploy-{id}-1"),
        };
        {
            let mut config = state.config.lock().await;
            config.local_judges.push(judge);
        }
        {
            let mut secrets = state.secrets.lock().await;
            secrets.local_tokens.insert(id.clone(), token);
        }
        state.save().await.map_err(to_err)?;
        let paths = write_server_plan(&state).await.map_err(to_err)?;
        docker::start_stack(
            &paths.compose_dir,
            PROJECT_NAME,
            std::slice::from_ref(&id),
            Some("judge"),
        )
        .await
        .map_err(to_err)?;
        Ok(AddJudgeResult {
            location: "local".into(),
            id,
            access: None,
        })
    } else {
        let host = input.address.trim().to_string();
        if host.is_empty() {
            return Err("请填写主控端地址".into());
        }
        let remote = RemoteJudge {
            id: format!("remote-{}", uuid::Uuid::new_v4().simple()),
            name: input.name.clone(),
            host: host.clone(),
            concurrency: input.concurrency.max(1),
            status: "pending".into(),
            version: config.image_tag.clone(),
            node_id: String::new(),
            token_id,
        };
        let id = remote.id.clone();
        state.config.lock().await.remote_judges.push(remote);
        state.save().await.map_err(to_err)?;
        Ok(AddJudgeResult {
            location: "remote".into(),
            id,
            access: Some(AccessInfo {
                name: input.name,
                address: host,
                token,
            }),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSelection {
    pub tag: String,
    pub source_dir: Option<String>,
    pub image_mode: ImageMode,
}

#[tauri::command]
pub async fn list_hgoj_versions(
    state: State<'_, AppState>,
) -> Result<versions::VersionCatalog, String> {
    let config = state.config.lock().await.clone();
    let source = detect_hgoj_dir().or_else(|| config.hgoj_dir.as_deref().map(PathBuf::from));
    versions::list_versions(source.as_deref())
        .await
        .map_err(to_err)
}

#[tauri::command]
pub async fn prepare_version(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
) -> Result<VersionSelection, String> {
    let (mut config, _) = config_and_secrets(&state).await;
    let version = version.trim().to_string();
    if version.is_empty() {
        return Err("请选择 HGOJ 版本".into());
    }
    versions::validate_tag(&version).map_err(to_err)?;
    if config.role == Role::Server {
        let all_custom = config.custom_images.all_set();
        task_log(&app, format!("准备 HGOJ {version} 源码…"));
        let source_path = if all_custom {
            None
        } else {
            let current_source = config
                .hgoj_dir
                .as_deref()
                .map(PathBuf::from)
                .or_else(detect_hgoj_dir);
            let source = versions::ensure_source(
                &version,
                Path::new(&config.data_dir),
                current_source.as_deref(),
            )
            .await
            .map_err(to_err)?;
            Some(source.path)
        };
        task_log(&app, "版本源码准备完成");
        config.image_tag = version.clone();
        if let Some(path) = &source_path {
            config.hgoj_dir = Some(path.clone());
        }
        let image_mode = config.image_mode;
        *state.config.lock().await = config.clone();
        state.save().await.map_err(to_err)?;
        write_server_plan(&state).await.map_err(to_err)?;
        Ok(VersionSelection {
            tag: version,
            source_dir: source_path,
            image_mode,
        })
    } else {
        config.image_tag = version.clone();
        config.image_mode = ImageMode::Release;
        let image_mode = config.image_mode;
        *state.config.lock().await = config;
        state.save().await.map_err(to_err)?;
        Ok(VersionSelection {
            tag: version,
            source_dir: None,
            image_mode,
        })
    }
}

#[tauri::command]
pub async fn restart_service(
    state: State<'_, AppState>,
    service: String,
) -> Result<DeployStatus, String> {
    let paths = state.paths().await;
    docker::compose(
        &["-p".into(), PROJECT_NAME.into(), "restart".into(), service],
        &paths.compose_dir,
    )
    .await
    .map_err(to_err)?;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    *state.started_at.lock().await = Some(Instant::now());
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn restart_all(state: State<'_, AppState>) -> Result<DeployStatus, String> {
    let paths = state.paths().await;
    docker::compose(
        &["-p".into(), PROJECT_NAME.into(), "restart".into()],
        &paths.compose_dir,
    )
    .await
    .map_err(to_err)?;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    *state.started_at.lock().await = Some(Instant::now());
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn remove_local_judge(
    state: State<'_, AppState>,
    id: String,
) -> Result<DeployStatus, String> {
    let token_id = state
        .config
        .lock()
        .await
        .local_judges
        .iter()
        .find(|judge| judge.id == id)
        .and_then(|judge| judge.token_id);
    if let Some(token_id) = token_id {
        if let Ok(client) = admin_for(&state).await {
            let _ = client.revoke_token(token_id).await;
        }
    }
    let paths = state.paths().await;
    let _ = docker::compose(
        &["-p".into(), PROJECT_NAME.into(), "stop".into(), id.clone()],
        &paths.compose_dir,
    )
    .await;
    let _ = docker::compose(
        &[
            "-p".into(),
            PROJECT_NAME.into(),
            "rm".into(),
            "-f".into(),
            id.clone(),
        ],
        &paths.compose_dir,
    )
    .await;
    state
        .config
        .lock()
        .await
        .local_judges
        .retain(|judge| judge.id != id);
    state.secrets.lock().await.local_tokens.remove(&id);
    state.save().await.map_err(to_err)?;
    write_server_plan(&state).await.map_err(to_err)?;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn admin_login(
    state: State<'_, AppState>,
    username: String,
    password: String,
) -> Result<AdminLoginResult, String> {
    let config = state.config.lock().await.clone();
    let client = AdminClient::connect(&config.server_url)
        .await
        .map_err(to_err)?;
    let client = login_admin_client_password(&state, client, &username, &password)
        .await
        .map_err(to_err)?;
    remember_admin_session(&state, &client).await;
    state.config.lock().await.admin.username = username.clone();
    state.secrets.lock().await.admin_password = password;
    state.save().await.map_err(to_err)?;
    Ok(AdminLoginResult { username })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLoginPoll {
    pub status: String,
    pub username: Option<String>,
}

#[tauri::command]
pub async fn start_browser_login(
    state: State<'_, AppState>,
) -> Result<hgoj_deploy_core::admin::DeviceLoginStart, String> {
    let config = state.config.lock().await.clone();
    AdminClient::device_start(&config.server_url, "HGOJ Deploy (macOS)")
        .await
        .map_err(to_err)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn poll_browser_login(
    state: State<'_, AppState>,
    device_code: String,
) -> Result<BrowserLoginPoll, String> {
    let config = state.config.lock().await.clone();
    match AdminClient::device_poll(&config.server_url, &device_code)
        .await
        .map_err(to_err)?
    {
        hgoj_deploy_core::admin::DeviceLoginPoll::Pending => Ok(BrowserLoginPoll {
            status: "pending".into(),
            username: None,
        }),
        hgoj_deploy_core::admin::DeviceLoginPoll::Approved(client) => {
            remember_admin_session(&state, &client).await;
            Ok(BrowserLoginPoll {
                status: "approved".into(),
                username: client.user().map(str::to_string),
            })
        }
    }
}

#[tauri::command]
pub async fn admin_logout(state: State<'_, AppState>) -> Result<(), String> {
    *state.admin_session.lock().await = None;
    Ok(())
}

#[tauri::command]
pub async fn admin_overview(state: State<'_, AppState>) -> Result<JudgeOverview, String> {
    let client = admin_for(&state).await.map_err(to_err)?;
    client.overview().await.map_err(to_err)
}

#[tauri::command]
pub async fn admin_tokens(state: State<'_, AppState>) -> Result<Vec<JudgeTokenInfo>, String> {
    let client = admin_for(&state).await.map_err(to_err)?;
    client.list_tokens().await.map_err(to_err)
}

#[tauri::command]
pub async fn admin_create_token(
    state: State<'_, AppState>,
    name: String,
) -> Result<CreatedToken, String> {
    let client = admin_for(&state).await.map_err(to_err)?;
    client.create_token(&name).await.map_err(to_err)
}

#[tauri::command]
pub async fn admin_revoke_token(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let client = admin_for(&state).await.map_err(to_err)?;
    client.revoke_token(id).await.map_err(to_err)
}

#[tauri::command]
pub async fn backup_now(state: State<'_, AppState>) -> Result<BackupInfo, String> {
    let paths = state.paths().await;
    backup::create_backup(&paths.compose_dir, PROJECT_NAME, &paths.backups_dir)
        .await
        .map_err(to_err)
}

#[tauri::command]
pub async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupInfo>, String> {
    let paths = state.paths().await;
    backup::list_backups(&paths.backups_dir).map_err(to_err)
}

#[tauri::command]
pub async fn restore_backup(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let paths = state.paths().await;
    backup::restore_backup(
        &paths.compose_dir,
        PROJECT_NAME,
        std::path::Path::new(&path),
    )
    .await
    .map_err(to_err)
}

#[tauri::command]
pub async fn start_logs(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    stop_logs_inner(&state).await;
    let paths = state.paths().await;
    let role = state.config.lock().await.role;
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let (line_tx, mut line_rx) = mpsc::channel::<String>(256);
    let app_for_task = app.clone();
    let (file, project) = if role == Role::Judge {
        (
            Some("judge-compose.yml".to_string()),
            "hgoj-deploy-judge".to_string(),
        )
    } else {
        (None, PROJECT_NAME.to_string())
    };
    let task = tokio::spawn(async move {
        if let Err(error) = docker::logs_follow(
            paths.compose_dir.clone(),
            project,
            file,
            line_tx,
            shutdown_rx,
        )
        .await
        {
            let _ = app_for_task.emit("deploy://log-error", error.to_string());
        }
    });
    let app_for_emit = app.clone();
    tokio::spawn(async move {
        while let Some(line) = line_rx.recv().await {
            let _ = app_for_emit.emit("deploy://log", line);
        }
    });
    *state.logs.lock().await = Some(LogHandle {
        shutdown: shutdown_tx,
        task,
    });
    Ok(())
}

async fn stop_logs_inner(state: &AppState) {
    let handle = {
        let mut guard = state.logs.lock().await;
        guard.take()
    };
    if let Some(handle) = handle {
        let _ = handle.shutdown.send(true);
        let _ = handle.task.await;
    }
}

#[tauri::command]
pub async fn stop_logs(state: State<'_, AppState>) -> Result<(), String> {
    stop_logs_inner(&state).await;
    Ok(())
}

#[tauri::command]
pub async fn start_judge(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DeployStatus, String> {
    let (config, secrets) = config_and_secrets(&state).await;
    if config.judge.server_url.trim().is_empty() || secrets.judge_token.trim().is_empty() {
        return Err("请先填写主控端地址和令牌".into());
    }
    let paths = AppPaths::resolve(&config.data_dir);
    paths.ensure().map_err(to_err)?;
    let plan = compose::judge_plan(&config, &secrets.judge_token).map_err(to_err)?;
    compose::write_plan(&paths.compose_dir, &plan, "judge-compose.yml").map_err(to_err)?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let app_for_logs = app.clone();
    let logger = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            let _ = app_for_logs.emit("deploy://task-log", line);
        }
    });
    task_log(&app, "启动本机判题容器…");
    docker::compose_stream(
        &[
            "-f".into(),
            "judge-compose.yml".into(),
            "-p".into(),
            "hgoj-deploy-judge".into(),
            "up".into(),
            "-d".into(),
        ],
        &paths.compose_dir,
        tx,
    )
    .await
    .map_err(to_err)?;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), logger).await;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub async fn stop_judge(state: State<'_, AppState>) -> Result<DeployStatus, String> {
    let paths = state.paths().await;
    let _ = docker::compose(
        &[
            "-f".into(),
            "judge-compose.yml".into(),
            "-p".into(),
            "hgoj-deploy-judge".into(),
            "down".into(),
        ],
        &paths.compose_dir,
    )
    .await;
    build_status(&state).await.map_err(to_err)
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    open::that(url).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn minimize_to_tray(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
