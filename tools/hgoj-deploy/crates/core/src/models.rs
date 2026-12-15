use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::ErrorPayload;

pub const CONFIG_VERSION: u32 = 1;
pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_IMAGE_TAG: &str = "v3.23.0";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DOCKER_VOLUME_PREFIX: &str = "hgoj-deploy";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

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
    Build,
    #[default]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_code: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub detail_params: BTreeMap<String, String>,
}

impl EnvironmentCheck {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        level: CheckLevel,
        detail: impl Into<String>,
    ) -> Self {
        let id = id.into();
        Self {
            label_code: Some(format!("doctor.{id}.label")),
            id,
            label: label.into(),
            level,
            detail: detail.into(),
            detail_code: None,
            detail_params: BTreeMap::new(),
        }
    }

    pub fn with_detail_code(mut self, code: impl Into<String>) -> Self {
        self.detail_code = Some(code.into());
        self
    }

    pub fn with_detail_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.detail_params.insert(key.into(), value.into());
        self
    }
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
            name: "Local Judge".into(),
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
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default)]
    pub tip_dismissed: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env_overrides: BTreeMap<String, BTreeMap<String, String>>,
}

impl Default for DeployConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            role: Role::Server,
            port: 8080,
            data_dir: String::new(),
            hgoj_dir: None,
            image_mode: ImageMode::Release,
            image_tag: DEFAULT_IMAGE_TAG.into(),
            image_platform: None,
            custom_images: CustomImages::default(),
            server_url: String::new(),
            admin: AdminConfig::default(),
            server: ServerConfig::default(),
            judge: JudgeConfig::default(),
            local_judges: Vec::new(),
            remote_judges: Vec::new(),
            wizard_completed: false,
            theme: ThemeMode::System,
            language: None,
            tip_dismissed: false,
            env_overrides: BTreeMap::new(),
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
    #[serde(default)]
    pub storage_encryption_key: String,
    #[serde(default)]
    pub rustfs_access_key: String,
    #[serde(default)]
    pub rustfs_secret_key: String,
    pub local_tokens: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceEnvEntry {
    pub key: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    pub overridden: bool,
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    pub config: DeployConfig,
    pub admin_password_set: bool,
    pub local_token_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstRunInput {
    #[serde(default)]
    pub role: Role,
    pub port: u16,
    #[serde(default)]
    pub data_dir: String,
    #[serde(default)]
    pub admin_username: String,
    #[serde(default)]
    pub admin_email: String,
    #[serde(default)]
    pub admin_password: String,
    #[serde(default)]
    pub auto_local_judge: bool,
    #[serde(default)]
    pub local_concurrency: u8,
    #[serde(default)]
    pub judge_server_url: String,
    #[serde(default)]
    pub judge_token: String,
    #[serde(default)]
    pub judge_name: String,
    #[serde(default)]
    pub judge_concurrency: u8,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub custom_images: Option<CustomImages>,
    #[serde(default)]
    pub image_platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddJudgeInput {
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub concurrency: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessInfo {
    pub name: String,
    pub address: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddJudgeResult {
    pub location: String,
    pub id: String,
    #[serde(default)]
    pub access: Option<AccessInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminLoginResult {
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLoginPoll {
    pub status: String,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSelection {
    pub tag: String,
    #[serde(default)]
    pub source_dir: Option<String>,
    pub image_mode: ImageMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub protocol_version: u32,
    pub sidecar_version: String,
}

/// Structured progress output for first-run, start/stop, version switches and
/// judge operations. `Message` entries are localized by the native client via
/// the `code` key; `Raw` entries keep Docker/service output verbatim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TaskLogEvent {
    Message {
        code: String,
        #[serde(default)]
        params: BTreeMap<String, serde_json::Value>,
    },
    Raw {
        line: String,
    },
}

impl TaskLogEvent {
    pub fn message(code: impl Into<String>) -> Self {
        Self::Message {
            code: code.into(),
            params: BTreeMap::new(),
        }
    }

    pub fn message_with(
        code: impl Into<String>,
        params: impl IntoIterator<Item = (String, serde_json::Value)>,
    ) -> Self {
        Self::Message {
            code: code.into(),
            params: params.into_iter().collect(),
        }
    }

    pub fn raw(line: impl Into<String>) -> Self {
        Self::Raw { line: line.into() }
    }
}

#[derive(Debug, Clone)]
pub enum DeployEvent {
    Log(String),
    LogError(ErrorPayload),
    TaskLog(TaskLogEvent),
    Stopped,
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
    #[serde(default)]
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
    #[serde(default)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_uses_native_baseline_tag() {
        let config = DeployConfig::default();
        assert_eq!(config.image_tag, "v3.23.0");
        assert_eq!(config.port, 8080);
        assert_eq!(config.image_mode, ImageMode::Release);
    }

    #[test]
    fn structured_task_events_serialize_as_tagged_objects() {
        let message = TaskLogEvent::message_with(
            "task.server.starting_compose",
            [(
                "services".to_string(),
                serde_json::json!("postgres / redis / api / web"),
            )],
        );
        let value = serde_json::to_value(&message).expect("json");
        assert_eq!(value["kind"], "message");
        assert_eq!(value["code"], "task.server.starting_compose");
        assert_eq!(value["params"]["services"], "postgres / redis / api / web");

        let raw = TaskLogEvent::raw("api-1  | ready");
        let value = serde_json::to_value(raw).expect("json");
        assert_eq!(value["kind"], "raw");
        assert_eq!(value["line"], "api-1  | ready");
    }

    #[test]
    fn request_and_response_structs_use_camel_case() {
        let input = FirstRunInput {
            role: Role::Judge,
            port: 28080,
            data_dir: "/tmp/x".into(),
            admin_username: "admin".into(),
            admin_email: "admin@example.com".into(),
            admin_password: "pw".into(),
            auto_local_judge: true,
            local_concurrency: 4,
            judge_server_url: "http://127.0.0.1:28080".into(),
            judge_token: "tok".into(),
            judge_name: "judge".into(),
            judge_concurrency: 2,
            version: Some("v3.23.0".into()),
            custom_images: None,
            image_platform: None,
        };
        let value = serde_json::to_value(&input).expect("json");
        assert_eq!(value["adminUsername"], "admin");
        assert_eq!(value["role"], "judge");
        assert_eq!(value["judgeConcurrency"], 2);
    }

    #[test]
    fn config_deserializes_missing_optional_fields() {
        let mut value = serde_json::to_value(DeployConfig::default()).expect("json");
        let object = value.as_object_mut().expect("object");
        object.remove("hgojDir");
        object.remove("imagePlatform");
        object.remove("customImages");
        let config: DeployConfig = serde_json::from_value(value).expect("config");
        assert!(config.hgoj_dir.is_none());
        assert!(config.image_platform.is_none());
        assert!(!config.custom_images.all_set());
    }
}
