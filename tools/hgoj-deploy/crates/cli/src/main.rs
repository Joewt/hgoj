use clap::{Parser, Subcommand};
use hgoj_deploy_core::compose::{self, PROJECT_NAME};
use hgoj_deploy_core::config::{
    detect_hgoj_dir, load_config, load_secrets, normalize_config, save_config, save_secrets,
};
use hgoj_deploy_core::docker;
use hgoj_deploy_core::models::{DeployConfig, ImageMode, LocalJudge, Role};
use hgoj_deploy_core::paths::AppPaths;

#[derive(Parser)]
#[command(name = "hgoj-deploy-cli", about = "HGOJ Deploy headless helper")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Status,
    Stop,
    Versions,
    Source {
        tag: String,
        #[arg(long, default_value = "/tmp/hgoj-deploy-source")]
        data_dir: String,
    },
    FirstRun(FirstRunArgs),
}

#[derive(clap::Args)]
struct FirstRunArgs {
    #[arg(long, default_value_t = 18080)]
    port: u16,
    #[arg(long, default_value = "/tmp/hgoj-deploy-smoke")]
    data_dir: String,
    #[arg(long, default_value = "admin")]
    admin_user: String,
    #[arg(long, default_value = "admin@example.com")]
    admin_email: String,
    #[arg(long, env = "HGOJ_ADMIN_PASSWORD")]
    admin_password: String,
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    auto_local_judge: bool,
    #[arg(long, default_value_t = 4)]
    local_concurrency: u8,
    #[arg(long, default_value = "v3.16.3")]
    version: String,
}

#[tokio::main]
async fn main() {
    hgoj_deploy_core::docker::ensure_docker_path();
    let cli = Cli::parse();
    match cli.command {
        Command::Status => status().await,
        Command::Stop => stop().await,
        Command::Versions => versions().await,
        Command::Source { tag, data_dir } => source(&tag, &data_dir).await,
        Command::FirstRun(args) => first_run(args).await,
    }
}

fn config_paths(data_dir: &str) -> AppPaths {
    AppPaths::resolve(data_dir)
}

async fn status() {
    let default = AppPaths::resolve("");
    let config = load_config(&default.config_file).unwrap_or_default();
    let paths = AppPaths::resolve(&config.data_dir);
    let docker = docker::detect_docker().await;
    let stack = docker::stack_status(&paths.compose_dir, PROJECT_NAME)
        .await
        .ok();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "config": config,
            "docker": docker,
            "stack": stack,
            "compose_dir": paths.compose_dir,
        }))
        .unwrap()
    );
}

async fn source(tag: &str, data_dir: &str) {
    match hgoj_deploy_core::versions::ensure_source(tag, std::path::Path::new(data_dir), None).await
    {
        Ok(source) => println!("{}", serde_json::to_string_pretty(&source).unwrap()),
        Err(error) => {
            eprintln!("source failed: {error}");
            std::process::exit(1);
        }
    }
}

async fn versions() {
    match hgoj_deploy_core::versions::list_versions(detect_hgoj_dir().as_deref()).await {
        Ok(catalog) => println!("{}", serde_json::to_string_pretty(&catalog).unwrap()),
        Err(error) => {
            eprintln!("versions failed: {error}");
            std::process::exit(1);
        }
    }
}

async fn stop() {
    let default = AppPaths::resolve("");
    let config = load_config(&default.config_file).unwrap_or_default();
    let paths = AppPaths::resolve(&config.data_dir);
    match docker::stop_stack(&paths.compose_dir, PROJECT_NAME).await {
        Ok(()) => println!("stopped"),
        Err(error) => {
            eprintln!("stop failed: {error}");
            std::process::exit(1);
        }
    }
}

async fn first_run(args: FirstRunArgs) {
    let current_source = detect_hgoj_dir();
    let source = hgoj_deploy_core::versions::ensure_source(
        &args.version,
        std::path::Path::new(&args.data_dir),
        current_source.as_deref(),
    )
    .await
    .expect("prepare version source");
    let mut config = DeployConfig {
        role: Role::Server,
        port: args.port,
        data_dir: args.data_dir.clone(),
        hgoj_dir: Some(source.path.clone()),
        image_mode: if std::env::var("HGOJ_IMAGE_MODE").ok().as_deref() == Some("release") {
            ImageMode::Release
        } else {
            ImageMode::Build
        },
        wizard_completed: true,
        ..DeployConfig::default()
    };
    config.image_tag = args.version.clone();
    config.admin.username = args.admin_user.clone();
    config.admin.email = args.admin_email.clone();
    config.server_url = format!("http://127.0.0.1:{}", args.port);
    config.server.auto_local_judge = args.auto_local_judge;
    normalize_config(&mut config);
    let paths = config_paths(&config.data_dir);
    paths.ensure().expect("data dir");
    let mut secrets = load_secrets(&paths.secrets_file).unwrap_or_default();
    secrets.admin_password = args.admin_password.clone();
    if secrets.db_password.is_empty() {
        secrets.db_password = format!("hgoj_db_{}", uuid::Uuid::new_v4().simple());
    }
    if secrets.bootstrap_token.is_empty() {
        secrets.bootstrap_token = format!("hgoj_boot_{}", uuid::Uuid::new_v4().simple());
    }
    save_config(&paths.config_file, &config).expect("save config");
    save_secrets(&paths.secrets_file, &secrets).expect("save secrets");
    let plan = compose::server_plan(&config, &secrets).expect("server plan");
    compose::write_plan(&paths.compose_dir, &plan, "docker-compose.yml").expect("write compose");
    println!("starting stack on port {} ...", config.port);
    docker::start_stack(&paths.compose_dir, PROJECT_NAME, &[], None)
        .await
        .expect("stack up");
    docker::wait_health(&config.server_url, 180)
        .await
        .expect("api health");
    println!("api ready; starting local judge with bootstrap token ...");
    let judge = LocalJudge {
        id: "judge-1".into(),
        name: "本机判题 1".into(),
        concurrency: args.local_concurrency.max(1),
        instances: 1,
        token_ref: "judge-1".into(),
        token_id: None,
        container_name: "hgoj-deploy-judge-1".into(),
    };
    config.local_judges.push(judge);
    secrets
        .local_tokens
        .insert("judge-1".into(), secrets.bootstrap_token.clone());
    save_config(&paths.config_file, &config).expect("save config");
    save_secrets(&paths.secrets_file, &secrets).expect("save secrets");
    let plan = compose::server_plan(&config, &secrets).expect("server plan");
    compose::write_plan(&paths.compose_dir, &plan, "docker-compose.yml").expect("write compose");
    docker::start_stack(
        &paths.compose_dir,
        PROJECT_NAME,
        &["judge-1".into()],
        Some("judge"),
    )
    .await
    .expect("judge up");
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "config": config,
        }))
        .unwrap()
    );
}
