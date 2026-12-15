use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    actions, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyBinding,
    PathPromptOptions, Render, ScrollHandle, SharedString, Task, Window,
};
use hgoj_deploy_core::admin::DeviceLoginStart;
use hgoj_deploy_core::config::default_data_dir;
use hgoj_deploy_core::doctor::PortCheck;
use hgoj_deploy_core::models::{
    AddJudgeInput, AdminConfig, BackupInfo, ConfigView, CustomImages, DeployConfig, DeployEvent,
    DeployStatus, EnvironmentCheck, FirstRunInput, ImageMode, JudgeConfig, JudgeOverview,
    JudgeTokenInfo, RemoteJudge, Role, ServiceEnvEntry, TaskLogEvent, ThemeMode,
};
use hgoj_deploy_core::service::AppState;
use hgoj_deploy_core::versions::HgojVersion;
use hgoj_deploy_core::{AppError, ErrorPayload};
use serde_json::Value;

use crate::bus::{ServiceRuntime, UiMessage};
use crate::i18n::{
    apply_saved_lang, error_text, format_bytes, format_clock, format_relative, format_short_clock,
    format_timestamp, format_uptime, lang, lang_code, pick, port_reason_text, strip_ansi,
    task_text, toggle_lang, versions_equal, zh_en, Lang,
};
use crate::input::TextInput;
use crate::ui::{Tone, UiThemeGlobal};

#[path = "views/mod.rs"]
mod views;

actions!(
    hgoj_app,
    [
        Nav1,
        Nav2,
        Nav3,
        Nav4,
        Nav5,
        Nav6,
        OpenSettings,
        RefreshAll,
        CloseOverlay,
        QuitApp,
        OpenSite,
        HideApp,
    ]
);

pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-1", Nav1, None),
        KeyBinding::new("ctrl-1", Nav1, None),
        KeyBinding::new("cmd-2", Nav2, None),
        KeyBinding::new("ctrl-2", Nav2, None),
        KeyBinding::new("cmd-3", Nav3, None),
        KeyBinding::new("ctrl-3", Nav3, None),
        KeyBinding::new("cmd-4", Nav4, None),
        KeyBinding::new("ctrl-4", Nav4, None),
        KeyBinding::new("cmd-5", Nav5, None),
        KeyBinding::new("ctrl-5", Nav5, None),
        KeyBinding::new("cmd-6", Nav6, None),
        KeyBinding::new("ctrl-6", Nav6, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("cmd-r", RefreshAll, None),
        KeyBinding::new("ctrl-r", RefreshAll, None),
        KeyBinding::new("escape", CloseOverlay, None),
        KeyBinding::new("cmd-q", QuitApp, None),
    ]);
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum AdvancedTab {
    ConfigJson,
    ComposeYaml,
}

type ConfirmCallback = Box<dyn FnOnce(&mut AppRoot, &mut Context<AppRoot>)>;

struct ConfirmDialog {
    title: String,
    message: String,
    warning: Option<String>,
    confirm_label: String,
    danger: bool,
    on_confirm: Option<ConfirmCallback>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ViewId {
    Overview,
    Services,
    Judges,
    Logs,
    Backups,
    Settings,
}

impl ViewId {
    pub fn title(self) -> String {
        match self {
            ViewId::Overview => pick("概览", "Overview"),
            ViewId::Services => pick("服务", "Services"),
            ViewId::Judges => pick("判题机", "Judges"),
            ViewId::Logs => pick("日志", "Logs"),
            ViewId::Backups => pick("备份", "Backups"),
            ViewId::Settings => pick("设置", "Settings"),
        }
    }

    pub fn subtitle(self, role: Role) -> String {
        match self {
            ViewId::Overview => {
                if role == Role::Server {
                    pick(
                        "本机比赛服务与运行状态",
                        "Local contest service and runtime status",
                    )
                } else {
                    pick(
                        "本机判题机与主控端连接状态",
                        "Local judge node and master connection",
                    )
                }
            }
            ViewId::Services => pick(
                "查看与重启每个容器服务",
                "Inspect and restart each container",
            ),
            ViewId::Judges => pick("本机判题与远程判题机", "Local and remote judge workers"),
            ViewId::Logs => pick("实时日志、筛选与导出", "Live logs, filtering and export"),
            ViewId::Backups => pick(
                "保护比赛数据，赛前建议创建一次",
                "Protect contest data with backups",
            ),
            ViewId::Settings => pick(
                "网络、判题规模、管理员、版本与高级",
                "Network, judges, admin, versions and advanced",
            ),
        }
    }

    fn visible_for(self, role: Role) -> bool {
        match self {
            ViewId::Services | ViewId::Backups => role == Role::Server,
            _ => true,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum JudgeLocation {
    Local,
    Remote,
}

impl JudgeLocation {
    fn as_str(self) -> &'static str {
        match self {
            JudgeLocation::Local => "local",
            JudgeLocation::Remote => "remote",
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
}

impl LogLevel {
    fn label(self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Debug => "DEBUG",
        }
    }
}

#[derive(Clone)]
enum CreationLog {
    Raw(String),
    Message {
        code: String,
        params: BTreeMap<String, Value>,
    },
}

impl CreationLog {
    fn display(&self) -> String {
        match self {
            CreationLog::Raw(line) => line.clone(),
            CreationLog::Message { code, params } => task_text(&TaskLogEvent::Message {
                code: code.clone(),
                params: params.clone(),
            }),
        }
    }
}

#[derive(Clone)]
struct LogLine {
    time: String,
    service: String,
    level: LogLevel,
    message: String,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum StepState {
    Pending,
    Active,
    Done,
    Error,
}

struct TaskStep {
    label: String,
    state: StepState,
}

struct BusyState {
    title: String,
    steps: Vec<TaskStep>,
    running: bool,
    done: bool,
    error: Option<ErrorPayload>,
    last_advance: Instant,
    close_at: Option<Instant>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ToastKind {
    Ok,
    Err,
    Info,
}

struct Toast {
    message: String,
    kind: ToastKind,
    expires: Instant,
}

struct EventEntry {
    time: String,
    text: String,
    tone: Tone,
}

struct WizardState {
    step: u8,
    role: Role,
    checks: Vec<EnvironmentCheck>,
    checks_loading: bool,
    checks_error: String,
    port_check: Option<PortCheck>,
    port_checking: bool,
    validation_error: String,
    running: bool,
    done: bool,
    error: Option<ErrorPayload>,
    progress_index: usize,
    progress_last_at: Instant,
    started_at: Option<Instant>,
    elapsed_secs: u64,
    auto_local_judge: bool,
    local_concurrency: u8,
    judge_concurrency: u8,
    image_platform: String,
}

struct Inputs {
    port: Entity<TextInput>,
    bind_addr: Entity<TextInput>,
    server_url: Entity<TextInput>,
    data_dir: Entity<TextInput>,
    admin_username: Entity<TextInput>,
    admin_email: Entity<TextInput>,
    admin_password: Entity<TextInput>,
    judge_server_url: Entity<TextInput>,
    judge_token: Entity<TextInput>,
    judge_name: Entity<TextInput>,
    version: Entity<TextInput>,
    custom_api: Entity<TextInput>,
    custom_judge: Entity<TextInput>,
    custom_web: Entity<TextInput>,
    add_judge_name: Entity<TextInput>,
    add_judge_address: Entity<TextInput>,
    add_judge_token: Entity<TextInput>,
    token_name: Entity<TextInput>,
    logs_search: Entity<TextInput>,
    env_key: Entity<TextInput>,
    env_value: Entity<TextInput>,
    env_search: Entity<TextInput>,
}

impl Inputs {
    fn new(cx: &mut Context<AppRoot>) -> Self {
        let default_dir = default_data_dir().to_string_lossy().into_owned();
        let input =
            |cx: &mut Context<AppRoot>, placeholder: String, initial: &str, secure: bool| {
                cx.new(|cx| TextInput::new(placeholder, initial.to_string(), secure, cx))
            };
        Self {
            port: input(cx, pick("8080", "8080"), "8080", false),
            bind_addr: input(cx, pick("0.0.0.0", "0.0.0.0"), "0.0.0.0", false),
            server_url: input(
                cx,
                pick("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
                "http://127.0.0.1:8080",
                false,
            ),
            data_dir: input(cx, pick("数据目录", "Data directory"), &default_dir, false),
            admin_username: input(
                cx,
                pick("管理员用户名", "Administrator username"),
                "admin",
                false,
            ),
            admin_email: input(
                cx,
                pick("管理员邮箱", "Administrator email"),
                "admin@example.com",
                false,
            ),
            admin_password: input(cx, pick("至少 8 位", "At least 8 characters"), "", true),
            judge_server_url: input(
                cx,
                pick("http://主控端IP:8080", "http://master-ip:8080"),
                "http://127.0.0.1:8080",
                false,
            ),
            judge_token: input(cx, pick("粘贴判题令牌", "Paste judge token"), "", true),
            judge_name: input(cx, pick("本机判题", "Local Judge"), "", false),
            version: input(cx, pick("HGOJ 版本", "HGOJ version"), "v3.23.0", false),
            custom_api: input(
                cx,
                pick("API 镜像（可选）", "API image (optional)"),
                "",
                false,
            ),
            custom_judge: input(
                cx,
                pick("判题镜像（可选）", "Judge image (optional)"),
                "",
                false,
            ),
            custom_web: input(
                cx,
                pick("Web 镜像（可选）", "Web image (optional)"),
                "",
                false,
            ),
            add_judge_name: input(cx, pick("判题机名称", "Judge name"), "", false),
            add_judge_address: input(cx, pick("API 地址", "API address"), "", false),
            add_judge_token: input(cx, pick("粘贴令牌", "Paste token"), "", true),
            token_name: input(cx, pick("令牌名称", "Token name"), "", false),
            logs_search: input(cx, pick("搜索日志…", "Search logs…"), "", false),
            env_key: input(
                cx,
                pick("变量名，如 RUST_LOG", "KEY, e.g. RUST_LOG"),
                "",
                false,
            ),
            env_value: input(cx, pick("变量值", "Value"), "", false),
            env_search: input(
                cx,
                pick("筛选变量名或值…", "Filter key or value…"),
                "",
                false,
            ),
        }
    }
}

pub struct AppRoot {
    runtime: Option<ServiceRuntime>,
    rx: Rc<RefCell<mpsc::Receiver<UiMessage>>>,
    poll_task: Option<Task<()>>,
    startup_error: Option<ErrorPayload>,
    boot_error: Option<ErrorPayload>,
    ready: bool,
    bootstrapped: bool,
    config: Option<DeployConfig>,
    admin_password_set: bool,
    #[allow(dead_code)]
    local_token_ids: Vec<String>,
    status: Option<DeployStatus>,
    status_fetched_at: Instant,
    status_error: String,
    status_refreshing: bool,
    judge_running: Option<bool>,
    judge_started_at: Option<Instant>,
    admin_overview: Option<JudgeOverview>,
    admin_overview_error: String,
    admin_overview_loading: bool,
    versions: Vec<HgojVersion>,
    version_source: String,
    versions_warning: Option<String>,
    versions_error: String,
    versions_loading: bool,
    versions_fetched_at: Option<Instant>,
    backups: Vec<BackupInfo>,
    backups_error: String,
    backups_loading: bool,
    tokens: Vec<JudgeTokenInfo>,
    tokens_error: String,
    tokens_loading: bool,
    created_raw_token: Option<String>,
    doctor_open: bool,
    doctor_checks: Vec<EnvironmentCheck>,
    doctor_loading: bool,
    doctor_error: String,
    toasts: Vec<Toast>,
    events: Vec<EventEntry>,
    creation_logs: Vec<CreationLog>,
    logs: Vec<LogLine>,
    log_error: Option<ErrorPayload>,
    log_service_filter: String,
    log_level_filter: String,
    log_follow: bool,
    view: ViewId,
    busy: Option<BusyState>,
    wizard: WizardState,
    inputs: Inputs,
    add_judge_open: bool,
    add_judge_location: JudgeLocation,
    add_judge_concurrency: u8,
    add_judge_busy: bool,
    add_judge_generating: bool,
    add_judge_generated: bool,
    add_judge_error: String,
    focus_handle: FocusHandle,
    theme_mode: ThemeMode,
    more_menu_open: bool,
    advanced_open: bool,
    advanced_tab: AdvancedTab,
    compose_preview: Option<String>,
    compose_preview_loading: bool,
    compose_preview_error: String,
    version_picker_open: bool,
    wizard_custom_open: bool,
    log_scroll: ScrollHandle,
    log_new_count: usize,
    wizard_log_scroll: ScrollHandle,
    busy_log_scroll: ScrollHandle,
    confirm_dialog: Option<ConfirmDialog>,
    env_editor_open: bool,
    env_editor_service: String,
    env_entries: Vec<ServiceEnvEntry>,
    env_loading: bool,
    env_saving: bool,
    env_error: String,
    access_info: Option<hgoj_deploy_core::AccessInfo>,
    remote_detail: Option<RemoteJudge>,
    settings_port_check: Option<PortCheck>,
    settings_port_checking: bool,
    settings_image_platform: String,
    settings_auto_local_judge: bool,
    settings_local_concurrency: u8,
    judge_instances: u8,
    judge_concurrency: u8,
    settings_saving: bool,
    settings_logging_in: bool,
    settings_creating_token: bool,
    browser_login: Option<DeviceLoginStart>,
    browser_login_error: String,
    browser_login_loading: bool,
    browser_login_last_poll: Instant,
    log_seq: u64,
    clock: Instant,
    last_second: Instant,
    last_status_poll: Instant,
    last_topic_poll: Instant,
    tip_dismissed: bool,
}

impl AppRoot {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (ui_tx, ui_rx) = mpsc::channel::<UiMessage>();
        let (runtime, startup_error) = match ServiceRuntime::start(ui_tx.clone()) {
            Ok(runtime) => (Some(runtime), None),
            Err(error) => (None, Some(error)),
        };
        let now = Instant::now();
        let inputs = Inputs::new(cx);
        let generated = Self::generate_password();
        inputs
            .admin_password
            .update(cx, |input, cx| input.set_value(generated, cx));
        let root = Self {
            focus_handle: cx.focus_handle(),
            theme_mode: ThemeMode::System,
            more_menu_open: false,
            advanced_open: false,
            advanced_tab: AdvancedTab::ConfigJson,
            compose_preview: None,
            compose_preview_loading: false,
            compose_preview_error: String::new(),
            version_picker_open: false,
            wizard_custom_open: false,
            log_scroll: ScrollHandle::new(),
            log_new_count: 0,
            wizard_log_scroll: ScrollHandle::new(),
            busy_log_scroll: ScrollHandle::new(),
            confirm_dialog: None,
            env_editor_open: false,
            env_editor_service: "api".into(),
            env_entries: Vec::new(),
            env_loading: false,
            env_saving: false,
            env_error: String::new(),
            runtime,
            rx: Rc::new(RefCell::new(ui_rx)),
            poll_task: None,
            startup_error,
            boot_error: None,
            ready: false,
            bootstrapped: false,
            config: None,
            admin_password_set: false,
            local_token_ids: Vec::new(),
            status: None,
            status_fetched_at: now,
            status_error: String::new(),
            status_refreshing: false,
            judge_running: None,
            judge_started_at: None,
            admin_overview: None,
            admin_overview_error: String::new(),
            admin_overview_loading: false,
            versions: Vec::new(),
            version_source: String::new(),
            versions_warning: None,
            versions_error: String::new(),
            versions_loading: false,
            versions_fetched_at: None,
            backups: Vec::new(),
            backups_error: String::new(),
            backups_loading: false,
            tokens: Vec::new(),
            tokens_error: String::new(),
            tokens_loading: false,
            created_raw_token: None,
            doctor_open: false,
            doctor_checks: Vec::new(),
            doctor_loading: false,
            doctor_error: String::new(),
            toasts: Vec::new(),
            events: Vec::new(),
            creation_logs: Vec::new(),
            logs: Vec::new(),
            log_error: None,
            log_service_filter: "all".into(),
            log_level_filter: "ALL".into(),
            log_follow: true,
            view: ViewId::Overview,
            busy: None,
            wizard: WizardState {
                step: 1,
                role: Role::Server,
                checks: Vec::new(),
                checks_loading: false,
                checks_error: String::new(),
                port_check: None,
                port_checking: false,
                validation_error: String::new(),
                running: false,
                done: false,
                error: None,
                progress_index: 0,
                progress_last_at: now,
                started_at: None,
                elapsed_secs: 0,
                auto_local_judge: true,
                local_concurrency: 4,
                judge_concurrency: 4,
                image_platform: String::new(),
            },
            inputs,
            add_judge_open: false,
            add_judge_location: JudgeLocation::Remote,
            add_judge_concurrency: 4,
            add_judge_busy: false,
            add_judge_generating: false,
            add_judge_generated: false,
            add_judge_error: String::new(),
            access_info: None,
            remote_detail: None,
            settings_port_check: None,
            settings_port_checking: false,
            settings_image_platform: String::new(),
            settings_auto_local_judge: true,
            settings_local_concurrency: 4,
            judge_instances: 1,
            judge_concurrency: 4,
            settings_saving: false,
            settings_logging_in: false,
            settings_creating_token: false,
            browser_login: None,
            browser_login_error: String::new(),
            browser_login_loading: false,
            browser_login_last_poll: now,
            log_seq: 0,
            clock: now,
            last_second: now,
            last_status_poll: now,
            last_topic_poll: now,
            tip_dismissed: false,
        };
        let _ = cx;
        root
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        for input in self.input_entities() {
            cx.observe(&input, |_, _, cx| cx.notify()).detach();
        }
        let rx = self.rx.clone();
        let task = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(60))
                .await;
            let messages: Vec<UiMessage> = {
                let guard = rx.borrow_mut();
                let mut out = Vec::new();
                while let Ok(message) = guard.try_recv() {
                    out.push(message);
                }
                out
            };
            let updated = this.update(cx, |root, cx| {
                root.clock = Instant::now();
                let mut changed = false;
                for message in messages {
                    match message {
                        UiMessage::Deploy(event) => {
                            root.on_deploy_event(event, cx);
                            changed = true;
                        }
                        UiMessage::Callback(callback) => {
                            callback(root, cx);
                            changed = true;
                        }
                    }
                }
                if root.tick(cx) {
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            });
            if updated.is_err() {
                break;
            }
        });
        self.poll_task = Some(task);
        if self.startup_error.is_none() {
            self.refresh_config(cx);
            self.load_versions(false, cx);
            self.refresh_doctor(cx, false);
        }
    }

    fn input_entities(&self) -> Vec<Entity<TextInput>> {
        vec![
            self.inputs.port.clone(),
            self.inputs.bind_addr.clone(),
            self.inputs.server_url.clone(),
            self.inputs.data_dir.clone(),
            self.inputs.admin_username.clone(),
            self.inputs.admin_email.clone(),
            self.inputs.admin_password.clone(),
            self.inputs.judge_server_url.clone(),
            self.inputs.judge_token.clone(),
            self.inputs.judge_name.clone(),
            self.inputs.version.clone(),
            self.inputs.custom_api.clone(),
            self.inputs.custom_judge.clone(),
            self.inputs.custom_web.clone(),
            self.inputs.add_judge_name.clone(),
            self.inputs.add_judge_address.clone(),
            self.inputs.add_judge_token.clone(),
            self.inputs.token_name.clone(),
            self.inputs.logs_search.clone(),
            self.inputs.env_key.clone(),
            self.inputs.env_value.clone(),
            self.inputs.env_search.clone(),
        ]
    }

    fn read_input(&self, input: &Entity<TextInput>, cx: &App) -> String {
        input.read(cx).value()
    }

    fn set_input(
        &self,
        input: &Entity<TextInput>,
        value: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        input.update(cx, |input, cx| input.set_value(value, cx));
    }

    fn generate_password() -> String {
        let alphabet: Vec<char> = "abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789"
            .chars()
            .collect();
        let uuid = uuid::Uuid::new_v4().simple().to_string();
        let mut value = String::new();
        for byte in uuid.bytes().take(12) {
            value.push(alphabet[(byte as usize) % alphabet.len()]);
        }
        format!("HgOJ-{value}!")
    }

    fn set_inputs_from_config(&mut self, config: &DeployConfig, cx: &mut Context<Self>) {
        self.set_input(&self.inputs.port.clone(), config.port.to_string(), cx);
        self.set_input(
            &self.inputs.bind_addr.clone(),
            config.server.bind_addr.clone(),
            cx,
        );
        self.set_input(
            &self.inputs.server_url.clone(),
            config.server_url.clone(),
            cx,
        );
        self.set_input(&self.inputs.data_dir.clone(), config.data_dir.clone(), cx);
        self.set_input(
            &self.inputs.admin_username.clone(),
            config.admin.username.clone(),
            cx,
        );
        self.set_input(
            &self.inputs.admin_email.clone(),
            config.admin.email.clone(),
            cx,
        );
        let judge_server_url = if config.judge.server_url.trim().is_empty() {
            format!("http://127.0.0.1:{}", config.port)
        } else {
            config.judge.server_url.clone()
        };
        let judge_name = if config.judge.name.trim().is_empty() {
            pick("本机判题", "Local Judge")
        } else {
            config.judge.name.clone()
        };
        self.set_input(&self.inputs.judge_server_url.clone(), judge_server_url, cx);
        self.set_input(&self.inputs.judge_name.clone(), judge_name, cx);
        self.set_input(&self.inputs.version.clone(), config.image_tag.clone(), cx);
        self.set_input(
            &self.inputs.custom_api.clone(),
            config.custom_images.api.clone().unwrap_or_default(),
            cx,
        );
        self.set_input(
            &self.inputs.custom_judge.clone(),
            config.custom_images.judge.clone().unwrap_or_default(),
            cx,
        );
        self.set_input(
            &self.inputs.custom_web.clone(),
            config.custom_images.web.clone().unwrap_or_default(),
            cx,
        );
        self.wizard.role = config.role;
        self.wizard.auto_local_judge = config.server.auto_local_judge;
        self.wizard.local_concurrency = config.server.local_judge_concurrency;
        self.wizard.judge_concurrency = config.judge.concurrency;
        self.settings_image_platform = config.image_platform.clone().unwrap_or_default();
        self.settings_auto_local_judge = config.server.auto_local_judge;
        self.settings_local_concurrency = config.server.local_judge_concurrency;
        self.judge_instances = config.judge.instances;
        self.judge_concurrency = config.judge.concurrency;
        self.wizard.image_platform = config.image_platform.clone().unwrap_or_default();
        self.wizard.step = 1;
    }

    fn apply_config_view(&mut self, view: ConfigView, cx: &mut Context<Self>) {
        let was_completed = self
            .config
            .as_ref()
            .map(|config| config.wizard_completed)
            .unwrap_or(false);
        let config = view.config;
        self.admin_password_set = view.admin_password_set;
        self.local_token_ids = view.local_token_ids;
        self.theme_mode = config.theme;
        self.tip_dismissed = config.tip_dismissed;
        cx.set_global(UiThemeGlobal {
            mode: self.theme_mode,
        });
        apply_saved_lang(config.language.as_deref());
        self.set_inputs_from_config(&config, cx);
        if config.wizard_completed && !was_completed {
            self.set_input(&self.inputs.admin_password.clone(), "", cx);
            self.view = ViewId::Overview;
        }
        if config.role == Role::Judge && matches!(self.view, ViewId::Services | ViewId::Backups) {
            self.view = ViewId::Overview;
        }
        let is_wizard = !config.wizard_completed;
        let should_bootstrap = !self.bootstrapped && config.wizard_completed;
        self.config = Some(config);
        if is_wizard {
            self.wizard.role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
            if self.wizard.checks.is_empty() && !self.wizard.checks_loading {
                self.wizard_load_checks(cx);
            }
        }
        self.ready = true;
        if should_bootstrap {
            self.bootstrapped = true;
            self.hydrate_events(cx);
            self.refresh_status(true, cx);
            self.load_admin_overview(true, cx);
            self.refresh_backups(cx);
        }
        cx.notify();
    }

    fn dispatch<F, Fut, T, C>(&self, task: F, done: C)
    where
        F: FnOnce(Arc<AppState>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<T, AppError>> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(Result<T, ErrorPayload>, &mut AppRoot, &mut Context<AppRoot>) + Send + 'static,
    {
        if let Some(runtime) = &self.runtime {
            runtime.spawn_result(task, done);
        }
    }

    fn toast(&mut self, message: impl Into<String>, kind: ToastKind, cx: &mut Context<Self>) {
        let delay = if matches!(kind, ToastKind::Err) {
            Duration::from_secs(6)
        } else {
            Duration::from_secs(4)
        };
        self.toasts.push(Toast {
            message: message.into(),
            kind,
            expires: Instant::now() + delay,
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
        cx.notify();
    }

    fn toast_ok(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.toast(message, ToastKind::Ok, cx);
    }

    fn toast_err(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.toast(message, ToastKind::Err, cx);
    }

    fn toast_info(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.toast(message, ToastKind::Info, cx);
    }

    fn add_event(&mut self, text: impl Into<String>, tone: Tone) {
        self.events.insert(
            0,
            EventEntry {
                time: format_short_clock(chrono::Local::now()),
                text: text.into(),
                tone,
            },
        );
        if self.events.len() > 8 {
            self.events.truncate(8);
        }
    }

    fn hydrate_events(&mut self, _cx: &mut Context<Self>) {
        if self
            .events
            .iter()
            .any(|event| event.text.starts_with("Docker") || event.text.contains("Docker"))
        {
            return;
        }
        let info = self.status.as_ref().map(|status| {
            (
                status.docker.daemon_running,
                status.docker.version.clone(),
                status.stack.running,
            )
        });
        if let Some((docker_running, docker_version, stack_running)) = info {
            if docker_running {
                self.add_event(
                    format!("Docker {docker_version} 已连接 / connected"),
                    Tone::Ok,
                );
            } else {
                self.add_event(
                    zh_en("Docker 守护进程未运行", "Docker daemon is not running"),
                    Tone::Warn,
                );
            }
            if stack_running {
                self.add_event(zh_en("比赛服务运行中", "Contest service running"), Tone::Ok);
            } else {
                self.add_event(
                    zh_en("比赛服务未启动", "Contest service not started"),
                    Tone::Neutral,
                );
            }
        }
    }

    fn refresh_config(&mut self, _cx: &mut Context<Self>) {
        self.dispatch(
            |state| async move { state.get_config().await },
            |result, root, cx| match result {
                Ok(view) => {
                    root.boot_error = None;
                    root.apply_config_view(view, cx);
                }
                Err(error) => {
                    root.ready = true;
                    root.boot_error = Some(error.clone());
                    root.toast_err(error_text(&error), cx);
                    cx.notify();
                }
            },
        );
    }

    fn refresh_status(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.status_refreshing && silent {
            return;
        }
        if self.runtime.is_none() {
            return;
        }
        self.status_refreshing = true;
        self.last_status_poll = Instant::now();
        let _ = cx;
        self.dispatch(
            |state| async move { state.server_status().await },
            move |result, root, cx| {
                root.status_refreshing = false;
                match result {
                    Ok(status) => {
                        root.apply_status(status);
                    }
                    Err(error) => {
                        let message = error_text(&error);
                        root.status_error = message.clone();
                        if !silent {
                            root.toast_err(message, cx);
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    fn apply_status(&mut self, status: DeployStatus) {
        self.status_fetched_at = Instant::now();
        self.status_error.clear();
        if status.role == Role::Judge {
            self.judge_running = Some(status.stack.running);
            if status.stack.running {
                if status.stack.uptime_secs > 0 || self.judge_started_at.is_none() {
                    self.judge_started_at = Instant::now()
                        .checked_sub(Duration::from_secs(status.stack.uptime_secs))
                        .or_else(|| Some(Instant::now()));
                }
            } else {
                self.judge_started_at = None;
            }
        }
        self.status = Some(status);
    }

    fn load_versions(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.versions_loading {
            return;
        }
        if !force && !self.versions.is_empty() {
            if let Some(fetched) = self.versions_fetched_at {
                if fetched.elapsed() < Duration::from_secs(180) {
                    return;
                }
            }
        }
        self.versions_loading = true;
        cx.notify();
        self.dispatch(
            |state| async move { state.list_hgoj_versions().await },
            |result, root, cx| {
                root.versions_loading = false;
                match result {
                    Ok(catalog) => {
                        root.versions = catalog.versions;
                        root.version_source = catalog.source;
                        root.versions_warning = catalog.warning;
                        root.versions_error.clear();
                        root.versions_fetched_at = Some(Instant::now());
                    }
                    Err(error) => {
                        root.versions_error = error_text(&error);
                    }
                }
                cx.notify();
            },
        );
    }

    fn load_admin_overview(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.config.as_ref().map(|c| c.role) != Some(Role::Server) {
            return;
        }
        if !self
            .status
            .as_ref()
            .map(|s| s.admin_logged_in)
            .unwrap_or(false)
        {
            self.admin_overview = None;
            self.admin_overview_error = pick(
                "需要管理员登录后才能读取远程节点。请在设置中使用浏览器登录。",
                "Administrator login is required to read remote nodes. Use browser login in Settings.",
            );
            cx.notify();
            return;
        }
        self.admin_overview_loading = true;
        self.dispatch(
            |state| async move { state.admin_overview().await },
            move |result, root, cx| {
                root.admin_overview_loading = false;
                match result {
                    Ok(overview) => {
                        root.admin_overview = Some(overview);
                        root.admin_overview_error.clear();
                    }
                    Err(error) => {
                        root.admin_overview = None;
                        let message = error_text(&error);
                        root.admin_overview_error = message.clone();
                        if !silent {
                            root.toast_err(message, cx);
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    fn refresh_backups(&mut self, cx: &mut Context<Self>) {
        self.backups_loading = true;
        cx.notify();
        self.dispatch(
            |state| async move { state.list_backups().await },
            |result, root, cx| {
                root.backups_loading = false;
                match result {
                    Ok(backups) => {
                        root.backups = backups;
                        root.backups_error.clear();
                    }
                    Err(error) => root.backups_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn refresh_tokens(&mut self, silent: bool, _cx: &mut Context<Self>) {
        if !self
            .status
            .as_ref()
            .map(|s| s.admin_logged_in)
            .unwrap_or(false)
        {
            return;
        }
        self.tokens_loading = true;
        self.dispatch(
            |state| async move { state.admin_tokens().await },
            move |result, root, cx| {
                root.tokens_loading = false;
                match result {
                    Ok(tokens) => {
                        root.tokens = tokens;
                        root.tokens_error.clear();
                    }
                    Err(error) => {
                        let message = error_text(&error);
                        root.tokens_error = message.clone();
                        if !silent {
                            root.toast_err(message, cx);
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    fn refresh_doctor(&mut self, cx: &mut Context<Self>, open: bool) {
        if open {
            self.doctor_open = true;
        }
        self.doctor_loading = true;
        self.doctor_error.clear();
        cx.notify();
        self.dispatch(
            |state| async move { state.doctor_checks().await },
            |result, root, cx| {
                root.doctor_loading = false;
                match result {
                    Ok(checks) => root.doctor_checks = checks,
                    Err(error) => root.doctor_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn refresh_all(&mut self, cx: &mut Context<Self>) {
        self.refresh_status(true, cx);
        self.load_admin_overview(true, cx);
        self.refresh_backups(cx);
        self.toast_ok(pick("状态已刷新", "Status refreshed"), cx);
    }

    fn set_view(&mut self, view: ViewId, cx: &mut Context<Self>) {
        self.more_menu_open = false;
        self.version_picker_open = false;
        let previous = self.view;
        if self.config.as_ref().map(|c| c.role) == Some(Role::Judge)
            && matches!(view, ViewId::Services | ViewId::Backups)
        {
            self.view = ViewId::Overview;
        } else {
            self.view = view;
        }
        if previous == ViewId::Logs && self.view != ViewId::Logs {
            self.stop_logs(cx);
        }
        match self.view {
            ViewId::Logs => self.start_logs(cx),
            ViewId::Settings => {
                if let Some(config) = self.config.clone() {
                    self.set_inputs_from_config(&config, cx);
                }
                if self
                    .status
                    .as_ref()
                    .map(|s| s.admin_logged_in)
                    .unwrap_or(false)
                {
                    self.refresh_tokens(true, cx);
                }
            }
            ViewId::Judges
                if self
                    .status
                    .as_ref()
                    .map(|s| s.admin_logged_in)
                    .unwrap_or(false) =>
            {
                self.load_admin_overview(true, cx);
            }
            ViewId::Backups => {
                self.refresh_backups(cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn start_logs(&mut self, _cx: &mut Context<Self>) {
        self.log_error = None;
        self.logs.clear();
        self.dispatch(
            |state| async move { state.start_logs().await },
            |result, root, cx| {
                if let Err(error) = result {
                    let message = error_text(&error);
                    root.log_error = Some(error);
                    root.toast_err(message, cx);
                }
                cx.notify();
            },
        );
    }

    fn stop_logs(&mut self, cx: &mut Context<Self>) {
        self.dispatch(|state| async move { state.stop_logs().await }, |_, _, _| {});
        let _ = cx;
    }

    fn on_deploy_event(&mut self, event: DeployEvent, cx: &mut Context<Self>) {
        match event {
            DeployEvent::TaskLog(task_event) => match task_event {
                TaskLogEvent::Raw { line } => {
                    let cleaned = strip_ansi(&line).trim_end().to_string();
                    if !cleaned.is_empty() {
                        self.creation_logs.push(CreationLog::Raw(cleaned));
                    }
                }
                TaskLogEvent::Message { code, params } => {
                    self.creation_logs
                        .push(CreationLog::Message { code, params });
                }
            },
            DeployEvent::Log(line) => self.push_log_line(&line),
            DeployEvent::LogError(payload) => {
                self.log_error = Some(payload.clone());
                self.toast_err(error_text(&payload), cx);
            }
            DeployEvent::Stopped => {
                let busy_running = self.busy.as_ref().map(|b| b.running).unwrap_or(false);
                if !busy_running {
                    self.add_event(zh_en("已停止服务", "Service stopped"), Tone::Warn);
                    self.toast_info(zh_en("比赛服务已停止", "Contest service stopped"), cx);
                }
                self.refresh_status(true, cx);
            }
        }
        if self.creation_logs.len() > 800 {
            let excess = self.creation_logs.len() - 800;
            self.creation_logs.drain(0..excess);
        }
        if self.wizard.running {
            self.wizard_log_scroll.scroll_to_bottom();
        }
        if self.busy.is_some() {
            self.busy_log_scroll.scroll_to_bottom();
        }
    }

    fn push_log_line(&mut self, raw: &str) {
        let text = strip_ansi(raw);
        if text.trim().is_empty() {
            return;
        }
        let mut service = "compose".to_string();
        let mut message = text.trim().to_string();
        if let Some((left, right)) = text.split_once('|') {
            let left = left.trim();
            if !left.is_empty()
                && left
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
            {
                service = normalize_service(left);
                message = right.trim().to_string();
            }
        }
        let level = infer_level(&message);
        self.log_seq += 1;
        self.logs.push(LogLine {
            time: format_clock(chrono::Local::now()),
            service,
            level,
            message,
        });
        if self.logs.len() > 5000 {
            let excess = self.logs.len() - 5000;
            self.logs.drain(0..excess);
        }
        if self.log_follow {
            self.log_new_count = 0;
            self.log_scroll.scroll_to_bottom();
        } else {
            self.log_new_count = self.log_new_count.saturating_add(1);
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let mut changed = false;
        let before = self.toasts.len();
        self.toasts.retain(|toast| toast.expires > now);
        if self.toasts.len() != before {
            changed = true;
        }
        if now.duration_since(self.last_second) >= Duration::from_secs(1) {
            self.last_second = now;
            changed = true;
            if self.wizard.running {
                if let Some(started) = self.wizard.started_at {
                    self.wizard.elapsed_secs = started.elapsed().as_secs();
                }
                let steps = self.wizard_progress_steps();
                if now.duration_since(self.wizard.progress_last_at) >= Duration::from_secs(3)
                    && self.wizard.progress_index + 1 < steps.len()
                {
                    self.wizard.progress_index += 1;
                    self.wizard.progress_last_at = now;
                }
            }
        }
        if let Some(busy) = &self.busy {
            if busy.close_at.map(|at| at <= now).unwrap_or(false) && !busy.running {
                self.busy = None;
                changed = true;
            }
        }
        if let Some(busy) = &mut self.busy {
            if busy.running && now.duration_since(busy.last_advance) >= Duration::from_millis(1600)
            {
                if let Some(active) = busy.steps.iter().position(|s| s.state == StepState::Active) {
                    if active + 1 < busy.steps.len() {
                        busy.steps[active].state = StepState::Done;
                        busy.steps[active + 1].state = StepState::Active;
                    }
                }
                busy.last_advance = now;
                changed = true;
            }
        }
        let completed_wizard = self
            .config
            .as_ref()
            .map(|config| config.wizard_completed)
            .unwrap_or(false);
        if completed_wizard
            && !self.wizard.running
            && now.duration_since(self.last_status_poll) >= Duration::from_secs(15)
        {
            self.refresh_status(true, cx);
        }
        if self.browser_login.is_some()
            && now.duration_since(self.browser_login_last_poll)
                >= Duration::from_secs(
                    self.browser_login
                        .as_ref()
                        .map(|login| login.interval.max(3) as u64)
                        .unwrap_or(5),
                )
        {
            self.browser_login_last_poll = now;
            self.poll_browser_login(cx);
        }
        if completed_wizard
            && !self.wizard.running
            && now.duration_since(self.last_topic_poll) >= Duration::from_secs(30)
        {
            self.last_topic_poll = now;
            if self.config.as_ref().map(|c| c.role) == Some(Role::Server) {
                if self
                    .status
                    .as_ref()
                    .map(|s| s.admin_logged_in)
                    .unwrap_or(false)
                    && matches!(self.view, ViewId::Overview | ViewId::Judges)
                {
                    self.load_admin_overview(true, cx);
                }
                if self.view == ViewId::Backups {
                    self.refresh_backups(cx);
                }
            }
        }
        changed
    }

    fn wizard_progress_steps(&self) -> Vec<String> {
        if self.wizard.role == Role::Server {
            let mut steps = vec![
                pick("准备 Docker 环境", "Prepare Docker environment"),
                pick("拉取 HGOJ 发布镜像", "Pull HGOJ release images"),
                pick(
                    "启动数据库、缓存与对象存储",
                    "Start database, cache & RustFS",
                ),
                pick("启动业务接口与网站", "Start API and web"),
            ];
            if self.wizard.auto_local_judge {
                steps.push(pick("启动本机判题容器", "Start local judge container"));
            }
            steps.push(pick("等待健康检查", "Wait for health check"));
            steps
        } else {
            vec![
                pick("生成判题编排", "Generate judge compose file"),
                pick("启动判题容器", "Start judge container"),
                pick(
                    "连接主控端并注册节点",
                    "Connect to master and register node",
                ),
            ]
        }
    }

    fn run_busy<F, Fut, T, C>(
        &mut self,
        cx: &mut Context<Self>,
        title: impl Into<String>,
        steps: Vec<String>,
        task: F,
        on_success: C,
    ) where
        F: FnOnce(Arc<AppState>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<T, AppError>> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(&mut AppRoot, T, &mut Context<AppRoot>) + Send + 'static,
    {
        if self.busy.as_ref().map(|b| b.running).unwrap_or(false) {
            self.toast_info(
                pick(
                    "请等待当前操作完成",
                    "Please wait for the current operation",
                ),
                cx,
            );
            return;
        }
        self.creation_logs.clear();
        let now = Instant::now();
        let task_steps = steps
            .into_iter()
            .enumerate()
            .map(|(index, label)| TaskStep {
                label,
                state: if index == 0 {
                    StepState::Active
                } else {
                    StepState::Pending
                },
            })
            .collect();
        self.busy = Some(BusyState {
            title: title.into(),
            steps: task_steps,
            running: true,
            done: false,
            error: None,
            last_advance: now,
            close_at: None,
        });
        cx.notify();
        self.dispatch(task, move |result, root, cx| match result {
            Ok(value) => {
                if let Some(busy) = &mut root.busy {
                    busy.running = false;
                    busy.done = true;
                    for step in &mut busy.steps {
                        step.state = StepState::Done;
                    }
                    busy.close_at = Some(Instant::now() + Duration::from_millis(900));
                }
                on_success(root, value, cx);
                cx.notify();
            }
            Err(payload) => {
                let message = error_text(&payload);
                if let Some(busy) = &mut root.busy {
                    busy.running = false;
                    busy.error = Some(payload.clone());
                    if let Some(step) = busy
                        .steps
                        .iter_mut()
                        .find(|step| step.state == StepState::Active)
                    {
                        step.state = StepState::Error;
                    }
                }
                root.toast_err(message, cx);
                cx.notify();
            }
        });
    }

    // ---------- flows ----------

    fn start_server_flow(&mut self, cx: &mut Context<Self>) {
        if self.config.as_ref().map(|c| c.role) == Some(Role::Judge) {
            self.start_judge_flow(cx);
            return;
        }
        let steps = vec![
            pick("准备 Docker 编排", "Prepare Docker Compose"),
            pick(
                "拉取镜像并启动数据库与缓存",
                "Pull images and start database/cache",
            ),
            pick("启动业务接口与网站", "Start API and web"),
            pick("等待健康检查", "Wait for health check"),
        ];
        self.run_busy(
            cx,
            pick("正在启动比赛系统", "Starting contest system"),
            steps,
            |state| async move { state.start_server().await },
            |root, status, cx| {
                root.apply_status(status);
                root.add_event(zh_en("比赛服务已启动", "Contest service started"), Tone::Ok);
                root.toast_ok(zh_en("比赛系统已启动", "Contest system started"), cx);
                root.refresh_config(cx);
                root.load_admin_overview(true, cx);
                root.refresh_backups(cx);
            },
        );
    }

    fn confirm_prompt(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
        message: String,
        confirm_label: String,
        action: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let danger = confirm_label.contains("停止")
            || confirm_label.contains("移除")
            || confirm_label.contains("撤销")
            || confirm_label.contains("恢复")
            || confirm_label.contains("删除")
            || confirm_label.contains("退出")
            || confirm_label.contains("切换")
            || confirm_label.contains("Stop")
            || confirm_label.contains("Remove")
            || confirm_label.contains("Revoke")
            || confirm_label.contains("Restore")
            || confirm_label.contains("Delete")
            || confirm_label.contains("Quit")
            || confirm_label.contains("Switch");
        self.ask_confirm(
            confirm_label.clone(),
            message,
            None,
            confirm_label,
            danger,
            action,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn ask_confirm(
        &mut self,
        title: String,
        message: String,
        warning: Option<String>,
        confirm_label: String,
        danger: bool,
        action: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.confirm_dialog = Some(ConfirmDialog {
            title,
            message,
            warning,
            confirm_label,
            danger,
            on_confirm: Some(Box::new(action)),
        });
        cx.notify();
    }

    fn execute_confirm_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(mut dialog) = self.confirm_dialog.take() {
            cx.notify();
            if let Some(action) = dialog.on_confirm.take() {
                action(self, cx);
            }
        }
    }

    fn cancel_confirm_dialog(&mut self, cx: &mut Context<Self>) {
        if self.confirm_dialog.take().is_some() {
            cx.notify();
        }
    }

    fn stop_server_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.as_ref().map(|c| c.role) == Some(Role::Judge) {
            self.stop_judge_flow(window, cx);
            return;
        }
        self.confirm_prompt(
            window,
            cx,
            pick(
                "停止后学生将无法访问，正在判题的提交会重新排队。确定停止全部服务吗？",
                "Students will lose access and running submissions will be queued again. Stop all services?",
            ),
            pick("停止服务", "Stop Service"),
            |root, cx| {
                let steps = vec![
                    pick("停止判题机", "Stop judges"),
                    pick("停止业务接口", "Stop API"),
                    pick("停止数据库与缓存", "Stop database and cache"),
                    pick("清理容器", "Clean up containers"),
                ];
                root.run_busy(
                    cx,
                    pick("正在停止比赛系统", "Stopping contest system"),
                    steps,
                    |state| async move { state.stop_server().await },
                    |root, status, cx| {
                        root.apply_status(status);
                        root.add_event(zh_en("比赛服务已停止", "Contest service stopped"), Tone::Warn);
                        root.toast_ok(zh_en("比赛服务已停止", "Contest service stopped"), cx);
                    },
                );
            },
        );
    }

    fn restart_server_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.as_ref().map(|c| c.role) == Some(Role::Judge) {
            self.start_judge_flow(cx);
            return;
        }
        self.confirm_prompt(
            window,
            cx,
            pick(
                "重启会先停止再启动全部服务，期间学生无法访问。确定继续吗？",
                "Restarting stops and starts all services; students cannot access the site during this time. Continue?",
            ),
            pick("确认重启", "Restart"),
            |root, cx| {
                let steps = vec![
                    pick("停止全部服务", "Stop all services"),
                    pick("重新生成编排", "Regenerate compose file"),
                    pick("启动全部服务", "Start all services"),
                    pick("等待健康检查", "Wait for health check"),
                ];
                root.run_busy(
                    cx,
                    pick("正在重启服务", "Restarting services"),
                    steps,
                    |state| async move {
                        if state.server_status().await?.stack.running {
                            let _ = state.stop_server().await;
                        }
                        state.start_server().await
                    },
                    |root, status, cx| {
                        root.apply_status(status);
                        root.add_event(zh_en("全部服务已重启", "All services restarted"), Tone::Ok);
                        root.toast_ok(zh_en("服务已重启", "Services restarted"), cx);
                    },
                );
            },
        );
    }

    fn restart_service_flow(
        &mut self,
        service: String,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.confirm_prompt(
            window,
            cx,
            pick(
                "重启该容器会中断正在使用该服务的请求；正在判题的提交会重新排队。确定继续吗？",
                "Restarting this container interrupts requests using it; running submissions will be queued again. Continue?",
            ),
            pick("重启", "Restart"),
            move |root, cx| {
                let steps = vec![
                    pick("发送重启指令", "Send restart command"),
                    pick("等待容器就绪", "Wait for container readiness"),
                    pick("刷新状态", "Refresh status"),
                ];
                let title = pick(format!("正在重启 {label}"), format!("Restarting {label}"));
                let label_clone = label.clone();
                root.run_busy(
                    cx,
                    title,
                    steps,
                    move |state| {
                        let service = service.clone();
                        async move { state.restart_service(service).await }
                    },
                    move |root, status, cx| {
                        root.apply_status(status);
                        root.add_event(
                            pick(format!("{label_clone} 已重启"), format!("{label_clone} restarted")),
                            Tone::Ok,
                        );
                        root.toast_ok(
                            pick(format!("{label_clone} 已重启"), format!("{label_clone} restarted")),
                            cx,
                        );
                    },
                );
            },
        );
    }

    fn start_judge_flow(&mut self, cx: &mut Context<Self>) {
        let steps = vec![
            pick("生成判题编排", "Generate judge compose file"),
            pick("启动判题容器", "Start judge container"),
            pick("连接主控端", "Connect to master"),
        ];
        self.run_busy(
            cx,
            pick("正在启动本机判题", "Starting local judge"),
            steps,
            |state| async move { state.start_judge().await },
            |root, status, cx| {
                root.apply_status(status);
                root.judge_running = Some(true);
                root.judge_started_at = Some(Instant::now());
                root.add_event(zh_en("本机判题已启动", "Local judge started"), Tone::Ok);
                root.toast_ok(zh_en("本机判题已启动", "Local judge started"), cx);
            },
        );
    }

    fn stop_judge_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_prompt(
            window,
            cx,
            pick(
                "本机判题容器将停止，正在判题的提交会重新排队；主控端不受影响。",
                "The local judge container will stop and running submissions will be queued again; the master is not affected.",
            ),
            pick("停止判题", "Stop Judge"),
            |root, cx| {
                let steps = vec![
                    pick("停止判题容器", "Stop judge container"),
                    pick("清理容器", "Clean up containers"),
                    pick("刷新状态", "Refresh status"),
                ];
                root.run_busy(
                    cx,
                    pick("正在停止本机判题", "Stopping local judge"),
                    steps,
                    |state| async move { state.stop_judge().await },
                    |root, status, cx| {
                        root.apply_status(status);
                        root.judge_running = Some(false);
                        root.add_event(zh_en("本机判题已停止", "Local judge stopped"), Tone::Warn);
                        root.toast_ok(zh_en("本机判题已停止", "Local judge stopped"), cx);
                    },
                );
            },
        );
    }

    fn begin_first_run(&mut self, input: FirstRunInput, cx: &mut Context<Self>) {
        self.creation_logs.clear();
        let now = Instant::now();
        self.wizard.running = true;
        self.wizard.done = false;
        self.wizard.error = None;
        self.wizard.progress_index = 0;
        self.wizard.progress_last_at = now;
        self.wizard.started_at = Some(now);
        self.wizard.elapsed_secs = 0;
        cx.notify();
        self.dispatch(
            move |state| async move { state.first_run(input).await },
            |result, root, cx| match result {
                Ok(status) => {
                    root.wizard.running = false;
                    root.wizard.done = true;
                    root.wizard.error = None;
                    root.wizard.progress_index = root.wizard_progress_steps().len();
                    root.apply_status(status.clone());
                    root.add_event(
                        zh_en("首次初始化完成", "First-run setup completed"),
                        Tone::Ok,
                    );
                    root.toast_ok(
                        if status.role == Role::Judge {
                            pick("判题机已加入主控端", "Judge joined the master")
                        } else {
                            pick("比赛系统已就绪，可以开始比赛了", "Contest system is ready")
                        },
                        cx,
                    );
                    root.refresh_config(cx);
                    root.load_admin_overview(true, cx);
                    root.refresh_backups(cx);
                }
                Err(payload) => {
                    root.wizard.running = false;
                    root.wizard.error = Some(payload.clone());
                    root.toast_err(error_text(&payload), cx);
                }
            },
        );
        let _ = cx;
    }

    fn build_first_run_input(&self, cx: &App) -> Result<FirstRunInput, String> {
        let role = self.wizard.role;
        let port_text = self.read_input(&self.inputs.port, cx);
        let port: u16 = port_text.trim().parse().map_err(|_| {
            pick(
                "对外端口需在 1–65535 之间",
                "Port must be between 1 and 65535",
            )
        })?;
        if port == 0 {
            return Err(pick(
                "对外端口需在 1–65535 之间",
                "Port must be between 1 and 65535",
            ));
        }
        let data_dir = self.read_input(&self.inputs.data_dir, cx);
        if data_dir.trim().is_empty() {
            return Err(pick("请填写数据目录", "Enter a data directory"));
        }
        let admin_username = self.read_input(&self.inputs.admin_username, cx);
        let admin_email = self.read_input(&self.inputs.admin_email, cx);
        let admin_password = self.read_input(&self.inputs.admin_password, cx);
        let judge_server_url = self.read_input(&self.inputs.judge_server_url, cx);
        let judge_token = self.read_input(&self.inputs.judge_token, cx);
        let judge_name = self.read_input(&self.inputs.judge_name, cx);
        if role == Role::Server {
            if admin_username.trim().is_empty() {
                return Err(pick(
                    "请填写管理员用户名",
                    "Enter the administrator username",
                ));
            }
            let email = admin_email.trim();
            if !email.contains('@')
                || !email
                    .split('@')
                    .nth(1)
                    .map(|d| d.contains('.'))
                    .unwrap_or(false)
            {
                return Err(pick(
                    "请填写有效的管理员邮箱",
                    "Enter a valid administrator email",
                ));
            }
            if admin_password.chars().count() < 8 {
                return Err(pick(
                    "管理员密码至少 8 位",
                    "Administrator password must be at least 8 characters",
                ));
            }
        } else {
            if !judge_server_url.starts_with("http://") && !judge_server_url.starts_with("https://")
            {
                return Err(pick(
                    "主控端地址需以 http:// 或 https:// 开头",
                    "Master URL must start with http:// or https://",
                ));
            }
            if judge_token.trim().is_empty() {
                return Err(pick(
                    "请填写主控端生成的判题令牌",
                    "Enter the judge token generated by the master",
                ));
            }
            if judge_name.trim().is_empty() {
                return Err(pick("请填写判题机名称", "Enter a judge name"));
            }
        }
        let version = {
            let value = self.read_input(&self.inputs.version, cx);
            let trimmed = value.trim().to_string();
            if trimmed.is_empty() {
                "v3.23.0".to_string()
            } else {
                trimmed
            }
        };
        let custom = CustomImages {
            api: non_empty(self.read_input(&self.inputs.custom_api, cx)),
            judge: non_empty(self.read_input(&self.inputs.custom_judge, cx)),
            web: non_empty(self.read_input(&self.inputs.custom_web, cx)),
        };
        let image_platform = if self.wizard.image_platform.trim().is_empty() {
            None
        } else {
            Some(self.wizard.image_platform.clone())
        };
        Ok(FirstRunInput {
            role,
            port,
            data_dir: data_dir.trim().to_string(),
            admin_username: admin_username.trim().to_string(),
            admin_email: admin_email.trim().to_string(),
            admin_password,
            auto_local_judge: role == Role::Server && self.wizard.auto_local_judge,
            local_concurrency: self.wizard.local_concurrency.max(1),
            judge_server_url: judge_server_url.trim().to_string(),
            judge_token: judge_token.trim().to_string(),
            judge_name: judge_name.trim().to_string(),
            judge_concurrency: self.wizard.judge_concurrency.max(1),
            version: Some(version),
            custom_images: Some(custom),
            image_platform,
        })
    }

    fn wizard_load_checks(&mut self, cx: &mut Context<Self>) {
        self.wizard.checks_loading = true;
        self.wizard.checks_error.clear();
        cx.notify();
        self.dispatch(
            |state| async move { state.detect_environment().await },
            |result, root, cx| {
                root.wizard.checks_loading = false;
                match result {
                    Ok(checks) => root.wizard.checks = checks,
                    Err(error) => {
                        root.wizard.checks.clear();
                        root.wizard.checks_error = error_text(&error);
                    }
                }
                cx.notify();
            },
        );
    }

    fn wizard_check_port(&mut self, cx: &mut Context<Self>) -> Option<u16> {
        let port_text = self.read_input(&self.inputs.port, cx);
        let Ok(port) = port_text.trim().parse::<u16>() else {
            self.wizard.validation_error = pick(
                "对外端口需在 1–65535 之间",
                "Port must be between 1 and 65535",
            );
            self.wizard.port_check = None;
            cx.notify();
            return None;
        };
        if port == 0 {
            self.wizard.validation_error = pick(
                "对外端口需在 1–65535 之间",
                "Port must be between 1 and 65535",
            );
            return None;
        }
        self.wizard.port_checking = true;
        self.wizard.validation_error.clear();
        cx.notify();
        self.dispatch(
            move |state| async move { state.check_port(port).await },
            move |result, root, cx| {
                root.wizard.port_checking = false;
                match result {
                    Ok(check) => root.wizard.port_check = Some(check),
                    Err(error) => {
                        root.wizard.port_check = Some(PortCheck {
                            port,
                            available: false,
                            current_stack: false,
                            reason_code: "port.in_use".into(),
                            reason: error_text(&error),
                            reason_params: BTreeMap::new(),
                        });
                    }
                }
                cx.notify();
            },
        );
        Some(port)
    }

    fn wizard_start(&mut self, cx: &mut Context<Self>) {
        if self.wizard.running || self.wizard.port_checking {
            return;
        }
        let input = match self.build_first_run_input(cx) {
            Ok(input) => input,
            Err(error) => {
                self.wizard.step = 2;
                self.wizard.validation_error = error;
                cx.notify();
                return;
            }
        };
        self.wizard.validation_error.clear();
        if self.wizard.role == Role::Server {
            let port = input.port;
            self.wizard.port_checking = true;
            cx.notify();
            let input_clone = input;
            self.dispatch(
                move |state| async move { state.check_port(port).await },
                move |result, root, cx| {
                    root.wizard.port_checking = false;
                    match result {
                        Ok(check) if check.available => {
                            root.wizard.port_check = Some(check);
                            root.wizard.step = 3;
                            root.begin_first_run(input_clone, cx);
                        }
                        Ok(check) => {
                            root.wizard.step = 2;
                            root.wizard.validation_error = port_reason_text(
                                &check.reason_code,
                                &check.reason,
                                &check.reason_params,
                            );
                            root.wizard.port_check = Some(check);
                            cx.notify();
                        }
                        Err(error) => {
                            root.wizard.step = 2;
                            root.wizard.validation_error = error_text(&error);
                            cx.notify();
                        }
                    }
                },
            );
        } else {
            self.wizard.step = 3;
            self.begin_first_run(input, cx);
        }
    }

    fn add_judge_flow(&mut self, cx: &mut Context<Self>) {
        if self.add_judge_busy {
            return;
        }
        let name = self.read_input(&self.inputs.add_judge_name, cx);
        let address = self.read_input(&self.inputs.add_judge_address, cx);
        let token = self.read_input(&self.inputs.add_judge_token, cx);
        if name.trim().is_empty() {
            self.add_judge_error = pick("请填写判题机名称", "Enter a judge name");
            cx.notify();
            return;
        }
        let judge_mode = self.config.as_ref().map(|c| c.role) == Some(Role::Judge);
        if !judge_mode {
            if !address.starts_with("http://") && !address.starts_with("https://") {
                self.add_judge_error = pick(
                    "API 地址需要以 http:// 或 https:// 开头",
                    "API address must start with http:// or https://",
                );
                cx.notify();
                return;
            }
            if token.trim().is_empty()
                && !self
                    .status
                    .as_ref()
                    .map(|s| s.admin_logged_in)
                    .unwrap_or(false)
            {
                self.add_judge_error = pick(
                    "请粘贴令牌，或先在设置中登录 HGOJ 管理员以从后台生成令牌",
                    "Paste a token, or log in as HGOJ administrator in Settings to generate one",
                );
                cx.notify();
                return;
            }
        }
        self.add_judge_error.clear();
        self.add_judge_busy = true;
        cx.notify();
        if judge_mode {
            let Some(mut config) = self.config.clone() else {
                self.add_judge_busy = false;
                return;
            };
            config.judge.name = name.trim().to_string();
            config.judge.server_url = address.trim().to_string();
            config.judge.concurrency = self.add_judge_concurrency.max(1);
            config.judge.auto_reconnect = true;
            config.server_url = address.trim().to_string();
            let token_opt = non_empty(token);
            let config_clone = config.clone();
            self.dispatch(
                move |state| async move { state.save_config(config_clone, None, token_opt).await },
                |result, root, cx| {
                    root.add_judge_busy = false;
                    match result {
                        Ok(view) => {
                            root.apply_config_view(view, cx);
                            root.add_judge_open = false;
                            root.start_judge_flow(cx);
                        }
                        Err(error) => {
                            root.add_judge_error = error_text(&error);
                            cx.notify();
                        }
                    }
                },
            );
        } else {
            let input = AddJudgeInput {
                location: self.add_judge_location.as_str().to_string(),
                name: name.trim().to_string(),
                address: address.trim().to_string(),
                token: token.trim().to_string(),
                concurrency: self.add_judge_concurrency.max(1),
            };
            let name_for_event = input.name.clone();
            let location = input.location.clone();
            self.dispatch(
                move |state| async move { state.add_judge(input).await },
                move |result, root, cx| {
                    root.add_judge_busy = false;
                    match result {
                        Ok(outcome) => {
                            root.add_judge_open = false;
                            root.access_info = outcome.access;
                            if location == "local" {
                                root.add_event(
                                    pick(
                                        format!("本机判题机「{name_for_event}」已添加"),
                                        format!("Local judge \"{name_for_event}\" added"),
                                    ),
                                    Tone::Ok,
                                );
                                root.toast_ok(pick("本机判题机已启动", "Local judge started"), cx);
                            } else {
                                root.add_event(
                                    pick(
                                        format!("已登记远程判题机「{name_for_event}」"),
                                        format!("Remote judge \"{name_for_event}\" registered"),
                                    ),
                                    Tone::Ok,
                                );
                                root.toast_ok(
                                    pick("远程判题机已登记", "Remote judge registered"),
                                    cx,
                                );
                            }
                            root.refresh_config(cx);
                            root.refresh_status(true, cx);
                        }
                        Err(error) => {
                            root.add_judge_error = error_text(&error);
                            root.toast_err(error_text(&error), cx);
                        }
                    }
                    cx.notify();
                },
            );
        }
    }

    fn open_add_judge(&mut self, location: JudgeLocation, cx: &mut Context<Self>) {
        let judge_mode = self.config.as_ref().map(|c| c.role) == Some(Role::Judge);
        self.add_judge_open = true;
        self.add_judge_location = if judge_mode {
            JudgeLocation::Local
        } else {
            location
        };
        self.add_judge_busy = false;
        self.add_judge_generating = false;
        self.add_judge_generated = false;
        self.add_judge_error.clear();
        self.add_judge_concurrency = if judge_mode {
            self.config
                .as_ref()
                .map(|c| c.judge.concurrency)
                .unwrap_or(4)
        } else {
            4
        };
        let config = self.config.clone();
        let local_count = self.local_judges(cx).len() + 1;
        let remote_count = config.as_ref().map(|c| c.remote_judges.len()).unwrap_or(0) + 1;
        let default_name = if judge_mode {
            config
                .as_ref()
                .map(|c| c.judge.name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| pick("本机判题", "Local Judge"))
        } else if self.add_judge_location == JudgeLocation::Local {
            pick(
                format!("本机判题 {local_count}"),
                format!("Local Judge {local_count}"),
            )
        } else {
            pick(
                format!("远程判题 {remote_count}"),
                format!("Remote Judge {remote_count}"),
            )
        };
        let port = config.as_ref().map(|c| c.port).unwrap_or(8080);
        let address = if judge_mode {
            config
                .as_ref()
                .map(|c| {
                    if !c.judge.server_url.is_empty() {
                        c.judge.server_url.clone()
                    } else if !c.server_url.is_empty() {
                        c.server_url.clone()
                    } else {
                        format!("http://127.0.0.1:{port}")
                    }
                })
                .unwrap_or_else(|| format!("http://127.0.0.1:{port}"))
        } else if self.add_judge_location == JudgeLocation::Local {
            format!("http://127.0.0.1:{port}")
        } else {
            self.lan_url().to_string()
        };
        self.set_input(&self.inputs.add_judge_name.clone(), default_name, cx);
        self.set_input(&self.inputs.add_judge_address.clone(), address, cx);
        self.set_input(&self.inputs.add_judge_token.clone(), "", cx);
        cx.notify();
    }

    fn generate_add_judge_token(&mut self, cx: &mut Context<Self>) {
        if self.add_judge_generating {
            return;
        }
        let name = self.read_input(&self.inputs.add_judge_name, cx);
        if name.trim().is_empty() {
            self.add_judge_error = pick(
                "请先填写判题机名称，后台用它命名令牌",
                "Enter a judge name first; it is used to name the token",
            );
            cx.notify();
            return;
        }
        self.add_judge_generating = true;
        self.add_judge_error.clear();
        cx.notify();
        let name = name.trim().to_string();
        self.dispatch(
            move |state| async move { state.admin_create_token(name).await },
            |result, root, cx| {
                root.add_judge_generating = false;
                match result {
                    Ok(created) => {
                        root.set_input(
                            &root.inputs.add_judge_token.clone(),
                            created.raw_token.clone(),
                            cx,
                        );
                        root.add_judge_generated = true;
                        root.tokens.retain(|token| token.id != created.token.id);
                        root.tokens.insert(0, created.token);
                    }
                    Err(error) => {
                        root.add_judge_error = error_text(&error);
                    }
                }
                cx.notify();
            },
        );
    }

    fn remove_local_judge_flow(
        &mut self,
        id: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            format!("将停止并删除「{name}」的判题容器，并清除本机保存的令牌。正在判题的提交会重新排队。"),
            format!("This stops and removes the judge container for \"{name}\" and clears the local token. Running submissions will be queued again."),
        );
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("移除", "Remove"),
            move |root, cx| {
                let steps = vec![
                    pick("停止容器", "Stop container"),
                    pick("删除容器", "Remove container"),
                    pick("更新配置", "Update configuration"),
                ];
                let name_clone = name.clone();
                root.run_busy(
                    cx,
                    pick("正在移除本机判题机", "Removing local judge"),
                    steps,
                    move |state| {
                        let id = id.clone();
                        async move { state.remove_local_judge(id).await }
                    },
                    move |root, status, cx| {
                        root.apply_status(status);
                        root.refresh_config(cx);
                        root.add_event(
                            pick(
                                format!("已移除本机判题机 {name_clone}"),
                                format!("Local judge {name_clone} removed"),
                            ),
                            Tone::Warn,
                        );
                        root.toast_ok(
                            pick(
                                format!("已移除 {name_clone}"),
                                format!("Removed {name_clone}"),
                            ),
                            cx,
                        );
                    },
                );
            },
        );
    }

    fn remove_remote_judge_flow(
        &mut self,
        remote: RemoteJudge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            format!("将从本机移除「{}」的登记。该操作不会撤销令牌；如需彻底禁止接入，请到 HGOJ 后台撤销对应令牌。", remote.name),
            format!("This removes the local registration of \"{}\" without revoking its token. Revoke it in HGOJ admin to block access.", remote.name),
        );
        let name = remote.name.clone();
        let id = remote.id.clone();
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("移除登记", "Remove Registration"),
            move |root, _cx| {
                let Some(mut config) = root.config.clone() else {
                    return;
                };
                config.remote_judges.retain(|item| item.id != id);
                let config_clone = config.clone();
                let name_clone = name.clone();
                root.dispatch(
                    move |state| async move { state.save_config(config_clone, None, None).await },
                    move |result, root, cx| match result {
                        Ok(view) => {
                            root.apply_config_view(view, cx);
                            root.toast_ok(
                                pick(
                                    format!("已移除 {name_clone} 的登记"),
                                    format!("Removed {name_clone} from registration"),
                                ),
                                cx,
                            );
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
        );
    }

    fn local_judges(&self, _cx: &App) -> Vec<hgoj_deploy_core::LocalJudgeView> {
        if let Some(status) = &self.status {
            return status.local_judges.clone();
        }
        self.config
            .as_ref()
            .map(|config| {
                config
                    .local_judges
                    .iter()
                    .map(|judge| hgoj_deploy_core::LocalJudgeView {
                        id: judge.id.clone(),
                        name: judge.name.clone(),
                        status: "stopped".into(),
                        concurrency: judge.concurrency,
                        instances: judge.instances,
                        container_name: judge.container_name.clone(),
                        version: config.image_tag.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn scale_local_judge_flow(
        &mut self,
        id: String,
        name: String,
        concurrency: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            "保存新的并发数会重新创建本机判题容器并重启服务；正在判题的提交会重新排队。",
            "Saving the new concurrency recreates the local judge container and restarts services; running submissions will be queued again.",
        );
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("应用并重启", "Apply & Restart"),
            move |root, cx| {
                let Some(mut config) = root.config.clone() else {
                    return;
                };
                if let Some(judge) = config.local_judges.iter_mut().find(|j| j.id == id) {
                    judge.concurrency = concurrency.max(1);
                }
                let next = config.clone();
                let steps = vec![
                    pick("保存配置与编排", "Save configuration and compose file"),
                    pick("重建服务", "Recreate services"),
                    pick("等待健康检查", "Wait for health check"),
                ];
                let name_clone = name.clone();
                root.run_busy(
                    cx,
                    pick(format!("正在调整 {name}"), format!("Adjusting {name}")),
                    steps,
                    move |state| async move {
                        let _ = state.save_config(next, None, None).await?;
                        state.start_server().await
                    },
                    move |root, status, cx| {
                        root.apply_status(status);
                        root.refresh_config(cx);
                        root.toast_ok(
                            pick(
                                format!("{name_clone} 已调整为 {concurrency} 并发"),
                                format!("{name_clone} now has {concurrency} concurrent slots"),
                            ),
                            cx,
                        );
                    },
                );
            },
        );
    }

    fn switch_version_flow(
        &mut self,
        version: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(config) = self.config.clone() else {
            return;
        };
        let version = version.trim().to_string();
        if version.is_empty() || version == config.image_tag {
            return;
        }
        let server = config.role == Role::Server;
        let message = if server {
            pick(
                "将切换到该版本的发布镜像并重启全部服务（仅拉取镜像，不本地构建）。数据库迁移只能向前，降级可能失败；建议先在备份页创建备份。",
                "This switches to that version's release images and restarts all services (pull only, no local build). Database migrations are forward-only; downgrades may fail. Create a backup first.",
            )
        } else {
            pick(
                "将切换本机判题版本并重启判题容器；版本需与主控端一致。",
                "This switches the local judge version and restarts the judge container. The version must match the master.",
            )
        };
        let message = pick(
            format!("切换到 HGOJ {version}？\n{message}"),
            format!("Switch HGOJ to {version}?\n{message}"),
        );
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("切换并重启", "Switch & Restart"),
            move |root, cx| {
                let Some(mut next_config) = root.config.clone() else {
                    return;
                };
                match root.sync_config_from_inputs(&mut next_config, cx) {
                    Ok(()) => {}
                    Err(error) => {
                        root.toast_err(error, cx);
                        return;
                    }
                }
                let next_config = next_config.clone();
                let version_clone = version.clone();
                let steps = if server {
                    vec![
                        pick("拉取目标版本镜像", "Pull target version images"),
                        pick("写入配置与编排", "Save configuration and compose file"),
                        pick("停止旧服务", "Stop old services"),
                        pick(
                            "启动新版本并等待健康检查",
                            "Start new version and wait for health check",
                        ),
                    ]
                } else {
                    vec![
                        pick("写入版本配置", "Save version configuration"),
                        pick("重启判题容器", "Restart judge container"),
                    ]
                };
                let title = pick(
                    format!("正在切换到 HGOJ {version}"),
                    format!("Switching to HGOJ {version}"),
                );
                root.run_busy(
                    cx,
                    title,
                    steps,
                    move |state| async move {
                        let _ = state.save_config(next_config, None, None).await?;
                        let _ = state.prepare_version(version_clone).await?;
                        if server {
                            let status = state.server_status().await?;
                            if status.stack.running {
                                let _ = state.stop_server().await;
                            }
                            state.start_server().await
                        } else {
                            state.start_judge().await
                        }
                    },
                    move |root, status, cx| {
                        root.apply_status(status);
                        root.refresh_config(cx);
                        root.toast_ok(
                            pick(
                                format!("已切换到 HGOJ {version}"),
                                format!("Switched to HGOJ {version}"),
                            ),
                            cx,
                        );
                        root.add_event(
                            pick(
                                format!("HGOJ 版本已切换为 {version}"),
                                format!("HGOJ version switched to {version}"),
                            ),
                            Tone::Ok,
                        );
                        root.load_admin_overview(true, cx);
                    },
                );
            },
        );
    }

    fn login_admin_flow(&mut self, cx: &mut Context<Self>) {
        if self.settings_logging_in {
            return;
        }
        let username = self
            .read_input(&self.inputs.admin_username, cx)
            .trim()
            .to_string();
        let password = self.read_input(&self.inputs.admin_password, cx);
        if username.is_empty() || password.is_empty() {
            self.toast_err(
                pick(
                    "请输入管理员账号与密码",
                    "Enter the administrator username and password",
                ),
                cx,
            );
            return;
        }
        self.settings_logging_in = true;
        cx.notify();
        self.dispatch(
            move |state| async move { state.admin_login(username, password).await },
            |result, root, cx| {
                root.settings_logging_in = false;
                match result {
                    Ok(login) => {
                        root.admin_password_set = true;
                        root.set_input(&root.inputs.admin_password.clone(), "", cx);
                        let email = root
                            .read_input(&root.inputs.admin_email, cx)
                            .trim()
                            .to_string();
                        let next = root.config.clone().map(|mut config| {
                            config.admin.username = login.username.clone();
                            config.admin.email = email;
                            config
                        });
                        if let Some(next) = next {
                            root.dispatch(
                                move |state| async move {
                                    state.save_config(next, None, None).await
                                },
                                |result, root, cx| {
                                    if let Ok(view) = result {
                                        root.apply_config_view(view, cx);
                                    }
                                },
                            );
                        }
                        root.add_event(
                            pick(
                                format!("已登录 HGOJ 管理员 {}", login.username),
                                format!("Logged in as HGOJ administrator {}", login.username),
                            ),
                            Tone::Ok,
                        );
                        root.refresh_status(true, cx);
                        root.refresh_tokens(true, cx);
                        root.load_admin_overview(true, cx);
                        root.toast_ok(pick("管理员登录成功", "Administrator logged in"), cx);
                    }
                    Err(error) => {
                        root.admin_overview_error = error_text(&error);
                        root.toast_err(error_text(&error), cx);
                    }
                }
                cx.notify();
            },
        );
    }

    fn logout_admin_flow(&mut self, _cx: &mut Context<Self>) {
        self.browser_login = None;
        self.browser_login_error.clear();
        self.dispatch(
            |state| async move { state.admin_logout().await },
            |result, root, cx| {
                if let Err(error) = result {
                    root.toast_err(error_text(&error), cx);
                }
                root.refresh_status(true, cx);
                root.tokens.clear();
                root.toast_info(
                    pick("已退出管理员登录", "Logged out of administrator session"),
                    cx,
                );
            },
        );
    }

    fn start_browser_login_flow(&mut self, cx: &mut Context<Self>) {
        if self.browser_login_loading {
            return;
        }
        self.browser_login_loading = true;
        self.browser_login_error.clear();
        cx.notify();
        self.dispatch(
            |state| async move { state.start_browser_login().await },
            |result, root, cx| {
                root.browser_login_loading = false;
                match result {
                    Ok(start) => {
                        if let Some(url) = root.browser_auth_url(&start) {
                            cx.open_url(&url);
                        }
                        root.browser_login = Some(start);
                        root.browser_login_error.clear();
                        root.browser_login_last_poll = Instant::now();
                    }
                    Err(error) => {
                        root.browser_login_error = error_text(&error);
                    }
                }
                cx.notify();
            },
        );
    }

    fn browser_auth_url(&self, start: &DeviceLoginStart) -> Option<String> {
        if start.verification_path.starts_with("http://")
            || start.verification_path.starts_with("https://")
        {
            return Some(start.verification_path.clone());
        }
        let base = self
            .config
            .as_ref()?
            .server_url
            .trim_end_matches('/')
            .to_string();
        if base.is_empty() {
            return None;
        }
        if start.verification_path.starts_with('/') {
            Some(format!("{base}{}", start.verification_path))
        } else {
            Some(format!("{base}/{}", start.verification_path))
        }
    }

    fn reopen_browser_auth(&mut self, cx: &mut Context<Self>) {
        if let Some(start) = self.browser_login.clone() {
            if let Some(url) = self.browser_auth_url(&start) {
                cx.open_url(&url);
            }
            self.browser_login_last_poll = Instant::now();
        }
    }

    fn poll_browser_login(&mut self, _cx: &mut Context<Self>) {
        let Some(login) = self.browser_login.clone() else {
            return;
        };
        let code = login.device_code.clone();
        self.dispatch(
            move |state| async move { state.poll_browser_login(code).await },
            |result, root, cx| {
                match result {
                    Ok(poll) if poll.status == "approved" => {
                        root.browser_login = None;
                        root.browser_login_error.clear();
                        let username = poll.username.unwrap_or_default();
                        root.add_event(
                            pick(
                                format!("管理员 {username} 已登录"),
                                format!("Administrator {username} logged in"),
                            ),
                            Tone::Ok,
                        );
                        root.toast_ok(
                            pick(
                                format!("管理员 {username} 已登录"),
                                format!("Administrator {username} logged in"),
                            ),
                            cx,
                        );
                        root.refresh_status(true, cx);
                        root.refresh_tokens(true, cx);
                        root.load_admin_overview(true, cx);
                    }
                    Ok(_) => {}
                    Err(error) => {
                        root.browser_login_error = error_text(&error);
                        root.browser_login = None;
                    }
                }
                cx.notify();
            },
        );
    }

    fn create_token_flow(&mut self, cx: &mut Context<Self>) {
        if self.settings_creating_token {
            return;
        }
        let name = self
            .read_input(&self.inputs.token_name, cx)
            .trim()
            .to_string();
        if name.is_empty() {
            self.toast_err(
                pick("请先填写判题机名称", "Please enter a judge name first"),
                cx,
            );
            return;
        }
        self.settings_creating_token = true;
        cx.notify();
        self.dispatch(
            move |state| async move { state.admin_create_token(name).await },
            |result, root, cx| {
                root.settings_creating_token = false;
                match result {
                    Ok(created) => {
                        root.tokens.retain(|token| token.id != created.token.id);
                        root.tokens.insert(0, created.token.clone());
                        root.created_raw_token = Some(created.raw_token);
                        root.set_input(&root.inputs.token_name.clone(), "", cx);
                        root.add_event(
                            pick(
                                format!("已创建判题令牌「{}」", created.token.name),
                                format!("Judge token \"{}\" created", created.token.name),
                            ),
                            Tone::Ok,
                        );
                    }
                    Err(error) => root.toast_err(error_text(&error), cx),
                }
                cx.notify();
            },
        );
    }

    fn revoke_token_flow(
        &mut self,
        token: JudgeTokenInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            format!("撤销「{}」后，使用该令牌的判题机将无法重连。此操作不可恢复。", token.name),
            format!("After revoking \"{}\", judges using that token cannot reconnect. This cannot be undone.", token.name),
        );
        let id = token.id;
        let name = token.name.clone();
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("撤销令牌", "Revoke Token"),
            move |root, _cx| {
                let name_clone = name.clone();
                root.dispatch(
                    move |state| async move { state.admin_revoke_token(id).await },
                    move |result, root, cx| match result {
                        Ok(()) => {
                            for item in &mut root.tokens {
                                if item.id == id {
                                    item.is_active = false;
                                }
                            }
                            root.add_event(
                                pick(
                                    format!("已撤销判题令牌「{name_clone}」"),
                                    format!("Judge token \"{name_clone}\" revoked"),
                                ),
                                Tone::Warn,
                            );
                            root.toast_ok(pick("令牌已撤销", "Token revoked"), cx);
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
        );
    }

    fn backup_now_flow(&mut self, cx: &mut Context<Self>) {
        let steps = vec![
            pick("创建数据库转储", "Create database dump"),
            pick("写入备份文件", "Write backup file"),
            pick("刷新备份列表", "Refresh backup list"),
        ];
        self.run_busy(
            cx,
            pick("正在创建备份", "Creating backup"),
            steps,
            |state| async move { state.backup_now().await },
            |root, info, cx| {
                root.refresh_backups(cx);
                root.add_event(
                    pick(
                        format!("备份已创建：{}", info.name),
                        format!("Backup created: {}", info.name),
                    ),
                    Tone::Ok,
                );
                root.toast_ok(
                    pick(
                        format!("备份已创建（{}）", info.name),
                        format!("Backup created ({})", info.name),
                    ),
                    cx,
                );
            },
        );
    }

    fn restore_backup_flow(
        &mut self,
        backup: BackupInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            format!("将使用「{}」（{}）覆盖当前数据库。恢复期间请勿关闭应用或停止 Docker。确定继续吗？", backup.name, backup.created_at),
            format!("Use \"{}\" ({}) to overwrite the current database? Do not close the app or stop Docker during restore.", backup.name, backup.created_at),
        );
        let name = backup.name.clone();
        let path = backup.path.clone();
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("恢复备份", "Restore Backup"),
            move |root, cx| {
                let path_clone = path.clone();
                let name_clone = name.clone();
                let steps = vec![
                    pick("停止写入", "Pause writes"),
                    pick("恢复数据库", "Restore database"),
                    pick("刷新服务状态", "Refresh status"),
                ];
                let title = pick("正在恢复备份", "Restoring backup");
                root.run_busy(
                    cx,
                    title,
                    steps,
                    move |state| async move { state.restore_backup(path_clone).await },
                    move |root, _, cx| {
                        root.refresh_status(true, cx);
                        root.add_event(
                            pick(
                                format!("已从备份恢复：{name_clone}"),
                                format!("Restored from backup: {name_clone}"),
                            ),
                            Tone::Ok,
                        );
                        root.toast_ok(pick("备份已恢复", "Backup restored"), cx);
                    },
                );
            },
        );
    }

    fn choose_backup_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(pick("选择备份文件", "Choose backup file").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                if let Some(path) = paths.first() {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("backup.sql")
                        .to_string();
                    let info = BackupInfo {
                        name,
                        path: path.to_string_lossy().into_owned(),
                        size: 0,
                        created_at: String::new(),
                    };
                    let _ = this.update_in(cx, |root, window, cx| {
                        root.restore_external_backup(info, window, cx);
                    });
                }
            }
        })
        .detach();
    }

    fn restore_external_backup(
        &mut self,
        backup: BackupInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = pick(
            format!(
                "将使用所选文件「{}」覆盖当前数据库。恢复期间请勿关闭应用或停止 Docker。确定继续吗？",
                backup.name
            ),
            format!(
                "Use the selected file \"{}\" to overwrite the current database? Do not close the app or stop Docker during restore.",
                backup.name
            ),
        );
        let name = backup.name.clone();
        let path = backup.path.clone();
        self.confirm_prompt(
            window,
            cx,
            message,
            pick("恢复备份", "Restore Backup"),
            move |root, cx| {
                let path_clone = path.clone();
                let name_clone = name.clone();
                let steps = vec![
                    pick("停止写入", "Pause writes"),
                    pick("恢复数据库", "Restore database"),
                    pick("刷新服务状态", "Refresh status"),
                ];
                root.run_busy(
                    cx,
                    pick("正在恢复备份", "Restoring backup"),
                    steps,
                    move |state| async move { state.restore_backup(path_clone).await },
                    move |root, _, cx| {
                        root.refresh_status(true, cx);
                        root.add_event(
                            pick(
                                format!("已从备份恢复：{name_clone}"),
                                format!("Restored from backup: {name_clone}"),
                            ),
                            Tone::Ok,
                        );
                        root.toast_ok(pick("备份已恢复", "Backup restored"), cx);
                    },
                );
            },
        );
    }

    fn choose_data_dir(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(pick("选择数据目录", "Choose data directory").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                if let Some(path) = paths.first() {
                    let text = path.to_string_lossy().into_owned();
                    let _ = this.update(cx, |root, cx| {
                        root.set_input(&root.inputs.data_dir.clone(), text, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn export_logs_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lines: Vec<LogLine> = self.filtered_logs(cx);
        if lines.is_empty() {
            self.toast_info(pick("没有可导出的日志", "No logs to export"), cx);
            return;
        }
        let text = lines
            .iter()
            .map(|line| {
                format!(
                    "{} [{}] {}: {}",
                    line.time,
                    line.level.label(),
                    line.service,
                    line.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let directory = self
            .config
            .as_ref()
            .map(|config| PathBuf::from(&config.data_dir))
            .unwrap_or_else(|| PathBuf::from("."));
        let default_name = format!(
            "hgoj-deploy-{}.log",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        );
        let receiver = cx.prompt_for_new_path(&directory, Some(&default_name));
        let _ = window;
        let count = lines.len();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = receiver.await {
                let result = std::fs::write(&path, text);
                let _ = this.update(cx, |root, cx| match result {
                    Ok(()) => root.toast_ok(
                        pick(
                            format!("已导出 {count} 行日志到 {}", path.display()),
                            format!("Exported {count} log lines to {}", path.display()),
                        ),
                        cx,
                    ),
                    Err(error) => root.toast_err(
                        pick(
                            format!("导出失败：{error}"),
                            format!("Export failed: {error}"),
                        ),
                        cx,
                    ),
                });
            }
        })
        .detach();
    }

    fn build_config_from_inputs(&self, cx: &App) -> Result<DeployConfig, String> {
        let Some(config) = &self.config else {
            return Err(pick("配置尚未加载", "Configuration is not loaded yet"));
        };
        let port_text = self.read_input(&self.inputs.port, cx);
        let port: u16 = port_text
            .trim()
            .parse()
            .map_err(|_| pick("端口需在 1–65535 之间", "Port must be between 1 and 65535"))?;
        if port == 0 {
            return Err(pick(
                "端口需在 1–65535 之间",
                "Port must be between 1 and 65535",
            ));
        }
        let server_url = self
            .read_input(&self.inputs.server_url, cx)
            .trim()
            .to_string();
        if !server_url.starts_with("http://") && !server_url.starts_with("https://") {
            return Err(pick(
                "服务地址需以 http:// 或 https:// 开头",
                "Service address must start with http:// or https://",
            ));
        }
        let data_dir = self
            .read_input(&self.inputs.data_dir, cx)
            .trim()
            .to_string();
        if data_dir.is_empty() {
            return Err(pick("请填写数据目录", "Enter a data directory"));
        }
        let judge_server_url = self
            .read_input(&self.inputs.judge_server_url, cx)
            .trim()
            .to_string();
        if config.role == Role::Judge
            && !judge_server_url.starts_with("http://")
            && !judge_server_url.starts_with("https://")
        {
            return Err(pick(
                "主控端地址需以 http:// 或 https:// 开头",
                "Master URL must start with http:// or https://",
            ));
        }
        let mut next = config.clone();
        next.port = port;
        next.server.bind_addr = next_bind(self.read_input(&self.inputs.bind_addr, cx));
        next.server_url = server_url;
        next.data_dir = data_dir;
        next.admin = AdminConfig {
            username: {
                let value = self
                    .read_input(&self.inputs.admin_username, cx)
                    .trim()
                    .to_string();
                if value.is_empty() {
                    "admin".into()
                } else {
                    value
                }
            },
            email: self
                .read_input(&self.inputs.admin_email, cx)
                .trim()
                .to_string(),
            remember: true,
        };
        next.judge = JudgeConfig {
            name: {
                let value = self
                    .read_input(&self.inputs.judge_name, cx)
                    .trim()
                    .to_string();
                if value.is_empty() {
                    config.judge.name.clone()
                } else {
                    value
                }
            },
            server_url: if judge_server_url.is_empty() {
                config.judge.server_url.clone()
            } else {
                judge_server_url
            },
            instances: self.judge_instances.max(1),
            concurrency: self.judge_concurrency.max(1),
            auto_reconnect: true,
        };
        next.server.auto_local_judge = self.settings_auto_local_judge;
        next.server.local_judge_concurrency = self.settings_local_concurrency.max(1);
        next.image_mode = ImageMode::Release;
        next.image_platform = non_empty(self.settings_image_platform.clone());
        next.custom_images = CustomImages {
            api: non_empty(self.read_input(&self.inputs.custom_api, cx)),
            judge: non_empty(self.read_input(&self.inputs.custom_judge, cx)),
            web: non_empty(self.read_input(&self.inputs.custom_web, cx)),
        };
        Ok(next)
    }

    fn sync_config_from_inputs(&self, config: &mut DeployConfig, cx: &App) -> Result<(), String> {
        let next = self.build_config_from_inputs(cx)?;
        *config = next;
        Ok(())
    }

    fn save_judge_role_config(&mut self, cx: &mut Context<Self>) {
        let next = match self.build_config_from_inputs(cx) {
            Ok(config) => config,
            Err(error) => {
                self.toast_err(error, cx);
                return;
            }
        };
        self.dispatch(
            move |state| async move { state.save_config(next, None, None).await },
            |result, root, cx| match result {
                Ok(view) => {
                    root.apply_config_view(view, cx);
                    root.toast_ok(pick("判题机配置已保存", "Judge configuration saved"), cx);
                    root.start_judge_flow(cx);
                }
                Err(error) => root.toast_err(error_text(&error), cx),
            },
        );
    }

    fn save_settings_flow(&mut self, cx: &mut Context<Self>) {
        if self.settings_saving || self.settings_port_checking {
            return;
        }
        let next = match self.build_config_from_inputs(cx) {
            Ok(config) => config,
            Err(error) => {
                self.toast_err(error, cx);
                return;
            }
        };
        let password = self.read_input(&self.inputs.admin_password, cx);
        let password_opt = non_empty(password);
        if next.role == Role::Server {
            let port = next.port;
            self.settings_port_checking = true;
            cx.notify();
            self.dispatch(
                move |state| async move { state.check_port(port).await },
                move |result, root, cx| {
                    root.settings_port_checking = false;
                    match result {
                        Ok(check) if check.available => {
                            root.settings_port_check = Some(check);
                            root.finish_save_settings(next, password_opt, cx);
                        }
                        Ok(check) => {
                            let message = port_reason_text(
                                &check.reason_code,
                                &check.reason,
                                &check.reason_params,
                            );
                            root.settings_port_check = Some(check);
                            root.toast_err(message, cx);
                            cx.notify();
                        }
                        Err(error) => {
                            root.toast_err(error_text(&error), cx);
                            cx.notify();
                        }
                    }
                },
            );
        } else {
            self.finish_save_settings(next, password_opt, cx);
        }
    }

    fn finish_save_settings(
        &mut self,
        next: DeployConfig,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.settings_saving = true;
        cx.notify();
        self.dispatch(
            move |state| async move { state.save_config(next, password, None).await },
            |result, root, cx| {
                root.settings_saving = false;
                match result {
                    Ok(view) => {
                        root.set_input(&root.inputs.admin_password.clone(), "", cx);
                        root.apply_config_view(view, cx);
                        root.add_event(zh_en("设置已保存", "Settings saved"), Tone::Ok);
                        root.toast_ok(pick("设置已保存", "Settings saved"), cx);
                        root.refresh_status(true, cx);
                        if root.admin_password_set {
                            root.refresh_tokens(true, cx);
                        }
                    }
                    Err(error) => root.toast_err(error_text(&error), cx),
                }
                cx.notify();
            },
        );
    }

    fn discard_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(config) = self.config.clone() {
            self.set_inputs_from_config(&config, cx);
            self.set_input(&self.inputs.admin_password.clone(), "", cx);
            self.settings_port_check = None;
            self.toast_info(pick("已放弃未保存的修改", "Unsaved changes discarded"), cx);
            cx.notify();
        }
    }

    fn check_settings_port(&mut self, cx: &mut Context<Self>) {
        let port_text = self.read_input(&self.inputs.port, cx);
        let Ok(port) = port_text.trim().parse::<u16>() else {
            self.toast_err(
                pick("端口需在 1–65535 之间", "Port must be between 1 and 65535"),
                cx,
            );
            return;
        };
        if port == 0 {
            self.toast_err(
                pick("端口需在 1–65535 之间", "Port must be between 1 and 65535"),
                cx,
            );
            return;
        }
        self.settings_port_checking = true;
        cx.notify();
        self.dispatch(
            move |state| async move { state.check_port(port).await },
            |result, root, cx| {
                root.settings_port_checking = false;
                match result {
                    Ok(check) => root.settings_port_check = Some(check),
                    Err(error) => root.toast_err(error_text(&error), cx),
                }
                cx.notify();
            },
        );
    }

    fn copy_text(&mut self, text: String, ok_message: impl Into<String>, cx: &mut Context<Self>) {
        if text.is_empty() {
            self.toast_err(pick("没有可复制的内容", "Nothing to copy"), cx);
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toast_ok(ok_message, cx);
    }

    fn open_url(&mut self, url: String, cx: &mut Context<Self>) {
        if url.is_empty() {
            return;
        }
        cx.open_url(&url);
        self.toast_info(
            pick(
                format!("已在系统浏览器打开 {url}"),
                format!("Opened {url} in the default browser"),
            ),
            cx,
        );
    }

    fn open_path(&mut self, path: String, cx: &mut Context<Self>) {
        if !path.is_empty() {
            let _ = std::fs::create_dir_all(&path);
            cx.open_with_system(Path::new(&path));
        }
    }

    fn reveal_path(&mut self, path: String, cx: &mut Context<Self>) {
        if !path.is_empty() {
            cx.reveal_path(Path::new(&path));
        }
    }

    fn disconnect_node_flow(
        &mut self,
        node_id: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        let title = pick("断开判题节点", "Disconnect Judge Node");
        let message = pick(
            format!("确定向节点「{display_name}」({node_id}) 发送断开指令吗？"),
            format!("Send disconnect command to node \"{display_name}\" ({node_id})?"),
        );
        let warning = Some(pick(
            "正在判题的任务会在超时或重连后重新调度；若远程容器设置了自动重启，它可能会很快重新上线。",
            "Active jobs will be rescheduled; if the remote container auto-restarts, it may reconnect shortly.",
        ));
        self.ask_confirm(
            title,
            message,
            warning,
            pick("断开节点", "Disconnect"),
            true,
            move |root, _cx| {
                let nid = node_id.clone();
                let label = display_name.clone();
                root.dispatch(
                    move |state| async move { state.admin_disconnect_node(nid, None).await },
                    move |result, root, cx| match result {
                        Ok(()) => {
                            root.add_event(
                                pick(
                                    format!("已断开判题节点 {label}"),
                                    format!("Disconnected judge node {label}"),
                                ),
                                Tone::Warn,
                            );
                            root.toast_ok(pick("已发送断开指令", "Disconnect command sent"), cx);
                            root.load_admin_overview(true, cx);
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
            cx,
        );
    }

    fn delete_backup_flow(&mut self, backup: BackupInfo, cx: &mut Context<Self>) {
        let path = backup.path.clone();
        let name = backup.name.clone();
        self.ask_confirm(
            pick("删除备份文件", "Delete Backup File"),
            pick(
                format!("确定永久删除备份「{name}」吗？"),
                format!("Permanently delete backup \"{name}\"?"),
            ),
            Some(pick("此操作不可撤销。", "This action cannot be undone.")),
            pick("删除备份", "Delete Backup"),
            true,
            move |root, _cx| {
                let delete_path = path.clone();
                let deleted_name = name.clone();
                root.dispatch(
                    move |state| async move { state.delete_backup(delete_path).await },
                    move |result, root, cx| match result {
                        Ok(()) => {
                            root.add_event(
                                pick(
                                    format!("已删除备份 {deleted_name}"),
                                    format!("Deleted backup {deleted_name}"),
                                ),
                                Tone::Neutral,
                            );
                            root.toast_ok(pick("备份已删除", "Backup deleted"), cx);
                            root.refresh_backups(cx);
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
            cx,
        );
    }

    fn reset_wizard_flow(&mut self, cx: &mut Context<Self>) {
        self.ask_confirm(
            pick("重新运行初始化向导", "Re-run Setup Wizard"),
            pick(
                "将返回首启向导以切换主控端/判题机角色或重新配置基本参数。",
                "Return to the setup wizard to switch between Master / Judge role or reconfigure initial settings.",
            ),
            Some(pick(
                "不会删除数据库或数据卷；已运行的容器不会被自动停止。",
                "Your database and volumes will not be deleted; running containers are not automatically stopped.",
            )),
            pick("进入向导", "Open Wizard"),
            false,
            |root, _cx| {
                root.dispatch(
                    |state| async move { state.reset_wizard().await },
                    |result, root, cx| match result {
                        Ok(view) => {
                            root.apply_config_view(view, cx);
                            root.wizard.step = 1;
                            root.wizard.done = false;
                            root.wizard.error = None;
                            root.wizard_load_checks(cx);
                            cx.notify();
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
            cx,
        );
    }

    fn clear_all_data_flow(&mut self, cx: &mut Context<Self>) {
        self.ask_confirm(
            pick("清除全部数据并重新引导", "Clear All Data & Reset"),
            pick(
                "将停止并移除所有 hgoj-deploy 容器与 Docker 数据卷（pgdata / problem_data / asset_data / rustfs_data），清空本地配置、密钥、编排文件、日志与数据库备份，随后从首次启动向导重新开始。",
                "This stops and removes all hgoj-deploy containers and Docker volumes (pgdata / problem_data / asset_data / rustfs_data), deletes local configs, secrets, compose files, logs, and backups, then restarts from the setup wizard.",
            ),
            Some(pick(
                "高危操作且不可恢复！所有比赛、题目、用户、提交记录与本地备份都会被永久删除。",
                "Irreversible action! All contests, problems, users, submissions, and local backups will be permanently deleted.",
            )),
            pick("确认清除并重置", "Clear Everything & Reset"),
            true,
            |root, cx| {
                let steps = vec![
                    pick("停止并移除容器与数据卷", "Stop & remove containers and volumes"),
                    pick("清理本地配置、密钥与备份", "Clean local config, secrets & backups"),
                    pick("重置并进入初始化向导", "Reset and launch setup wizard"),
                ];
                root.run_busy(
                    cx,
                    pick("正在清除全部数据", "Clearing All Data"),
                    steps,
                    |state| async move { state.clear_all_data().await },
                    |root, view, cx| {
                        root.bootstrapped = false;
                        root.status = None;
                        root.status_error.clear();
                        root.judge_running = None;
                        root.judge_started_at = None;
                        root.admin_overview = None;
                        root.admin_overview_error.clear();
                        root.backups.clear();
                        root.backups_error.clear();
                        root.tokens.clear();
                        root.tokens_error.clear();
                        root.created_raw_token = None;
                        root.events.clear();
                        root.logs.clear();
                        root.log_new_count = 0;
                        root.log_error = None;
                        root.browser_login = None;
                        root.browser_login_error.clear();
                        root.compose_preview = None;
                        root.compose_preview_error.clear();
                        root.settings_port_check = None;
                        root.advanced_open = false;
                        root.version_picker_open = false;
                        root.more_menu_open = false;
                        root.doctor_open = false;
                        root.add_judge_open = false;
                        root.env_editor_open = false;
                        root.env_entries.clear();
                        root.env_error.clear();
                        root.access_info = None;
                        root.remote_detail = None;
                        root.wizard.step = 1;
                        root.wizard.done = false;
                        root.wizard.running = false;
                        root.wizard.error = None;
                        root.wizard.validation_error.clear();
                        root.wizard.port_check = None;
                        root.wizard.checks.clear();
                        root.apply_config_view(view, cx);
                        let fresh_pw = Self::generate_password();
                        root.set_input(&root.inputs.admin_password.clone(), fresh_pw, cx);
                        root.set_input(&root.inputs.judge_token.clone(), "", cx);
                        root.wizard_load_checks(cx);
                        root.load_versions(false, cx);
                        root.toast_ok(
                            pick(
                                "已清除全部数据，请重新完成初始化引导",
                                "All data cleared; starting fresh setup wizard",
                            ),
                            cx,
                        );
                    },
                );
            },
            cx,
        );
    }

    fn load_compose_preview(&mut self, cx: &mut Context<Self>) {
        if self.compose_preview_loading {
            return;
        }
        self.compose_preview_loading = true;
        self.compose_preview_error.clear();
        cx.notify();
        self.dispatch(
            |state| async move { state.compose_preview().await },
            |result, root, cx| {
                root.compose_preview_loading = false;
                match result {
                    Ok(yaml) => root.compose_preview = Some(yaml),
                    Err(error) => root.compose_preview_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn open_env_editor(&mut self, service: impl Into<String>, cx: &mut Context<Self>) {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        let svc = if role == Role::Judge {
            "judge".to_string()
        } else {
            let s = service.into();
            if s.starts_with("judge") {
                "judge".to_string()
            } else if hgoj_deploy_core::compose::is_editable_service(&s) {
                s
            } else {
                "api".to_string()
            }
        };
        self.env_editor_open = true;
        self.env_editor_service = svc.clone();
        self.env_error.clear();
        self.set_input(&self.inputs.env_key.clone(), "", cx);
        self.set_input(&self.inputs.env_value.clone(), "", cx);
        self.set_input(&self.inputs.env_search.clone(), "", cx);
        self.load_service_env(svc, cx);
        cx.notify();
    }

    fn load_service_env(&mut self, service: String, cx: &mut Context<Self>) {
        self.env_loading = true;
        self.env_error.clear();
        cx.notify();
        self.dispatch(
            move |state| async move { state.get_service_env(service).await },
            |result, root, cx| {
                root.env_loading = false;
                match result {
                    Ok(entries) => root.env_entries = entries,
                    Err(error) => root.env_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn save_env_entry_flow(&mut self, cx: &mut Context<Self>) {
        if self.env_saving {
            return;
        }
        let key = self.read_input(&self.inputs.env_key, cx).trim().to_string();
        let value = self.read_input(&self.inputs.env_value, cx);
        if key.is_empty() {
            self.env_error = pick("请输入环境变量名", "Enter an environment variable name");
            cx.notify();
            return;
        }
        let service = self.env_editor_service.clone();
        let svc_reload = service.clone();
        let key_label = key.clone();
        self.env_saving = true;
        self.env_error.clear();
        cx.notify();
        self.dispatch(
            move |state| async move { state.set_service_env(service, key, value).await },
            move |result, root, cx| {
                root.env_saving = false;
                match result {
                    Ok(view) => {
                        root.apply_config_view(view, cx);
                        root.set_input(&root.inputs.env_key.clone(), "", cx);
                        root.set_input(&root.inputs.env_value.clone(), "", cx);
                        root.compose_preview = None;
                        root.load_service_env(svc_reload, cx);
                        root.toast_ok(
                            pick(
                                format!("已保存 {key_label}，点击「应用并重建容器」使其生效"),
                                format!(
                                    "Saved {key_label}; click \"Apply & Recreate\" to take effect"
                                ),
                            ),
                            cx,
                        );
                    }
                    Err(error) => {
                        root.env_error = error_text(&error);
                    }
                }
                cx.notify();
            },
        );
    }

    fn remove_env_entry_flow(&mut self, key: String, cx: &mut Context<Self>) {
        if self.env_saving {
            return;
        }
        let service = self.env_editor_service.clone();
        let svc_reload = service.clone();
        let key_label = key.clone();
        self.env_saving = true;
        self.env_error.clear();
        cx.notify();
        self.dispatch(
            move |state| async move { state.remove_service_env(service, key).await },
            move |result, root, cx| {
                root.env_saving = false;
                match result {
                    Ok(view) => {
                        root.apply_config_view(view, cx);
                        root.compose_preview = None;
                        root.load_service_env(svc_reload, cx);
                        root.toast_ok(
                            pick(
                                format!("已恢复 {key_label} 为默认值"),
                                format!("Reset {key_label} to default"),
                            ),
                            cx,
                        );
                    }
                    Err(error) => root.env_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn import_env_from_clipboard_flow(&mut self, cx: &mut Context<Self>) {
        if self.env_saving {
            return;
        }
        let Some(raw) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            self.toast_err(
                pick(
                    "剪贴板为空，请先复制 KEY=VALUE 内容",
                    "Clipboard is empty; copy KEY=VALUE lines first",
                ),
                cx,
            );
            return;
        };
        if raw.trim().is_empty() {
            self.toast_err(
                pick(
                    "剪贴板为空，请先复制 KEY=VALUE 内容",
                    "Clipboard is empty; copy KEY=VALUE lines first",
                ),
                cx,
            );
            return;
        }
        let service = self.env_editor_service.clone();
        let svc_reload = service.clone();
        self.env_saving = true;
        self.env_error.clear();
        cx.notify();
        self.dispatch(
            move |state| async move { state.import_service_env(service, raw).await },
            move |result, root, cx| {
                root.env_saving = false;
                match result {
                    Ok((view, count)) => {
                        root.apply_config_view(view, cx);
                        root.compose_preview = None;
                        root.load_service_env(svc_reload, cx);
                        root.toast_ok(
                            pick(
                                format!("已导入 {count} 项环境变量覆盖"),
                                format!("Imported {count} env override(s)"),
                            ),
                            cx,
                        );
                    }
                    Err(error) => root.env_error = error_text(&error),
                }
                cx.notify();
            },
        );
    }

    fn copy_env_value_flow(&mut self, entry: ServiceEnvEntry, cx: &mut Context<Self>) {
        if entry.overridden || !entry.sensitive {
            if entry.value.is_empty() {
                self.toast_info(
                    pick(
                        format!("{} 当前值为空字符串", entry.key),
                        format!("{} is currently empty", entry.key),
                    ),
                    cx,
                );
                return;
            }
            self.copy_text(
                entry.value,
                pick(
                    format!("已复制 {} 的值", entry.key),
                    format!("Copied value of {}", entry.key),
                ),
                cx,
            );
            return;
        }
        let service = self.env_editor_service.clone();
        let key = entry.key;
        let key_toast = key.clone();
        self.dispatch(
            move |state| async move { state.reveal_service_env_value(service, key).await },
            move |result, root, cx| match result {
                Ok(value) => {
                    if value.is_empty() {
                        root.toast_info(
                            pick(
                                format!("{key_toast} 当前值为空字符串"),
                                format!("{key_toast} is currently empty"),
                            ),
                            cx,
                        );
                    } else {
                        root.copy_text(
                            value,
                            pick(
                                format!("已复制 {key_toast} 的值"),
                                format!("Copied value of {key_toast}"),
                            ),
                            cx,
                        );
                    }
                }
                Err(error) => root.toast_err(error_text(&error), cx),
            },
        );
    }

    fn export_env_to_clipboard_flow(&mut self, cx: &mut Context<Self>) {
        let lines: Vec<String> = self
            .env_entries
            .iter()
            .filter(|e| e.overridden || !e.sensitive)
            .map(|e| format!("{}={}", e.key, e.value))
            .collect();
        if lines.is_empty() {
            self.toast_info(
                pick(
                    "当前服务没有可导出的非敏感环境变量",
                    "No non-sensitive env vars to export",
                ),
                cx,
            );
            return;
        }
        self.copy_text(
            lines.join("\n"),
            pick(
                format!("已复制 {} 项环境变量（KEY=VALUE）", lines.len()),
                format!("Copied {} env vars (KEY=VALUE)", lines.len()),
            ),
            cx,
        );
    }

    fn reset_service_env_flow(&mut self, cx: &mut Context<Self>) {
        let service = self.env_editor_service.clone();
        let label = Self::service_label(&service);
        self.ask_confirm(
            pick("清空自定义环境变量", "Reset Service Env Overrides"),
            pick(
                format!("确定清空「{label}」({service}) 的全部自定义环境变量覆盖并恢复默认吗？"),
                format!(
                    "Clear all custom env overrides for {label} ({service}) and restore defaults?"
                ),
            ),
            None,
            pick("恢复默认", "Reset Overrides"),
            true,
            move |root, _cx| {
                let svc = service.clone();
                let svc_reload = service.clone();
                root.dispatch(
                    move |state| async move { state.reset_service_env(svc).await },
                    move |result, root, cx| match result {
                        Ok(view) => {
                            root.apply_config_view(view, cx);
                            root.compose_preview = None;
                            root.load_service_env(svc_reload, cx);
                            root.toast_ok(
                                pick("已恢复默认环境变量", "Service env restored to defaults"),
                                cx,
                            );
                        }
                        Err(error) => root.toast_err(error_text(&error), cx),
                    },
                );
            },
            cx,
        );
    }

    fn apply_service_env_flow(&mut self, cx: &mut Context<Self>) {
        let service = self.env_editor_service.clone();
        let label = Self::service_label(&service);
        let steps = vec![
            pick(
                "写入最新 docker-compose.yml",
                "Write updated docker-compose.yml",
            ),
            pick(
                format!("重建 {label} ({service}) 容器"),
                format!("Recreate {label} ({service}) container"),
            ),
            pick("刷新服务状态", "Refresh service status"),
        ];
        let svc_exec = service.clone();
        self.run_busy(
            cx,
            pick(
                format!("正在应用 {label} 环境变量"),
                format!("Applying {label} Environment"),
            ),
            steps,
            move |state| async move { state.apply_service_env(svc_exec).await },
            move |root, status, cx| {
                root.apply_status(status);
                root.compose_preview = None;
                root.add_event(
                    pick(
                        format!("已应用 {label} ({service}) 环境变量"),
                        format!("Applied env for {label} ({service})"),
                    ),
                    Tone::Ok,
                );
                root.toast_ok(
                    pick(
                        format!("{label} 已按新环境变量重启生效"),
                        format!("{label} recreated with updated env"),
                    ),
                    cx,
                );
            },
        );
    }

    fn cycle_theme_mode(&mut self, cx: &mut Context<Self>) {
        let next = match self.theme_mode {
            ThemeMode::System => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::System,
        };
        self.set_theme_mode(next, cx);
    }

    fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        cx.set_global(UiThemeGlobal { mode });
        if let Some(config) = &mut self.config {
            config.theme = mode;
        }
        self.dispatch(
            move |state| async move { state.set_ui_preferences(Some(mode), None, None).await },
            |_, _, _| {},
        );
        cx.notify();
    }

    fn toggle_language(&mut self, cx: &mut Context<Self>) {
        let next = toggle_lang();
        let code = lang_code(next).to_string();
        if let Some(config) = &mut self.config {
            config.language = Some(code.clone());
        }
        self.dispatch(
            move |state| async move {
                state
                    .set_ui_preferences(None, Some(Some(code)), None)
                    .await
            },
            |_, _, _| {},
        );
        cx.notify();
    }

    fn dismiss_tip(&mut self, cx: &mut Context<Self>) {
        self.tip_dismissed = true;
        if let Some(config) = &mut self.config {
            config.tip_dismissed = true;
        }
        self.dispatch(
            |state| async move { state.set_ui_preferences(None, None, Some(true)).await },
            |_, _, _| {},
        );
        cx.notify();
    }

    fn is_settings_dirty(&self, cx: &App) -> bool {
        let Some(config) = &self.config else {
            return false;
        };
        if !self
            .read_input(&self.inputs.admin_password, cx)
            .trim()
            .is_empty()
        {
            return true;
        }
        match self.build_config_from_inputs(cx) {
            Ok(next) => {
                next.port != config.port
                    || next.server.bind_addr != config.server.bind_addr
                    || next.server_url != config.server_url
                    || next.data_dir != config.data_dir
                    || next.admin.username != config.admin.username
                    || next.admin.email != config.admin.email
                    || next.server.auto_local_judge != config.server.auto_local_judge
                    || next.server.local_judge_concurrency != config.server.local_judge_concurrency
                    || next.judge.name != config.judge.name
                    || next.judge.server_url != config.judge.server_url
                    || next.judge.instances != config.judge.instances
                    || next.judge.concurrency != config.judge.concurrency
                    || next.image_platform != config.image_platform
                    || next.custom_images.api != config.custom_images.api
                    || next.custom_images.judge != config.custom_images.judge
                    || next.custom_images.web != config.custom_images.web
            }
            Err(_) => true,
        }
    }

    fn visible_views(&self) -> Vec<ViewId> {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        [
            ViewId::Overview,
            ViewId::Services,
            ViewId::Judges,
            ViewId::Logs,
            ViewId::Backups,
            ViewId::Settings,
        ]
        .into_iter()
        .filter(|v| v.visible_for(role))
        .collect()
    }

    fn switch_view_by_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if !self
            .config
            .as_ref()
            .map(|c| c.wizard_completed)
            .unwrap_or(false)
        {
            return;
        }
        let views = self.visible_views();
        if let Some(&view) = views.get(idx) {
            self.set_view(view, cx);
        }
    }

    fn dismiss_top_overlay(&mut self, cx: &mut Context<Self>) {
        if self.confirm_dialog.take().is_some() {
            cx.notify();
            return;
        }
        if self.more_menu_open {
            self.more_menu_open = false;
            cx.notify();
            return;
        }
        if self.version_picker_open {
            self.version_picker_open = false;
            cx.notify();
            return;
        }
        if self.remote_detail.take().is_some() {
            cx.notify();
            return;
        }
        if self.access_info.take().is_some() {
            cx.notify();
            return;
        }
        if self.add_judge_open && !self.add_judge_busy {
            self.add_judge_open = false;
            cx.notify();
            return;
        }
        if self.doctor_open {
            self.doctor_open = false;
            cx.notify();
            return;
        }
        if self.env_editor_open && !self.env_saving {
            self.env_editor_open = false;
            cx.notify();
            return;
        }
        if let Some(busy) = &self.busy {
            if !busy.running {
                self.busy = None;
                cx.notify();
            }
        }
    }

    pub fn is_critical_task_running(&self) -> bool {
        self.wizard.running || self.busy.as_ref().map(|b| b.running).unwrap_or(false)
    }

    pub fn shutdown_runtime(&mut self) {
        if let Some(runtime) = &mut self.runtime {
            runtime.shutdown();
        }
    }

    pub fn quit_with_confirm(&mut self, cx: &mut Context<Self>) {
        if self.is_critical_task_running() {
            self.toast_err(
                pick(
                    "有任务正在执行，请等待完成后再退出",
                    "A task is currently running; please wait for it to finish before quitting",
                ),
                cx,
            );
            return;
        }
        self.ask_confirm(
            pick("退出 HGOJ Deploy", "Quit HGOJ Deploy"),
            pick(
                "退出应用不会自动停止正在运行的比赛服务，学生仍可继续访问。",
                "Quitting the app does not stop running contest services; students can still access the site.",
            ),
            Some(pick(
                "如需停止比赛服务，请先在概览页点击「停止服务」。",
                "To stop the contest services, click \"Stop Service\" in Overview first.",
            )),
            pick("退出应用", "Quit"),
            true,
            |root, cx| {
                root.shutdown_runtime();
                cx.quit();
            },
            cx,
        );
    }

    pub fn open_contest_site(&mut self, cx: &mut Context<Self>) {
        let url = self.server_url();
        if !url.is_empty() {
            self.open_url(url, cx);
        }
    }

    pub fn open_settings_view(&mut self, cx: &mut Context<Self>) {
        if self
            .config
            .as_ref()
            .map(|c| c.wizard_completed)
            .unwrap_or(false)
        {
            self.set_view(ViewId::Settings, cx);
        }
    }

    fn on_nav1(&mut self, _: &Nav1, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(0, cx);
    }
    fn on_nav2(&mut self, _: &Nav2, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(1, cx);
    }
    fn on_nav3(&mut self, _: &Nav3, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(2, cx);
    }
    fn on_nav4(&mut self, _: &Nav4, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(3, cx);
    }
    fn on_nav5(&mut self, _: &Nav5, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(4, cx);
    }
    fn on_nav6(&mut self, _: &Nav6, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_view_by_index(5, cx);
    }
    fn on_open_settings(&mut self, _: &OpenSettings, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_view(cx);
    }
    fn on_refresh_all(&mut self, _: &RefreshAll, _window: &mut Window, cx: &mut Context<Self>) {
        if self
            .config
            .as_ref()
            .map(|c| c.wizard_completed)
            .unwrap_or(false)
        {
            self.refresh_all(cx);
        }
    }
    fn on_close_overlay(&mut self, _: &CloseOverlay, _window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_top_overlay(cx);
    }
    fn on_quit_app(&mut self, _: &QuitApp, _window: &mut Window, cx: &mut Context<Self>) {
        self.quit_with_confirm(cx);
    }
    fn on_open_site(&mut self, _: &OpenSite, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_contest_site(cx);
    }
    fn on_hide_app(&mut self, _: &HideApp, _window: &mut Window, cx: &mut Context<Self>) {
        cx.hide();
    }

    fn filtered_logs(&self, cx: &App) -> Vec<LogLine> {
        let query = self
            .read_input(&self.inputs.logs_search, cx)
            .trim()
            .to_lowercase();
        self.logs
            .iter()
            .filter(|line| {
                if self.log_level_filter != "ALL" && line.level.label() != self.log_level_filter {
                    return false;
                }
                if self.log_service_filter == "judge" && !line.service.starts_with("judge") {
                    return false;
                }
                if self.log_service_filter != "all"
                    && self.log_service_filter != "judge"
                    && line.service != self.log_service_filter
                    && !line
                        .service
                        .starts_with(&format!("{}-", self.log_service_filter))
                {
                    return false;
                }
                if !query.is_empty()
                    && !format!("{} {}", line.service, line.message)
                        .to_lowercase()
                        .contains(&query)
                {
                    return false;
                }
                true
            })
            .cloned()
            .collect()
    }

    fn server_url(&self) -> String {
        let Some(config) = &self.config else {
            return String::new();
        };
        if config.role == Role::Judge {
            if !config.judge.server_url.is_empty() {
                return config.judge.server_url.clone();
            }
            return self
                .status
                .as_ref()
                .map(|s| s.server_url.clone())
                .unwrap_or_default();
        }
        if config.server_url.is_empty() {
            format!("http://127.0.0.1:{}", config.port)
        } else {
            config.server_url.clone()
        }
    }

    fn lan_url(&self) -> String {
        self.status
            .as_ref()
            .map(|status| status.lan_url.clone())
            .unwrap_or_else(|| {
                let config = self.config.as_ref();
                let port = config.map(|c| c.port).unwrap_or(8080);
                format!("http://127.0.0.1:{port}")
            })
    }

    fn remote_judges(&self) -> Vec<RemoteJudge> {
        self.config
            .as_ref()
            .map(|config| config.remote_judges.clone())
            .unwrap_or_default()
    }

    fn online_nodes(&self, cx: &App) -> Vec<hgoj_deploy_core::JudgeNodeInfo> {
        let local_ids: Vec<String> = self.local_judges(cx).into_iter().map(|j| j.id).collect();
        self.admin_overview
            .as_ref()
            .map(|overview| {
                overview
                    .nodes
                    .iter()
                    .filter(|node| !local_ids.contains(&node.node_id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn uptime_seconds(&self) -> u64 {
        let Some(status) = &self.status else {
            return 0;
        };
        let base = status.stack.uptime_secs;
        if !status.stack.running {
            return base;
        }
        // Use wall clock-ish delta from status fetch.
        base + self.status_fetched_at.elapsed().as_secs()
    }

    fn judge_elapsed_seconds(&self) -> u64 {
        self.judge_started_at
            .map(|started| started.elapsed().as_secs())
            .unwrap_or(0)
    }
}

fn normalize_service(left: &str) -> String {
    let trimmed = left.trim();
    let base = trimmed
        .trim_end_matches(|ch: char| ch.is_ascii_digit())
        .trim_end_matches('-');
    if matches!(base, "web" | "api" | "postgres" | "redis" | "rustfs") {
        base.to_string()
    } else {
        trimmed.to_string()
    }
}

fn infer_level(message: &str) -> LogLevel {
    let lower = message.to_lowercase();
    if lower.contains("error") || lower.contains("fatal") || lower.contains("panic") {
        LogLevel::Error
    } else if lower.contains("warn") {
        LogLevel::Warn
    } else if lower.contains("debug") || lower.contains("trace") {
        LogLevel::Debug
    } else {
        LogLevel::Info
    }
}

fn non_empty(value: String) -> Option<String> {
    let value = value.trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn next_bind(value: String) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "0.0.0.0".into()
    } else {
        trimmed.to_string()
    }
}

impl Focusable for AppRoot {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Drop for AppRoot {
    fn drop(&mut self) {
        self.poll_task = None;
    }
}
