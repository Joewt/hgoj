use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::{mpsc, watch, Mutex};
use tokio::task::JoinHandle;

use crate::admin::{AdminClient, DeviceLoginPoll, DeviceLoginStart};
use crate::backup;
use crate::compose::{self, JUDGE_PROJECT_NAME, PROJECT_NAME};
use crate::config::{
    default_data_dir, detect_hgoj_dir, ensure_secrets_populated, load_config, load_secrets,
    normalize_config, save_config, save_secrets,
};
use crate::docker;
use crate::doctor::{self, PortCheck};
use crate::error::{AppError, Result};
use crate::models::*;
use crate::network;
use crate::paths::AppPaths;
use crate::versions;

pub trait EventSink: Send + Sync {
    fn emit(&self, event: DeployEvent);
}

pub struct NoopSink;

impl EventSink for NoopSink {
    fn emit(&self, _event: DeployEvent) {}
}

#[derive(Debug, Clone)]
pub struct AdminSession {
    pub cookie: String,
    pub csrf: String,
    pub username: String,
}

pub struct LogHandle {
    pub shutdown: watch::Sender<bool>,
    pub task: JoinHandle<()>,
}

pub struct AppState {
    pub config: Mutex<DeployConfig>,
    pub secrets: Mutex<Secrets>,
    pub logs: Mutex<Option<LogHandle>>,
    pub started_at: Mutex<Option<Instant>>,
    pub admin_session: Mutex<Option<AdminSession>>,
    pub sink: Arc<dyn EventSink>,
}

pub fn initialize_result() -> InitializeResult {
    InitializeResult {
        protocol_version: PROTOCOL_VERSION,
        sidecar_version: APP_VERSION.to_string(),
    }
}

impl AppState {
    pub async fn new(sink: Arc<dyn EventSink>) -> Result<Self> {
        docker::ensure_docker_path();
        let default_paths = AppPaths::resolve("");
        default_paths.ensure()?;
        let mut config = load_config(&default_paths.config_file)?;
        normalize_config(&mut config);
        let paths = AppPaths::resolve(&config.data_dir);
        paths.ensure()?;
        if paths.config_file != default_paths.config_file && paths.config_file.exists() {
            config = load_config(&paths.config_file)?;
        }
        let secrets = load_secrets(&paths.secrets_file)?;
        save_config(&paths.config_file, &config)?;
        save_secrets(&paths.secrets_file, &secrets)?;
        Ok(Self {
            config: Mutex::new(config),
            secrets: Mutex::new(secrets),
            logs: Mutex::new(None),
            started_at: Mutex::new(None),
            admin_session: Mutex::new(None),
            sink,
        })
    }

    /// Test/helper constructor that pins the data directory without relying on
    /// process-wide environment variables.
    pub async fn with_data_dir(data_dir: PathBuf, sink: Arc<dyn EventSink>) -> Result<Self> {
        docker::ensure_docker_path();
        let paths = AppPaths::resolve(&data_dir.to_string_lossy());
        paths.ensure()?;
        let mut config = load_config(&paths.config_file)?;
        config.data_dir = data_dir.to_string_lossy().into_owned();
        normalize_config(&mut config);
        let secrets = load_secrets(&paths.secrets_file)?;
        save_config(&paths.config_file, &config)?;
        save_secrets(&paths.secrets_file, &secrets)?;
        Ok(Self {
            config: Mutex::new(config),
            secrets: Mutex::new(secrets),
            logs: Mutex::new(None),
            started_at: Mutex::new(None),
            admin_session: Mutex::new(None),
            sink,
        })
    }

    fn emit_task(&self, event: TaskLogEvent) {
        self.sink.emit(DeployEvent::TaskLog(event));
    }

    fn emit_task_message(&self, code: &str) {
        self.emit_task(TaskLogEvent::message(code));
    }

    fn emit_task_message_params(
        &self,
        code: &str,
        params: impl IntoIterator<Item = (String, serde_json::Value)>,
    ) {
        self.emit_task(TaskLogEvent::message_with(code, params));
    }

    pub async fn paths(&self) -> AppPaths {
        let config = self.config.lock().await;
        AppPaths::resolve(&config.data_dir)
    }

    pub async fn save(&self) -> Result<()> {
        let paths = self.paths().await;
        paths.ensure()?;
        save_config(&paths.config_file, &*self.config.lock().await)?;
        save_secrets(&paths.secrets_file, &*self.secrets.lock().await)?;
        Ok(())
    }

    async fn config_and_secrets(&self) -> (DeployConfig, Secrets) {
        (
            self.config.lock().await.clone(),
            self.secrets.lock().await.clone(),
        )
    }

    async fn login_admin_client_password(
        &self,
        mut client: AdminClient,
        username: &str,
        password: &str,
    ) -> Result<AdminClient> {
        let mut waited_rate_limit = false;
        loop {
            match client.login(username, password).await {
                Ok(()) => return Ok(client),
                Err(error) if error.is_api_code("captcha_invalid") => {
                    let paths = self.paths().await;
                    let previous = docker::captcha_enabled(&paths.compose_dir, PROJECT_NAME)
                        .await
                        .unwrap_or(true);
                    docker::set_captcha_enabled(&paths.compose_dir, PROJECT_NAME, false).await?;
                    let result = client.login(username, password).await;
                    let restore =
                        docker::set_captcha_enabled(&paths.compose_dir, PROJECT_NAME, previous)
                            .await;
                    result?;
                    restore?;
                    return Ok(client);
                }
                Err(error) if error.is_api_code("rate_limited") && !waited_rate_limit => {
                    waited_rate_limit = true;
                    self.emit_task_message_params(
                        "task.admin.rate_limited_wait",
                        [("seconds".to_string(), json!(65))],
                    );
                    tokio::time::sleep(Duration::from_secs(65)).await;
                }
                Err(error) if error.is_api_code("invalid_credentials") => {
                    return Err(login_credentials_mismatch(error));
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn connect_admin_password(
        &self,
        server_url: &str,
        username: &str,
        password: &str,
    ) -> Result<AdminClient> {
        let mut waited_rate_limit = false;
        loop {
            match AdminClient::connect(server_url).await {
                Ok(client) => {
                    return self
                        .login_admin_client_password(client, username, password)
                        .await
                }
                Err(error) if error.is_api_code("rate_limited") && !waited_rate_limit => {
                    waited_rate_limit = true;
                    self.emit_task_message_params(
                        "task.admin.rate_limited_wait",
                        [("seconds".to_string(), json!(65))],
                    );
                    tokio::time::sleep(Duration::from_secs(65)).await;
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn remember_admin_session(&self, client: &AdminClient) {
        let (Some(cookie), Some(user)) = (client.cookie(), client.user()) else {
            return;
        };
        *self.admin_session.lock().await = Some(AdminSession {
            cookie: cookie.to_string(),
            csrf: client.csrf().to_string(),
            username: user.to_string(),
        });
    }

    async fn admin_for(&self) -> Result<AdminClient> {
        let (config, secrets) = self.config_and_secrets().await;
        if let Some(session) = self.admin_session.lock().await.clone() {
            return AdminClient::from_cookie(
                &config.server_url,
                &session.cookie,
                &session.csrf,
                Some(&session.username),
            );
        }
        if secrets.admin_password.trim().is_empty() {
            return Err(AppError::new(
                "admin.session_required",
                "Administrator login required: use browser login in Settings -> HGOJ Administrator, or save an admin password.",
            ));
        }
        let client = self
            .connect_admin_password(
                &config.server_url,
                &config.admin.username,
                &secrets.admin_password,
            )
            .await?;
        self.remember_admin_session(&client).await;
        Ok(client)
    }

    async fn build_status(&self) -> Result<DeployStatus> {
        let config = self.config.lock().await.clone();
        let docker_status = docker::detect_docker().await;
        let paths = self.paths().await;
        let mut stack = StackStatus {
            running: false,
            services: Vec::new(),
            uptime_secs: 0,
        };
        let (compose_file, project) = if config.role == Role::Judge {
            ("judge-compose.yml", JUDGE_PROJECT_NAME)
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
        if stack.running {
            if stack.uptime_secs == 0 {
                if let Some(started) = *self.started_at.lock().await {
                    stack.uptime_secs = started.elapsed().as_secs();
                }
            }
        } else {
            *self.started_at.lock().await = None;
            stack.uptime_secs = 0;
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
            admin_logged_in: self.admin_session.lock().await.is_some(),
            server_url: config.server_url.clone(),
            lan_url: network::lan_url(config.port),
            role: config.role,
        })
    }

    async fn write_server_plan(&self) -> Result<AppPaths> {
        let (mut config, secrets) = self.config_and_secrets().await;
        normalize_config(&mut config);
        let paths = AppPaths::resolve(&config.data_dir);
        paths.ensure()?;
        let plan = compose::server_plan(&config, &secrets)?;
        compose::write_plan(&paths.compose_dir, &plan, "docker-compose.yml")?;
        Ok(paths)
    }

    fn spawn_task_logger(&self, mut rx: mpsc::UnboundedReceiver<TaskLogEvent>) -> JoinHandle<()> {
        let sink = self.sink.clone();
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                sink.emit(DeployEvent::TaskLog(event));
            }
        })
    }

    async fn start_server_stack(&self, include_judges: bool) -> Result<()> {
        let paths = self.write_server_plan().await?;
        self.emit_task_message_params(
            "task.server.starting_compose",
            [(
                "services".to_string(),
                json!("postgres / redis / rustfs / api / web"),
            )],
        );
        let (tx, rx) = mpsc::unbounded_channel();
        let logger = self.spawn_task_logger(rx);
        let result = async {
            docker::start_stack_streamed(&paths.compose_dir, PROJECT_NAME, &[], None, tx.clone())
                .await?;
            self.emit_task_message("task.server.ensuring_rustfs_bucket");
            docker::ensure_rustfs_bucket(&paths.compose_dir, PROJECT_NAME, compose::RUSTFS_BUCKET)
                .await?;
            if include_judges {
                let has_judges = !self.config.lock().await.local_judges.is_empty();
                if has_judges {
                    self.emit_task_message("task.server.starting_local_judges");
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
            Ok::<(), AppError>(())
        }
        .await;
        drop(tx);
        let _ = tokio::time::timeout(Duration::from_secs(2), logger).await;
        result?;
        let (config, secrets) = self.config_and_secrets().await;
        self.emit_task_message("task.server.waiting_health");
        docker::wait_health(&config.server_url, 180).await?;
        self.emit_task_message("task.server.seeding_rustfs_settings");
        let _ = docker::seed_rustfs_storage_settings(
            &paths.compose_dir,
            PROJECT_NAME,
            &secrets,
            compose::RUSTFS_BUCKET,
            compose::RUSTFS_REGION,
        )
        .await;
        self.emit_task_message("task.server.ready");
        *self.started_at.lock().await = Some(Instant::now());
        Ok(())
    }

    async fn next_local_judge_id(&self) -> String {
        let config = self.config.lock().await;
        let mut next = 1usize;
        loop {
            let id = format!("judge-{next}");
            if !config.local_judges.iter().any(|judge| judge.id == id) {
                return id;
            }
            next += 1;
        }
    }

    pub async fn get_config(&self) -> Result<ConfigView> {
        let (config, secrets) = self.config_and_secrets().await;
        let local_token_ids = secrets.local_tokens.keys().cloned().collect();
        Ok(ConfigView {
            config,
            admin_password_set: !secrets.admin_password.trim().is_empty(),
            local_token_ids,
        })
    }

    pub async fn save_config(
        &self,
        mut config: DeployConfig,
        admin_password: Option<String>,
        judge_token: Option<String>,
    ) -> Result<ConfigView> {
        normalize_config(&mut config);
        *self.config.lock().await = config;
        if let Some(password) = admin_password {
            if !password.trim().is_empty() {
                let mut secrets = self.secrets.lock().await;
                secrets.admin_password = password;
            }
        }
        if let Some(token) = judge_token {
            if !token.trim().is_empty() {
                self.secrets.lock().await.judge_token = token;
            }
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn detect_environment(&self) -> Result<Vec<EnvironmentCheck>> {
        let config = self.config.lock().await.clone();
        doctor::run_checks(&config).await
    }

    pub async fn doctor_checks(&self) -> Result<Vec<EnvironmentCheck>> {
        let config = self.config.lock().await.clone();
        doctor::run_checks(&config).await
    }

    pub async fn check_port(&self, port: u16) -> Result<PortCheck> {
        let paths = self.paths().await;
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
                    reason_code: "port.current_stack".into(),
                    reason: "The running HGOJ service is using this port".into(),
                    reason_params: Default::default(),
                });
            }
        }
        Ok(base)
    }

    pub async fn first_run(&self, input: FirstRunInput) -> Result<DeployStatus> {
        let role = input.role;
        let selected_version = input
            .version
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_IMAGE_TAG.to_string());
        versions::validate_tag(&selected_version)?;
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
        let data_dir = if input.data_dir.trim().is_empty() {
            default_data_dir().to_string_lossy().into_owned()
        } else {
            input.data_dir.clone()
        };
        self.emit_task_message_params(
            "task.first_run.using_release_images",
            [("version".to_string(), json!(selected_version))],
        );
        let image_mode = ImageMode::Release;
        let judge_name = if input.judge_name.trim().is_empty() {
            "Local Judge 1".to_string()
        } else {
            input.judge_name.clone()
        };
        let mut config = DeployConfig {
            role,
            port: input.port,
            data_dir: data_dir.clone(),
            hgoj_dir: None,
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
        paths.ensure()?;
        let mut secrets = load_secrets(&paths.secrets_file).unwrap_or_default();
        secrets.admin_password = input.admin_password.clone();
        ensure_secrets_populated(&mut secrets);
        if role == Role::Judge {
            if input.judge_server_url.trim().is_empty() || input.judge_token.trim().is_empty() {
                return Err(AppError::new(
                    "judge.missing_credentials",
                    "A judge node requires the master server URL and token",
                ));
            }
            secrets.judge_token = input.judge_token.clone();
        }
        *self.config.lock().await = config.clone();
        *self.secrets.lock().await = secrets.clone();
        self.save().await?;
        if role == Role::Judge {
            let paths = AppPaths::resolve(&config.data_dir);
            paths.ensure()?;
            let plan = compose::judge_plan(&config, &input.judge_token)?;
            compose::write_plan(&paths.compose_dir, &plan, "judge-compose.yml")?;
            self.emit_task_message("task.first_run.starting_judge_container");
            let (tx, rx) = mpsc::unbounded_channel();
            let logger = self.spawn_task_logger(rx);
            let result = docker::compose_stream(
                &[
                    "-f".into(),
                    "judge-compose.yml".into(),
                    "-p".into(),
                    JUDGE_PROJECT_NAME.into(),
                    "up".into(),
                    "-d".into(),
                ],
                &paths.compose_dir,
                tx,
            )
            .await;
            let _ = tokio::time::timeout(Duration::from_secs(2), logger).await;
            result?;
            self.emit_task_message("task.first_run.judge_container_started");
            self.config.lock().await.wizard_completed = true;
            self.save().await?;
            return self.build_status().await;
        }
        self.start_server_stack(false).await?;
        if input.auto_local_judge {
            self.emit_task_message("task.first_run.using_bootstrap_token");
            let id = "judge-1".to_string();
            let concurrency = input.local_concurrency.max(1);
            let judge = LocalJudge {
                id: id.clone(),
                name: judge_name.clone(),
                concurrency,
                instances: 1,
                token_ref: id.clone(),
                token_id: None,
                container_name: compose::local_judge_container_name(&id),
            };
            let bootstrap_token = self.secrets.lock().await.bootstrap_token.clone();
            {
                let mut config = self.config.lock().await;
                config.local_judges.retain(|existing| existing.id != id);
                config.local_judges.push(judge);
            }
            {
                let mut secrets = self.secrets.lock().await;
                secrets.local_tokens.insert(id.clone(), bootstrap_token);
            }
            self.save().await?;
            let paths = self.write_server_plan().await?;
            let (tx, rx) = mpsc::unbounded_channel();
            let logger = self.spawn_task_logger(rx);
            let result = docker::start_stack_streamed(
                &paths.compose_dir,
                PROJECT_NAME,
                &[id],
                Some("judge"),
                tx,
            )
            .await;
            let _ = tokio::time::timeout(Duration::from_secs(2), logger).await;
            result?;
            self.emit_task_message("task.first_run.local_judge_started");
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        self.config.lock().await.wizard_completed = true;
        self.save().await?;
        self.build_status().await
    }

    pub async fn start_server(&self) -> Result<DeployStatus> {
        self.start_server_stack(true).await?;
        self.build_status().await
    }

    pub async fn stop_server(&self) -> Result<DeployStatus> {
        let paths = self.paths().await;
        docker::stop_stack(&paths.compose_dir, PROJECT_NAME).await?;
        *self.started_at.lock().await = None;
        self.sink.emit(DeployEvent::Stopped);
        self.build_status().await
    }

    pub async fn server_status(&self) -> Result<DeployStatus> {
        self.build_status().await
    }

    pub async fn add_judge(&self, input: AddJudgeInput) -> Result<AddJudgeResult> {
        let (config, _) = self.config_and_secrets().await;
        if config.role != Role::Server {
            return Err(AppError::new(
                "judge.wrong_role",
                "This node is a judge role and cannot add master server judges",
            ));
        }
        if input.name.trim().is_empty() {
            return Err(AppError::new(
                "judge.name_required",
                "Please enter a judge name",
            ));
        }
        if input.location != "local" && input.location != "remote" {
            return Err(AppError::new(
                "judge.invalid_location",
                "Location must be local or remote",
            )
            .with_param("location", input.location.clone()));
        }
        let mut token = input.token.trim().to_string();
        let mut token_id = None;
        if token.is_empty() {
            let client = self.admin_for().await?;
            let created = client.create_token(&input.name).await?;
            token = created.raw_token;
            token_id = Some(created.token.id);
        }
        if input.location == "local" {
            let id = self.next_local_judge_id().await;
            let judge = LocalJudge {
                id: id.clone(),
                name: input.name.clone(),
                concurrency: input.concurrency.max(1),
                instances: 1,
                token_ref: id.clone(),
                token_id,
                container_name: compose::local_judge_container_name(&id),
            };
            self.config.lock().await.local_judges.push(judge);
            self.secrets
                .lock()
                .await
                .local_tokens
                .insert(id.clone(), token);
            self.save().await?;
            let paths = self.write_server_plan().await?;
            docker::start_stack(
                &paths.compose_dir,
                PROJECT_NAME,
                std::slice::from_ref(&id),
                Some("judge"),
            )
            .await?;
            Ok(AddJudgeResult {
                location: "local".into(),
                id,
                access: None,
            })
        } else {
            let host = input.address.trim().to_string();
            if host.is_empty() {
                return Err(AppError::new(
                    "judge.address_required",
                    "Please enter the master server address",
                ));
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
            self.config.lock().await.remote_judges.push(remote);
            self.save().await?;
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

    pub async fn list_hgoj_versions(&self) -> Result<versions::VersionCatalog> {
        let config = self.config.lock().await.clone();
        let source = detect_hgoj_dir().or_else(|| config.hgoj_dir.as_deref().map(PathBuf::from));
        versions::list_versions(source.as_deref()).await
    }

    pub async fn prepare_version(&self, version: String) -> Result<VersionSelection> {
        let (mut config, _) = self.config_and_secrets().await;
        let version = version.trim().to_string();
        if version.is_empty() {
            return Err(AppError::new(
                "version.required",
                "Please select an HGOJ version",
            ));
        }
        versions::validate_tag(&version)?;
        if config.role == Role::Server {
            self.emit_task_message_params(
                "task.version.using_release_images",
                [("version".to_string(), json!(version))],
            );
        }
        config.image_tag = version.clone();
        config.image_mode = ImageMode::Release;
        *self.config.lock().await = config;
        self.save().await?;
        if self.config.lock().await.role == Role::Server {
            self.write_server_plan().await?;
        }
        Ok(VersionSelection {
            tag: version,
            source_dir: None,
            image_mode: ImageMode::Release,
        })
    }

    pub async fn restart_service(&self, service: String) -> Result<DeployStatus> {
        let paths = self.paths().await;
        docker::compose(
            &["-p".into(), PROJECT_NAME.into(), "restart".into(), service],
            &paths.compose_dir,
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
        *self.started_at.lock().await = Some(Instant::now());
        self.build_status().await
    }

    pub async fn restart_all(&self) -> Result<DeployStatus> {
        let paths = self.paths().await;
        docker::compose(
            &["-p".into(), PROJECT_NAME.into(), "restart".into()],
            &paths.compose_dir,
        )
        .await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
        *self.started_at.lock().await = Some(Instant::now());
        self.build_status().await
    }

    pub async fn remove_local_judge(&self, id: String) -> Result<DeployStatus> {
        let token_id = self
            .config
            .lock()
            .await
            .local_judges
            .iter()
            .find(|judge| judge.id == id)
            .and_then(|judge| judge.token_id);
        if let Some(token_id) = token_id {
            if let Ok(client) = self.admin_for().await {
                let _ = client.revoke_token(token_id).await;
            }
        }
        let paths = self.paths().await;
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
        self.config
            .lock()
            .await
            .local_judges
            .retain(|judge| judge.id != id);
        self.secrets.lock().await.local_tokens.remove(&id);
        self.save().await?;
        self.write_server_plan().await?;
        self.build_status().await
    }

    pub async fn admin_login(
        &self,
        username: String,
        password: String,
    ) -> Result<AdminLoginResult> {
        let username = username.trim().to_string();
        if username.is_empty() || password.is_empty() {
            return Err(AppError::new(
                "admin.credentials_required",
                "Enter the administrator username and password",
            ));
        }
        let config = self.config.lock().await.clone();
        let client = self
            .connect_admin_password(&config.server_url, &username, &password)
            .await?;
        self.remember_admin_session(&client).await;
        self.config.lock().await.admin.username = username.clone();
        self.secrets.lock().await.admin_password = password;
        self.save().await?;
        Ok(AdminLoginResult { username })
    }

    pub async fn start_browser_login(&self) -> Result<DeviceLoginStart> {
        let config = self.config.lock().await.clone();
        let os = match std::env::consts::OS {
            "macos" => "macOS",
            "windows" => "Windows",
            "linux" => "Linux",
            other => other,
        };
        let label = format!("HGOJ Deploy ({os})");
        AdminClient::device_start(&config.server_url, &label).await
    }

    pub async fn poll_browser_login(&self, device_code: String) -> Result<BrowserLoginPoll> {
        let config = self.config.lock().await.clone();
        match AdminClient::device_poll(&config.server_url, &device_code).await? {
            DeviceLoginPoll::Pending => Ok(BrowserLoginPoll {
                status: "pending".into(),
                username: None,
            }),
            DeviceLoginPoll::Approved(client) => {
                self.remember_admin_session(&client).await;
                Ok(BrowserLoginPoll {
                    status: "approved".into(),
                    username: client.user().map(str::to_string),
                })
            }
        }
    }

    pub async fn admin_logout(&self) -> Result<()> {
        *self.admin_session.lock().await = None;
        Ok(())
    }

    pub async fn admin_overview(&self) -> Result<JudgeOverview> {
        let client = self.admin_for().await?;
        client.overview().await
    }

    pub async fn admin_tokens(&self) -> Result<Vec<JudgeTokenInfo>> {
        let client = self.admin_for().await?;
        client.list_tokens().await
    }

    pub async fn admin_create_token(&self, name: String) -> Result<CreatedToken> {
        if name.trim().is_empty() {
            return Err(AppError::new(
                "admin.token_name_required",
                "Please enter a judge name first",
            ));
        }
        let client = self.admin_for().await?;
        client.create_token(&name).await
    }

    pub async fn admin_revoke_token(&self, id: i64) -> Result<()> {
        let client = self.admin_for().await?;
        client.revoke_token(id).await
    }

    pub async fn admin_disconnect_node(
        &self,
        node_id: String,
        reason: Option<String>,
    ) -> Result<()> {
        let client = self.admin_for().await?;
        client
            .disconnect_node(
                &node_id,
                reason.as_deref().unwrap_or("disconnected by operator"),
            )
            .await
    }

    pub async fn compose_preview(&self) -> Result<String> {
        let config = self.config.lock().await.clone();
        let mut redacted = Secrets {
            admin_password: "***".into(),
            db_password: "***".into(),
            bootstrap_token: "***".into(),
            judge_token: "***".into(),
            storage_encryption_key: "***".into(),
            rustfs_access_key: "***".into(),
            rustfs_secret_key: "***".into(),
            local_tokens: Default::default(),
        };
        for judge in &config.local_judges {
            redacted.local_tokens.insert(judge.id.clone(), "***".into());
        }
        let plan = if config.role == Role::Judge {
            compose::judge_plan(&config, "***")?
        } else {
            compose::server_plan(&config, &redacted)?
        };
        Ok(plan.yaml)
    }

    pub async fn get_service_env(&self, service: String) -> Result<Vec<ServiceEnvEntry>> {
        let svc = service.trim().to_ascii_lowercase();
        if !compose::is_editable_service(&svc) {
            return Err(AppError::new(
                "env.invalid_service",
                format!("Unsupported service for env editing: {svc}"),
            )
            .with_param("service", svc));
        }
        let (config, secrets) = self.config_and_secrets().await;
        Ok(compose::inspect_service_env(&config, &secrets, &svc))
    }

    pub async fn reveal_service_env_value(&self, service: String, key: String) -> Result<String> {
        let svc = service.trim().to_ascii_lowercase();
        if !compose::is_editable_service(&svc) {
            return Err(AppError::new(
                "env.invalid_service",
                format!("Unsupported service for env editing: {svc}"),
            )
            .with_param("service", svc));
        }
        let key = key.trim();
        let (config, secrets) = self.config_and_secrets().await;
        compose::effective_service_env_value(&config, &secrets, &svc, key).ok_or_else(|| {
            AppError::new(
                "env.not_found",
                format!("Environment variable not found: {key}"),
            )
            .with_param("key", key.to_string())
        })
    }

    pub async fn set_service_env(
        &self,
        service: String,
        key: String,
        value: String,
    ) -> Result<ConfigView> {
        let svc = service.trim().to_ascii_lowercase();
        if !compose::is_editable_service(&svc) {
            return Err(AppError::new(
                "env.invalid_service",
                format!("Unsupported service for env editing: {svc}"),
            )
            .with_param("service", svc));
        }
        let key = key.trim().to_string();
        if !crate::config::is_valid_env_key(&key) {
            return Err(AppError::new(
                "env.invalid_key",
                format!("Invalid environment variable name: {key}"),
            )
            .with_param("key", key));
        }
        {
            let mut config = self.config.lock().await;
            config
                .env_overrides
                .entry(svc)
                .or_default()
                .insert(key, value);
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn remove_service_env(&self, service: String, key: String) -> Result<ConfigView> {
        let svc = service.trim().to_ascii_lowercase();
        let key = key.trim();
        {
            let mut config = self.config.lock().await;
            if let Some(map) = config.env_overrides.get_mut(&svc) {
                map.remove(key);
                if map.is_empty() {
                    config.env_overrides.remove(&svc);
                }
            }
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn import_service_env(
        &self,
        service: String,
        raw_dotenv: String,
    ) -> Result<(ConfigView, usize)> {
        let svc = service.trim().to_ascii_lowercase();
        if !compose::is_editable_service(&svc) {
            return Err(AppError::new(
                "env.invalid_service",
                format!("Unsupported service for env editing: {svc}"),
            )
            .with_param("service", svc));
        }
        let pairs = compose::parse_dotenv(&raw_dotenv)?;
        let count = pairs.len();
        if count == 0 {
            return Ok((self.get_config().await?, 0));
        }
        {
            let mut config = self.config.lock().await;
            let entry = config.env_overrides.entry(svc).or_default();
            for (k, v) in pairs {
                entry.insert(k, v);
            }
        }
        self.save().await?;
        Ok((self.get_config().await?, count))
    }

    pub async fn reset_service_env(&self, service: String) -> Result<ConfigView> {
        let svc = service.trim().to_ascii_lowercase();
        {
            let mut config = self.config.lock().await;
            config.env_overrides.remove(&svc);
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn apply_service_env(&self, service: String) -> Result<DeployStatus> {
        let svc = service.trim().to_ascii_lowercase();
        if !compose::is_editable_service(&svc) {
            return Err(AppError::new(
                "env.invalid_service",
                format!("Unsupported service for env editing: {svc}"),
            )
            .with_param("service", svc));
        }
        let (config, secrets) = self.config_and_secrets().await;
        if config.role == Role::Judge {
            return self.start_judge().await;
        }
        let paths = self.write_server_plan().await?;
        self.emit_task_message_params("task.env.applying", [("service".to_string(), json!(svc))]);
        let (tx, rx) = mpsc::unbounded_channel();
        let logger = self.spawn_task_logger(rx);
        let result = if svc == "judge" {
            let ids: Vec<String> = config.local_judges.iter().map(|j| j.id.clone()).collect();
            if ids.is_empty() {
                Ok(())
            } else {
                docker::start_stack_streamed(
                    &paths.compose_dir,
                    PROJECT_NAME,
                    &ids,
                    Some("judge"),
                    tx,
                )
                .await
            }
        } else {
            docker::start_stack_streamed(
                &paths.compose_dir,
                PROJECT_NAME,
                std::slice::from_ref(&svc),
                None,
                tx,
            )
            .await
        };
        let _ = tokio::time::timeout(Duration::from_secs(2), logger).await;
        result?;
        if svc == "rustfs" {
            let _ = docker::ensure_rustfs_bucket(
                &paths.compose_dir,
                PROJECT_NAME,
                compose::RUSTFS_BUCKET,
            )
            .await;
        }
        if svc == "api" {
            self.emit_task_message("task.server.waiting_health");
            let _ = docker::wait_health(&config.server_url, 120).await;
            let _ = docker::seed_rustfs_storage_settings(
                &paths.compose_dir,
                PROJECT_NAME,
                &secrets,
                compose::RUSTFS_BUCKET,
                compose::RUSTFS_REGION,
            )
            .await;
        }
        self.emit_task_message("task.env.applied");
        self.build_status().await
    }

    pub async fn reset_wizard(&self) -> Result<ConfigView> {
        {
            let mut config = self.config.lock().await;
            config.wizard_completed = false;
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn clear_all_data(&self) -> Result<ConfigView> {
        self.stop_logs_inner().await;
        *self.admin_session.lock().await = None;
        *self.started_at.lock().await = None;

        let (paths, preserved_theme, preserved_language) = {
            let config = self.config.lock().await;
            (
                AppPaths::resolve(&config.data_dir),
                config.theme,
                config.language.clone(),
            )
        };
        let default_paths = AppPaths::resolve("");

        self.emit_task_message("task.reset.stopping_containers");
        let docker_status = docker::detect_docker().await;
        if docker_status.daemon_running {
            let (tx, mut rx) = mpsc::unbounded_channel();
            let sink = self.sink.clone();
            let forward = tokio::spawn(async move {
                while let Some(event) = rx.recv().await {
                    sink.emit(DeployEvent::TaskLog(event));
                }
            });
            let server_vols = [
                format!("{DOCKER_VOLUME_PREFIX}_pgdata"),
                format!("{DOCKER_VOLUME_PREFIX}_problem_data"),
                format!("{DOCKER_VOLUME_PREFIX}_asset_data"),
                format!("{DOCKER_VOLUME_PREFIX}_rustfs_data"),
            ];
            let vol_refs: Vec<&str> = server_vols.iter().map(String::as_str).collect();
            docker::purge_project_resources(
                &paths.compose_dir,
                PROJECT_NAME,
                None,
                &vol_refs,
                tx.clone(),
            )
            .await;
            docker::purge_project_resources(
                &paths.compose_dir,
                JUDGE_PROJECT_NAME,
                Some("judge-compose.yml"),
                &[],
                tx,
            )
            .await;
            let _ = forward.await;
        } else {
            self.emit_task_message("task.reset.docker_offline");
        }

        self.emit_task_message("task.reset.cleaning_files");
        for dir in [
            &paths.compose_dir,
            &paths.backups_dir,
            &paths.logs_dir,
            &paths.data_dir.join("sources"),
        ] {
            if dir.exists() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        for file in [&paths.config_file, &paths.secrets_file] {
            if file.exists() {
                let _ = std::fs::remove_file(file);
            }
        }
        if default_paths.config_file != paths.config_file && default_paths.config_file.exists() {
            let _ = std::fs::remove_file(&default_paths.config_file);
        }

        let target_paths = if paths.data_dir != default_paths.data_dir
            && std::env::var(crate::config::DATA_DIR_ENV).is_err()
        {
            // Keep explicit custom data dir empty and reset back to default dir for a clean start.
            default_paths
        } else {
            paths
        };
        target_paths.ensure()?;

        let mut fresh_config = DeployConfig {
            data_dir: target_paths.data_dir.to_string_lossy().into_owned(),
            theme: preserved_theme,
            language: preserved_language,
            wizard_completed: false,
            tip_dismissed: false,
            ..DeployConfig::default()
        };
        normalize_config(&mut fresh_config);
        let fresh_secrets = load_secrets(&target_paths.secrets_file)?;
        save_config(&target_paths.config_file, &fresh_config)?;
        save_secrets(&target_paths.secrets_file, &fresh_secrets)?;

        *self.config.lock().await = fresh_config;
        *self.secrets.lock().await = fresh_secrets;

        self.emit_task_message("task.reset.done");
        self.get_config().await
    }

    pub async fn set_ui_preferences(
        &self,
        theme: Option<ThemeMode>,
        language: Option<Option<String>>,
        tip_dismissed: Option<bool>,
    ) -> Result<ConfigView> {
        {
            let mut config = self.config.lock().await;
            if let Some(theme) = theme {
                config.theme = theme;
            }
            if let Some(language) = language {
                config.language = language;
            }
            if let Some(tip_dismissed) = tip_dismissed {
                config.tip_dismissed = tip_dismissed;
            }
        }
        self.save().await?;
        self.get_config().await
    }

    pub async fn backup_now(&self) -> Result<BackupInfo> {
        let paths = self.paths().await;
        backup::create_backup(&paths.compose_dir, PROJECT_NAME, &paths.backups_dir).await
    }

    pub async fn list_backups(&self) -> Result<Vec<BackupInfo>> {
        let paths = self.paths().await;
        backup::list_backups(&paths.backups_dir)
    }

    pub async fn restore_backup(&self, path: String) -> Result<()> {
        let paths = self.paths().await;
        if path.trim().is_empty() || !Path::new(&path).is_file() {
            return Err(
                AppError::new("backup.file_not_found", "Backup file was not found")
                    .with_param("path", path.clone())
                    .with_detail(path),
            );
        }
        backup::restore_backup(&paths.compose_dir, PROJECT_NAME, Path::new(&path)).await
    }

    pub async fn delete_backup(&self, path: String) -> Result<()> {
        let paths = self.paths().await;
        if path.trim().is_empty() || !Path::new(&path).is_file() {
            return Err(
                AppError::new("backup.file_not_found", "Backup file was not found")
                    .with_param("path", path.clone())
                    .with_detail(path),
            );
        }
        backup::delete_backup(&paths.backups_dir, Path::new(&path))
    }

    pub async fn start_logs(&self) -> Result<()> {
        self.stop_logs_inner().await;
        let paths = self.paths().await;
        let role = self.config.lock().await.role;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (line_tx, mut line_rx) = mpsc::channel::<String>(256);
        let (file, project) = if role == Role::Judge {
            (Some("judge-compose.yml".to_string()), JUDGE_PROJECT_NAME)
        } else {
            (None, PROJECT_NAME)
        };
        let sink = self.sink.clone();
        let task = tokio::spawn(async move {
            if let Err(error) = docker::logs_follow(
                paths.compose_dir.clone(),
                project.to_string(),
                file,
                line_tx,
                shutdown_rx,
            )
            .await
            {
                sink.emit(DeployEvent::LogError(error.into_payload()));
            }
        });
        let sink_for_emit = self.sink.clone();
        tokio::spawn(async move {
            while let Some(line) = line_rx.recv().await {
                sink_for_emit.emit(DeployEvent::Log(line));
            }
        });
        *self.logs.lock().await = Some(LogHandle {
            shutdown: shutdown_tx,
            task,
        });
        Ok(())
    }

    async fn stop_logs_inner(&self) {
        let handle = {
            let mut guard = self.logs.lock().await;
            guard.take()
        };
        if let Some(handle) = handle {
            let _ = handle.shutdown.send(true);
            let _ = handle.task.await;
        }
    }

    pub async fn stop_logs(&self) -> Result<()> {
        self.stop_logs_inner().await;
        Ok(())
    }

    pub async fn start_judge(&self) -> Result<DeployStatus> {
        let (config, secrets) = self.config_and_secrets().await;
        if config.judge.server_url.trim().is_empty() || secrets.judge_token.trim().is_empty() {
            return Err(AppError::new(
                "judge.missing_credentials",
                "Please enter the master server URL and token first",
            ));
        }
        let paths = AppPaths::resolve(&config.data_dir);
        paths.ensure()?;
        let plan = compose::judge_plan(&config, &secrets.judge_token)?;
        compose::write_plan(&paths.compose_dir, &plan, "judge-compose.yml")?;
        let (tx, rx) = mpsc::unbounded_channel();
        let logger = self.spawn_task_logger(rx);
        self.emit_task_message("task.judge.starting_judge_container");
        let result = docker::compose_stream(
            &[
                "-f".into(),
                "judge-compose.yml".into(),
                "-p".into(),
                JUDGE_PROJECT_NAME.into(),
                "up".into(),
                "-d".into(),
            ],
            &paths.compose_dir,
            tx,
        )
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(2), logger).await;
        result?;
        self.build_status().await
    }

    pub async fn stop_judge(&self) -> Result<DeployStatus> {
        let paths = self.paths().await;
        let _ = docker::compose(
            &[
                "-f".into(),
                "judge-compose.yml".into(),
                "-p".into(),
                JUDGE_PROJECT_NAME.into(),
                "down".into(),
            ],
            &paths.compose_dir,
        )
        .await;
        self.sink.emit(DeployEvent::Stopped);
        self.build_status().await
    }

    /// Called when the sidecar is shutting down (stdin EOF/SIGTERM).
    pub async fn shutdown(&self) {
        self.stop_logs_inner().await;
    }
}

fn login_credentials_mismatch(error: AppError) -> AppError {
    AppError::new(
        "admin.password_mismatch",
        "Administrator credentials do not match the account in the existing HGOJ data volume. Use the original administrator password, or if this is a fresh environment remove the volume and retry.",
    )
    .with_param("volume", format!("{PROJECT_NAME}_pgdata"))
    .with_detail(error.message().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct RecordingSink {
        events: StdMutex<Vec<DeployEvent>>,
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: DeployEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    #[test]
    fn initialize_reports_protocol_and_sidecar_version() {
        let result = initialize_result();
        assert_eq!(result.protocol_version, PROTOCOL_VERSION);
        assert_eq!(result.sidecar_version, APP_VERSION);
    }

    #[tokio::test]
    async fn validation_errors_use_stable_codes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        // First-run judge credentials are validated before any Docker work.
        let error = state
            .first_run(FirstRunInput {
                role: Role::Judge,
                port: 28080,
                data_dir: dir.path().to_string_lossy().into_owned(),
                admin_username: "admin".into(),
                admin_email: "admin@example.com".into(),
                admin_password: "password123".into(),
                auto_local_judge: false,
                local_concurrency: 4,
                judge_server_url: String::new(),
                judge_token: String::new(),
                judge_name: "judge".into(),
                judge_concurrency: 2,
                version: Some("v3.23.0".into()),
                custom_images: None,
                image_platform: None,
            })
            .await
            .expect_err("missing judge credentials");
        assert_eq!(error.code(), "judge.missing_credentials");

        let error = state
            .add_judge(AddJudgeInput {
                location: "remote".into(),
                name: String::new(),
                address: String::new(),
                token: String::new(),
                concurrency: 2,
            })
            .await
            .expect_err("missing judge name");
        assert_eq!(error.code(), "judge.name_required");

        let error = state
            .prepare_version("   ".into())
            .await
            .expect_err("missing version");
        assert_eq!(error.code(), "version.required");

        let error = state
            .restore_backup("/nonexistent/backup.sql".into())
            .await
            .expect_err("missing backup");
        assert_eq!(error.code(), "backup.file_not_found");
    }

    #[tokio::test]
    async fn config_view_and_save_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        let view = state.get_config().await.expect("config");
        assert!(view
            .config
            .data_dir
            .ends_with(dir.path().file_name().unwrap().to_str().unwrap()));
        let mut config = view.config.clone();
        config.port = 28080;
        let updated = state
            .save_config(config, Some("secret-pass".into()), Some("judge-tok".into()))
            .await
            .expect("save");
        assert_eq!(updated.config.port, 28080);
        assert!(updated.admin_password_set);
        let (_, secrets) = state.config_and_secrets().await;
        assert_eq!(secrets.admin_password, "secret-pass");
        assert_eq!(secrets.judge_token, "judge-tok");
    }

    #[tokio::test]
    async fn shutdown_stops_logs_without_panicking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        state.shutdown().await;
        assert!(state.logs.lock().await.is_none());
    }

    #[tokio::test]
    async fn compose_preview_redacts_secrets() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        let (_, secrets) = state.config_and_secrets().await;
        let yaml = state.compose_preview().await.expect("compose preview");
        assert!(yaml.contains("name: hgoj-deploy"));
        assert!(yaml.contains("rustfs:"));
        assert!(yaml.contains("STORAGE_BACKEND: s3"));
        assert!(yaml.contains("S3_PROVIDER: rustfs"));
        assert!(yaml.contains("S3_ENDPOINT: http://rustfs:9000"));
        assert!(yaml.contains("S3_BUCKET: hgoj-assets"));
        assert!(!yaml.contains(&secrets.db_password));
        assert!(!yaml.contains(&secrets.bootstrap_token));
        assert!(!yaml.contains(&secrets.storage_encryption_key));
        assert!(!yaml.contains(&secrets.rustfs_access_key));
        assert!(!yaml.contains(&secrets.rustfs_secret_key));
    }

    #[tokio::test]
    async fn ui_preferences_and_reset_wizard_persist() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        {
            let mut cfg = state.config.lock().await;
            cfg.wizard_completed = true;
        }
        state.save().await.expect("save");
        let view = state
            .set_ui_preferences(Some(ThemeMode::Dark), Some(Some("en".into())), Some(true))
            .await
            .expect("prefs");
        assert_eq!(view.config.theme, ThemeMode::Dark);
        assert_eq!(view.config.language.as_deref(), Some("en"));
        assert!(view.config.tip_dismissed);
        let reset = state.reset_wizard().await.expect("reset");
        assert!(!reset.config.wizard_completed);
    }

    #[tokio::test]
    async fn delete_backup_enforces_backup_dir_boundary() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        let paths = state.paths().await;
        let good = paths.backups_dir.join("hgoj-test.sql");
        std::fs::write(&good, "-- sql").expect("write good");
        let outside = dir.path().join("outside.sql");
        std::fs::write(&outside, "-- outside").expect("write outside");

        let err = state
            .delete_backup(outside.to_string_lossy().into_owned())
            .await
            .expect_err("reject outside backup");
        assert_eq!(err.code(), "backup.file_not_found");
        assert!(outside.exists());

        state
            .delete_backup(good.to_string_lossy().into_owned())
            .await
            .expect("delete valid backup");
        assert!(!good.exists());
    }

    #[tokio::test]
    async fn clear_all_data_resets_config_secrets_and_managed_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::env::set_var(
            crate::config::DATA_DIR_ENV,
            dir.path().to_string_lossy().as_ref(),
        );
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");
        let paths = state.paths().await;
        let old_db_password = state.secrets.lock().await.db_password.clone();

        {
            let mut cfg = state.config.lock().await;
            cfg.wizard_completed = true;
            cfg.port = 28080;
            cfg.theme = ThemeMode::Dark;
            cfg.language = Some("en".into());
            cfg.tip_dismissed = true;
        }
        state.save().await.expect("save");
        std::fs::write(paths.backups_dir.join("old.sql"), "-- old").expect("write backup");
        std::fs::write(paths.compose_dir.join("docker-compose.yml"), "name: test")
            .expect("write compose");
        let unrelated = dir.path().join("user-note.txt");
        std::fs::write(&unrelated, "keep me").expect("write unrelated");

        let view = state.clear_all_data().await.expect("clear all data");
        assert!(!view.config.wizard_completed);
        assert_eq!(view.config.port, 8080);
        assert_eq!(view.config.theme, ThemeMode::Dark);
        assert_eq!(view.config.language.as_deref(), Some("en"));
        assert!(!view.config.tip_dismissed);
        assert!(!view.admin_password_set);
        assert!(!paths.backups_dir.join("old.sql").exists());
        assert!(!paths.compose_dir.join("docker-compose.yml").exists());
        assert!(unrelated.exists(), "must not delete unrelated user files");
        let new_db_password = state.secrets.lock().await.db_password.clone();
        assert_ne!(old_db_password, new_db_password);
        std::env::remove_var(crate::config::DATA_DIR_ENV);
    }

    #[tokio::test]
    async fn service_env_overrides_merge_import_and_reset() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::with_data_dir(dir.path().to_path_buf(), sink)
            .await
            .expect("state");

        state
            .set_service_env(
                "api".into(),
                "RUST_LOG".into(),
                "debug,hgoj_api=trace".into(),
            )
            .await
            .expect("set env");
        let (_, imported) = state
            .import_service_env(
                "api".into(),
                "# comment\nCOOKIE_SECURE=true\nexport SMTP_HOST=\"smtp.example.com\"\n".into(),
            )
            .await
            .expect("import dotenv");
        assert_eq!(imported, 2);

        let entries = state.get_service_env("api".into()).await.expect("inspect");
        let rust_log = entries
            .iter()
            .find(|e| e.key == "RUST_LOG")
            .expect("RUST_LOG");
        assert!(rust_log.overridden);
        assert_eq!(rust_log.value, "debug,hgoj_api=trace");
        let smtp = entries
            .iter()
            .find(|e| e.key == "SMTP_HOST")
            .expect("SMTP_HOST");
        assert!(smtp.overridden);
        assert_eq!(smtp.value, "smtp.example.com");
        let db_url = entries
            .iter()
            .find(|e| e.key == "DATABASE_URL")
            .expect("DATABASE_URL");
        assert!(!db_url.overridden);
        assert!(db_url.sensitive);
        assert_eq!(db_url.value, "••••••");
        let revealed_db = state
            .reveal_service_env_value("api".into(), "DATABASE_URL".into())
            .await
            .expect("reveal");
        assert!(revealed_db.starts_with("postgres://hgoj:"));
        assert_ne!(revealed_db, "••••••");
        let revealed_log = state
            .reveal_service_env_value("api".into(), "RUST_LOG".into())
            .await
            .expect("reveal overridden");
        assert_eq!(revealed_log, "debug,hgoj_api=trace");

        let yaml = state.compose_preview().await.expect("preview");
        assert!(yaml.contains("RUST_LOG: debug,hgoj_api=trace"));
        assert!(yaml.contains("COOKIE_SECURE: 'true'") || yaml.contains("COOKIE_SECURE: \"true\""));
        assert!(yaml.contains("SMTP_HOST: smtp.example.com"));

        state
            .remove_service_env("api".into(), "SMTP_HOST".into())
            .await
            .expect("remove");
        let after_rm = state.get_service_env("api".into()).await.expect("inspect");
        assert!(!after_rm.iter().any(|e| e.key == "SMTP_HOST"));

        state.reset_service_env("api".into()).await.expect("reset");
        let after_reset = state.get_service_env("api".into()).await.expect("inspect");
        assert!(!after_reset.iter().any(|e| e.overridden));
    }
}
