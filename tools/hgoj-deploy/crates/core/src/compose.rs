use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_yaml::{Mapping, Value};

use crate::error::{DeployError, Result};
use crate::models::{DeployConfig, ImageMode, LocalJudge, Secrets};

pub const PROJECT_NAME: &str = "hgoj-deploy";

#[derive(Debug, Clone)]
pub struct ComposePlan {
    pub yaml: String,
    pub project: String,
    pub env: BTreeMap<String, String>,
}

fn map(pairs: Vec<(&str, Value)>) -> Value {
    let mut out = Mapping::new();
    for (key, value) in pairs {
        out.insert(Value::String(key.to_string()), value);
    }
    Value::Mapping(out)
}

fn s(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

fn seq(values: Vec<Value>) -> Value {
    Value::Sequence(values)
}

fn env_map(pairs: Vec<(&str, String)>) -> Value {
    map(pairs.into_iter().map(|(k, v)| (k, s(v))).collect())
}

fn build(context: &Path, dockerfile: &str) -> Value {
    map(vec![
        ("context", s(context.to_string_lossy().into_owned())),
        ("dockerfile", s(dockerfile)),
    ])
}

fn custom_image<'a>(kind: &str, config: &'a DeployConfig) -> Option<&'a str> {
    let value = match kind {
        "api" => config.custom_images.api.as_deref(),
        "judge" => config.custom_images.judge.as_deref(),
        "web" => config.custom_images.web.as_deref(),
        _ => None,
    };
    value.filter(|image| !image.trim().is_empty())
}

fn host_is_arm() -> bool {
    matches!(std::env::consts::ARCH, "aarch64" | "arm64")
}

fn platform_for(config: &DeployConfig, kind: &str) -> Option<String> {
    if let Some(platform) = config
        .image_platform
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        return Some(platform.to_string());
    }
    if !matches!(kind, "api" | "judge" | "web") || !host_is_arm() {
        return None;
    }
    if kind == "web" && custom_image("web", config).is_none() {
        return None;
    }
    let official = match custom_image(kind, config) {
        Some(image) => {
            image.starts_with("ghcr.io/joewt/hgoj-")
                || image.starts_with("ghcr.hgoj.ac/joewt/hgoj-")
                || image.starts_with("ghcr.nju.edu.cn/joewt/hgoj-")
        }
        None => config.image_mode == ImageMode::Release,
    };
    if official {
        Some("linux/amd64".to_string())
    } else {
        None
    }
}

fn apply_platform(service: &mut Value, config: &DeployConfig, kind: &str) {
    if let Some(platform) = platform_for(config, kind) {
        if let Some(mapping) = service.as_mapping_mut() {
            mapping.insert(s_key("platform"), s(platform));
        }
    }
}

fn image_name(kind: &str, config: &DeployConfig) -> String {
    if let Some(custom) = custom_image(kind, config) {
        return custom.to_string();
    }
    let env_key = format!("HGOJ_IMAGE_{}", kind.to_uppercase());
    if let Ok(value) = std::env::var(&env_key) {
        if !value.trim().is_empty() {
            return value;
        }
    }
    format!("ghcr.io/joewt/hgoj-{kind}:{}", config.image_tag)
}

fn image_or_build(config: &DeployConfig, image: &str, dockerfile: &str) -> Result<Value> {
    match config.image_mode {
        ImageMode::Build => {
            let root = hgoj_root(config)?;
            Ok(map(vec![("build", build(&root, dockerfile))]))
        }
        ImageMode::Release => Ok(map(vec![("image", s(image))])),
    }
}

pub fn hgoj_root(config: &DeployConfig) -> Result<PathBuf> {
    let Some(raw) = config.hgoj_dir.as_deref() else {
        return Err(DeployError::config(
            "HGOJ 源码目录未配置；请安装包内置资源或设置 HGOJ_DIR",
        ));
    };
    let root = PathBuf::from(raw);
    if !root.join("backend/Cargo.toml").is_file() {
        return Err(DeployError::config(format!(
            "{} 不是 HGOJ 源码根目录",
            root.display()
        )));
    }
    Ok(root)
}

pub fn hub_url(server_url: &str) -> Result<String> {
    let url = url::Url::parse(server_url)
        .map_err(|error| DeployError::config(format!("主控端地址无效: {error}")))?;
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        other => return Err(DeployError::config(format!("不支持的协议: {other}"))),
    };
    let host = url
        .host_str()
        .ok_or_else(|| DeployError::config("主控端地址缺少主机名"))?;
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Ok(format!("{scheme}://{host}{port}/api/v1/internal/judge/ws"))
}

fn postgres_service(secrets: &Secrets) -> Value {
    map(vec![
        ("image", s("postgres:18-alpine")),
        ("restart", s("unless-stopped")),
        (
            "environment",
            env_map(vec![
                ("POSTGRES_USER", "hgoj".into()),
                ("POSTGRES_PASSWORD", secrets.db_password.clone()),
                ("POSTGRES_DB", "hgoj".into()),
            ]),
        ),
        ("volumes", seq(vec![s("pgdata:/var/lib/postgresql")])),
        (
            "healthcheck",
            map(vec![
                (
                    "test",
                    seq(vec![s("CMD-SHELL"), s("pg_isready -U hgoj -d hgoj")]),
                ),
                ("interval", s("5s")),
                ("timeout", s("5s")),
                ("retries", Value::Number(12.into())),
            ]),
        ),
    ])
}

fn redis_service() -> Value {
    map(vec![
        ("image", s("redis:7-alpine")),
        ("restart", s("unless-stopped")),
        (
            "command",
            seq(vec![
                s("redis-server"),
                s("--save"),
                s(""),
                s("--appendonly"),
                s("no"),
            ]),
        ),
        (
            "healthcheck",
            map(vec![
                ("test", seq(vec![s("CMD"), s("redis-cli"), s("ping")])),
                ("interval", s("5s")),
                ("timeout", s("3s")),
                ("retries", Value::Number(12.into())),
            ]),
        ),
    ])
}

fn api_service(config: &DeployConfig, secrets: &Secrets) -> Result<Value> {
    let image = image_name("api", config);
    let mut service = if custom_image("api", config).is_some() {
        map(vec![("image", s(image))])
    } else {
        image_or_build(config, &image, "deploy/Dockerfile.backend")?
    };
    let mapping = service.as_mapping_mut().expect("service mapping");
    mapping.insert(s_key("restart"), s("unless-stopped"));
    mapping.insert(
        s_key("depends_on"),
        map(vec![
            ("postgres", map(vec![("condition", s("service_healthy"))])),
            ("redis", map(vec![("condition", s("service_healthy"))])),
        ]),
    );
    mapping.insert(
        s_key("environment"),
        env_map(vec![
            (
                "DATABASE_URL",
                format!("postgres://hgoj:{}@postgres:5432/hgoj", secrets.db_password),
            ),
            ("REDIS_URL", "redis://redis:6379".into()),
            ("BIND_ADDR", "0.0.0.0:8080".to_string()),
            ("PROBLEMS_DATA_DIR", "/data/problems".into()),
            ("COOKIE_SECURE", "false".into()),
            ("JUDGE_BOOTSTRAP_TOKEN", secrets.bootstrap_token.clone()),
            ("INIT_ADMIN_USERNAME", config.admin.username.clone()),
            ("INIT_ADMIN_EMAIL", config.admin.email.clone()),
            ("INIT_ADMIN_PASSWORD", secrets.admin_password.clone()),
            ("RUST_LOG", "info,hgoj_api=info".into()),
        ]),
    );
    mapping.insert(
        s_key("volumes"),
        seq(vec![s("problem_data:/data/problems")]),
    );
    mapping.insert(
        s_key("healthcheck"),
        map(vec![
            (
                "test",
                seq(vec![
                    s("CMD-SHELL"),
                    s("curl -sf http://127.0.0.1:8080/api/v1/health >/dev/null || exit 1"),
                ]),
            ),
            ("interval", s("5s")),
            ("timeout", s("3s")),
            ("start_period", s("10s")),
            ("retries", Value::Number(12.into())),
        ]),
    );
    apply_platform(&mut service, config, "api");
    Ok(service)
}

fn web_service(config: &DeployConfig) -> Result<Value> {
    let image = image_name("web", config);
    let web_image_override = std::env::var("HGOJ_IMAGE_WEB")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    let mut service = if custom_image("web", config).is_some() {
        map(vec![("image", s(image))])
    } else if config.image_mode == ImageMode::Build
        || (config.hgoj_dir.is_some() && !web_image_override)
    {
        let root = hgoj_root(config)?;
        map(vec![("build", build(&root, "deploy/Dockerfile.frontend"))])
    } else {
        map(vec![("image", s(image))])
    };
    let mapping = service.as_mapping_mut().expect("service mapping");
    mapping.insert(s_key("restart"), s("unless-stopped"));
    mapping.insert(
        s_key("depends_on"),
        map(vec![(
            "api",
            map(vec![("condition", s("service_healthy"))]),
        )]),
    );
    mapping.insert(s_key("ports"), seq(vec![s(format!("{}:80", config.port))]));
    mapping.insert(
        s_key("healthcheck"),
        map(vec![
            (
                "test",
                seq(vec![
                    s("CMD-SHELL"),
                    s("curl -sf http://127.0.0.1/api/v1/health >/dev/null || exit 1"),
                ]),
            ),
            ("interval", s("5s")),
            ("timeout", s("3s")),
            ("start_period", s("5s")),
            ("retries", Value::Number(12.into())),
        ]),
    );
    if custom_image("web", config).is_some() {
        apply_platform(&mut service, config, "web");
    }
    Ok(service)
}

fn s_key(key: &str) -> Value {
    Value::String(key.to_string())
}

fn judge_service(config: &DeployConfig, judge: &LocalJudge, token: &str) -> Result<Value> {
    let image = image_name("judge", config);
    let mut service = if custom_image("judge", config).is_some() {
        map(vec![("image", s(image))])
    } else {
        image_or_build(config, &image, "deploy/Dockerfile.judge")?
    };
    let mapping = service.as_mapping_mut().expect("service mapping");
    mapping.insert(s_key("profiles"), seq(vec![s("judge")]));
    mapping.insert(s_key("init"), Value::Bool(true));
    mapping.insert(s_key("restart"), s("unless-stopped"));
    mapping.insert(
        s_key("depends_on"),
        map(vec![(
            "web",
            map(vec![("condition", s("service_healthy"))]),
        )]),
    );
    mapping.insert(s_key("cap_add"), seq(vec![s("SYS_PTRACE")]));
    mapping.insert(s_key("security_opt"), seq(vec![s("seccomp:unconfined")]));
    mapping.insert(s_key("pids_limit"), Value::Number(512.into()));
    mapping.insert(s_key("mem_limit"), s("2g"));
    mapping.insert(
        s_key("environment"),
        env_map(vec![
            ("JUDGE_HUB_URL", "ws://web/api/v1/internal/judge/ws".into()),
            ("JUDGE_TOKEN", token.to_string()),
            ("JUDGE_WORKER_ID", judge.id.clone()),
            ("JUDGE_WORK_DIR", "/data/judge".into()),
            ("JUDGE_CACHE_DIR", "/data/judge-cache".into()),
            ("JUDGE_CACHE_MAX_BYTES", "2147483648".into()),
            ("JUDGE_CONCURRENCY", judge.concurrency.to_string()),
            ("JUDGE_USE_CHROOT", "false".into()),
            ("JUDGE_USE_PTRACE", "true".into()),
            ("JUDGE_USE_SECCOMP", "true".into()),
            ("JUDGE_USE_LANDLOCK", "true".into()),
            ("RUST_LOG", "info,hgoj_judge=info,hgoj_sandbox=info".into()),
        ]),
    );
    apply_platform(&mut service, config, "judge");
    Ok(service)
}

pub fn server_plan(config: &DeployConfig, secrets: &Secrets) -> Result<ComposePlan> {
    if config.image_mode == ImageMode::Build && !config.custom_images.all_set() {
        hgoj_root(config)?;
    }
    let mut services = Mapping::new();
    services.insert(s("postgres"), postgres_service(secrets));
    services.insert(s("redis"), redis_service());
    services.insert(s("api"), api_service(config, secrets)?);
    services.insert(s("web"), web_service(config)?);
    for judge in &config.local_judges {
        let token = secrets
            .local_tokens
            .get(&judge.id)
            .ok_or_else(|| DeployError::config(format!("判题机 {} 缺少令牌", judge.name)))?;
        services.insert(s(&judge.id), judge_service(config, judge, token)?);
    }
    let root = map(vec![
        ("name", s(PROJECT_NAME)),
        ("services", Value::Mapping(services)),
        (
            "volumes",
            map(vec![("pgdata", map(vec![])), ("problem_data", map(vec![]))]),
        ),
    ]);
    let yaml = serde_yaml::to_string(&root)?;
    Ok(ComposePlan {
        yaml,
        project: PROJECT_NAME.into(),
        env: BTreeMap::new(),
    })
}

pub fn judge_plan(config: &DeployConfig, token: &str) -> Result<ComposePlan> {
    let hub = hub_url(&config.judge.server_url)?;
    let image = image_name("judge", config);
    let mut service = if custom_image("judge", config).is_some() {
        map(vec![("image", s(image))])
    } else {
        image_or_build(config, &image, "deploy/Dockerfile.judge")?
    };
    let mapping = service.as_mapping_mut().expect("service mapping");
    mapping.insert(s_key("init"), Value::Bool(true));
    mapping.insert(
        s_key("restart"),
        s(if config.judge.auto_reconnect {
            "unless-stopped"
        } else {
            "no"
        }),
    );
    mapping.insert(s_key("cap_add"), seq(vec![s("SYS_PTRACE")]));
    mapping.insert(s_key("security_opt"), seq(vec![s("seccomp:unconfined")]));
    mapping.insert(s_key("pids_limit"), Value::Number(512.into()));
    mapping.insert(s_key("mem_limit"), s("2g"));
    mapping.insert(
        s_key("environment"),
        env_map(vec![
            ("JUDGE_HUB_URL", hub),
            ("JUDGE_TOKEN", token.to_string()),
            ("JUDGE_WORKER_ID", config.judge.name.clone()),
            ("JUDGE_CONCURRENCY", config.judge.concurrency.to_string()),
            ("JUDGE_WORK_DIR", "/data/judge".into()),
            ("JUDGE_CACHE_DIR", "/data/judge-cache".into()),
            ("JUDGE_USE_CHROOT", "false".into()),
            ("JUDGE_USE_PTRACE", "true".into()),
            ("JUDGE_USE_SECCOMP", "true".into()),
            ("JUDGE_USE_LANDLOCK", "true".into()),
            ("RUST_LOG", "info,hgoj_judge=info,hgoj_sandbox=info".into()),
        ]),
    );
    apply_platform(&mut service, config, "judge");
    let root = map(vec![
        ("name", s("hgoj-deploy-judge")),
        ("services", map(vec![("judge", service)])),
    ]);
    let yaml = serde_yaml::to_string(&root)?;
    Ok(ComposePlan {
        yaml,
        project: "hgoj-deploy-judge".into(),
        env: BTreeMap::new(),
    })
}

pub fn write_plan(dir: &Path, plan: &ComposePlan, file_name: &str) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(file_name);
    fs::write(&path, plan.yaml.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(path)
}

pub fn compose_interpolate_error() -> DeployError {
    DeployError::config("compose 文件包含未替换变量")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::LocalJudge;

    fn config(root: &Path) -> DeployConfig {
        DeployConfig {
            hgoj_dir: Some(root.to_string_lossy().into_owned()),
            image_mode: ImageMode::Build,
            local_judges: vec![LocalJudge {
                id: "judge-1".into(),
                name: "本机判题 1".into(),
                concurrency: 4,
                instances: 1,
                token_ref: "judge-1".into(),
                token_id: None,
                container_name: "hgoj-deploy-judge-1".into(),
            }],
            ..DeployConfig::default()
        }
    }

    fn root() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for path in [
            "backend/Cargo.toml",
            "deploy/Dockerfile.backend",
            "deploy/Dockerfile.frontend",
            "deploy/Dockerfile.judge",
        ] {
            let full = dir.path().join(path);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).expect("mkdir");
            }
            std::fs::write(full, "").expect("write");
        }
        dir
    }

    #[test]
    fn local_judge_uses_bootstrap_token_without_admin_login() {
        let dir = root();
        let cfg = config(dir.path());
        let secrets = Secrets {
            db_password: "db-secret".into(),
            admin_password: "admin-secret".into(),
            bootstrap_token: "bootstrap-secret".into(),
            local_tokens: [("judge-1".into(), "bootstrap-secret".into())]
                .into_iter()
                .collect(),
            ..Secrets::default()
        };
        let plan = server_plan(&cfg, &secrets).expect("plan");
        let parsed: Value = serde_yaml::from_str(&plan.yaml).expect("yaml");
        let services = parsed
            .get("services")
            .and_then(Value::as_mapping)
            .expect("services");
        let api_env = services
            .get(Value::String("api".into()))
            .and_then(|service| service.get("environment"))
            .and_then(Value::as_mapping)
            .expect("api env");
        assert_eq!(
            api_env
                .get(Value::String("JUDGE_BOOTSTRAP_TOKEN".into()))
                .and_then(Value::as_str),
            Some("bootstrap-secret")
        );
        let judge_env = services
            .get(Value::String("judge-1".into()))
            .and_then(|service| service.get("environment"))
            .and_then(Value::as_mapping)
            .expect("judge env");
        assert_eq!(
            judge_env
                .get(Value::String("JUDGE_TOKEN".into()))
                .and_then(Value::as_str),
            Some("bootstrap-secret")
        );
    }

    #[test]
    fn server_plan_has_judge_profile_and_port() {
        let dir = root();
        let cfg = config(dir.path());
        let secrets = Secrets {
            db_password: "db-secret".into(),
            admin_password: "admin-secret".into(),
            local_tokens: [("judge-1".into(), "judge-secret".into())]
                .into_iter()
                .collect(),
            ..Secrets::default()
        };
        let plan = server_plan(&cfg, &secrets).expect("plan");
        assert!(plan.yaml.contains("postgres:"));
        assert!(plan.yaml.contains("profiles:"));
        assert!(plan.yaml.contains("judge-secret"));
        assert!(plan.yaml.contains("8080:80"));
        let parsed: Value = serde_yaml::from_str(&plan.yaml).expect("yaml");
        let services = parsed
            .get("services")
            .and_then(Value::as_mapping)
            .expect("services");
        assert!(services.contains_key(Value::String("web".into())));
    }

    #[test]
    fn official_custom_images_use_amd64_on_arm() {
        if !cfg!(target_arch = "aarch64") {
            return;
        }
        let cfg = DeployConfig {
            image_mode: ImageMode::Release,
            custom_images: crate::models::CustomImages {
                api: Some("ghcr.hgoj.ac/joewt/hgoj-api:v3.16.3".into()),
                judge: Some("ghcr.hgoj.ac/joewt/hgoj-judge:v3.16.3".into()),
                web: None,
            },
            ..DeployConfig::default()
        };
        assert_eq!(platform_for(&cfg, "api").as_deref(), Some("linux/amd64"));
        assert_eq!(platform_for(&cfg, "judge").as_deref(), Some("linux/amd64"));
    }

    #[test]
    fn custom_images_override_build() {
        let mut cfg = config(Path::new("/nonexistent"));
        cfg.image_mode = ImageMode::Build;
        cfg.hgoj_dir = None;
        cfg.custom_images = crate::models::CustomImages {
            api: Some("ghcr.io/example/hgoj-api:v3.16.3".into()),
            judge: Some("ghcr.io/example/hgoj-judge:v3.16.3".into()),
            web: Some("ghcr.io/example/hgoj-web:v3.16.3".into()),
        };
        let secrets = Secrets {
            db_password: "db-secret".into(),
            admin_password: "admin-secret".into(),
            local_tokens: [("judge-1".into(), "judge-secret".into())]
                .into_iter()
                .collect(),
            ..Secrets::default()
        };
        let plan = server_plan(&cfg, &secrets).expect("plan");
        assert!(plan.yaml.contains("ghcr.io/example/hgoj-api:v3.16.3"));
        assert!(plan.yaml.contains("ghcr.io/example/hgoj-web:v3.16.3"));
        assert!(!plan.yaml.contains("context: /nonexistent"));
    }

    #[test]
    fn hub_url_derives_ws() {
        assert_eq!(
            hub_url("http://10.0.0.2:8080").unwrap(),
            "ws://10.0.0.2:8080/api/v1/internal/judge/ws"
        );
        assert_eq!(
            hub_url("https://hgoj.example.com").unwrap(),
            "wss://hgoj.example.com/api/v1/internal/judge/ws"
        );
    }
}
