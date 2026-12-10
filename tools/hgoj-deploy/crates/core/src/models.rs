use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Server,
    Judge,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImageMode {
    #[default]
    Build,
    Release,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckLevel {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentCheck {
    pub id: String,
    pub label: String,
    pub level: CheckLevel,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminConfig {
    pub username: String,
    pub email: String,
    pub remember: bool,
}

impl Default for AdminConfig {
    fn default() -> Self {
        Self {
            username: "admin".into(),
            email: "admin@example.com".into(),
            remember: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub bind_addr: String,
    pub auto_local_judge: bool,
    pub local_judge_concurrency: u8,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0".into(),
            auto_local_judge: true,
            local_judge_concurrency: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeConfig {
    pub name: String,
    pub server_url: String,
    pub instances: u8,
    pub concurrency: u8,
    pub auto_reconnect: bool,
}

impl Default for JudgeConfig {
    fn default() -> Self {
        Self {
            name: "本机判题".into(),
            server_url: String::new(),
            instances: 1,
            concurrency: 4,
            auto_reconnect: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalJudge {
    pub id: String,
    pub name: String,
    pub concurrency: u8,
    pub instances: u8,
    pub token_ref: String,
    pub token_id: Option<i64>,
    pub container_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteJudge {
    pub id: String,
    pub name: String,
    pub host: String,
    pub concurrency: u8,
    pub status: String,
    pub version: String,
    pub node_id: String,
    pub token_id: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomImages {
    #[serde(default)]
    pub api: Option<String>,
    #[serde(default)]
    pub judge: Option<String>,
    #[serde(default)]
    pub web: Option<String>,
}

impl CustomImages {
    pub fn all_set(&self) -> bool {
        self.api.is_some() && self.judge.is_some() && self.web.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployConfig {
    pub version: u32,
    pub role: Role,
    pub port: u16,
    pub data_dir: String,
    pub hgoj_dir: Option<String>,
    pub image_mode: ImageMode,
    pub image_tag: String,
    #[serde(default)]
    pub image_platform: Option<String>,
    #[serde(default)]
    pub custom_images: CustomImages,
    pub server_url: String,
    pub admin: AdminConfig,
    pub server: ServerConfig,
    pub judge: JudgeConfig,
    pub local_judges: Vec<LocalJudge>,
    pub remote_judges: Vec<RemoteJudge>,
    pub wizard_completed: bool,
}

impl Default for DeployConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            role: Role::Server,
            port: 8080,
            data_dir: String::new(),
            hgoj_dir: None,
            image_mode: ImageMode::Build,
            image_tag: "v3.16.3".into(),
            image_platform: None,
            custom_images: CustomImages::default(),
            server_url: String::new(),
            admin: AdminConfig::default(),
            server: ServerConfig::default(),
            judge: JudgeConfig::default(),
            local_judges: Vec::new(),
            remote_judges: Vec::new(),
            wizard_completed: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Secrets {
    pub admin_password: String,
    pub db_password: String,
    pub bootstrap_token: String,
    pub judge_token: String,
    pub local_tokens: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStatus {
    pub available: bool,
    pub daemon_running: bool,
    pub version: String,
    pub compose_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub service: String,
    pub state: String,
    pub health: String,
    pub image: String,
    pub ports: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackStatus {
    pub running: bool,
    pub services: Vec<ServiceStatus>,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalJudgeView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub concurrency: u8,
    pub instances: u8,
    pub container_name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployStatus {
    pub docker: DockerStatus,
    pub stack: StackStatus,
    pub local_judges: Vec<LocalJudgeView>,
    pub admin_logged_in: bool,
    pub server_url: String,
    pub lan_url: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct JudgeTokenInfo {
    pub id: i64,
    pub name: String,
    pub token_prefix: String,
    pub is_active: bool,
    pub last_used_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct CreatedToken {
    pub token: JudgeTokenInfo,
    pub raw_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct JudgeNodeInfo {
    pub node_id: String,
    pub display_name: String,
    pub hostname: String,
    pub ip: String,
    pub version: String,
    pub status: String,
    pub admin_draining: bool,
    pub max_concurrency: i32,
    pub active_jobs: i32,
    pub last_heartbeat_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct JudgeOverview {
    pub nodes_online: usize,
    pub nodes_draining: usize,
    pub nodes_offline: usize,
    pub total_concurrency: i32,
    pub active_slots: i32,
    pub nodes: Vec<JudgeNodeInfo>,
    pub generated_at: String,
}
