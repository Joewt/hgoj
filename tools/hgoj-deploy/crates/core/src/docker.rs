use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::error::{command_failed, AppError, Result};
use crate::models::{DockerStatus, ServiceStatus, StackStatus, TaskLogEvent};

fn docker_hint(message: &str) -> Option<&'static str> {
    let lower = message.to_ascii_lowercase();
    if lower.contains("denied: denied")
        || lower.contains("unauthorized")
        || lower.contains("pull access denied")
    {
        return Some("Image registry denied the pull. If this is a public image and you have an expired ghcr.io token locally, run `docker logout ghcr.io`. For private packages run `docker login ghcr.io`. In mainland China you can also use ghcr.hgoj.ac/joewt/hgoj-* as custom images.");
    }
    if lower.contains("no matching manifest") || lower.contains("exec format error") {
        return Some("The image does not include the current CPU architecture. Official HGOJ images are linux/amd64 only: on Apple Silicon select linux/amd64 under Settings -> Versions -> Image platform (enable Rosetta in Docker Desktop/OrbStack), or deploy to an x86_64 server.");
    }
    if lower.contains("tls handshake timeout")
        || lower.contains("connection reset")
        || lower.contains("i/o timeout")
        || lower.contains("deadline exceeded")
        || lower.contains("failed to resolve")
    {
        return Some("Network error while accessing the image registry. Check your network/proxy or use custom images from mirrors such as ghcr.hgoj.ac or ghcr.nju.edu.cn.");
    }
    if lower.contains("docker-credential") && lower.contains("not found") {
        return Some("The Docker credential helper is not in PATH. HGOJ Deploy adds /usr/local/bin, ~/.docker/bin and OrbStack/Docker Desktop paths to PATH; quit and reopen the app if this persists.");
    }
    if lower.contains("failed to update builder last activity time")
        || lower.contains("operation not permitted")
    {
        return Some("Docker Buildx cannot write ~/.docker/buildx. Ensure Docker Desktop/OrbStack is healthy and the current user has permissions, and launch the app from the desktop rather than a restricted sandbox.");
    }
    None
}

fn docker_path() -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push = |path: PathBuf| {
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    };
    let resolved = resolve_docker();
    if let Some(parent) = Path::new(&resolved).parent() {
        push(parent.to_path_buf());
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        push(home.join(".docker/bin"));
        push(home.join(".orbstack/bin"));
    }
    for path in [
        "/usr/local/bin",
        "/opt/homebrew/bin",
        "/Applications/Docker.app/Contents/Resources/bin",
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
        "C:/Program Files/Docker/Docker/resources/bin",
        "C:/ProgramData/DockerDesktop/version-bin",
        "C:/Windows/System32",
    ] {
        push(PathBuf::from(path));
    }
    if let Some(value) = std::env::var_os("PATH") {
        for path in std::env::split_paths(&value) {
            push(path);
        }
    }
    std::env::join_paths(dirs).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default())
}

fn user_docker_dir() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("DOCKER_CONFIG") {
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".docker"))
}

fn is_auth_denied_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("denied: denied")
        || lower.contains("unauthorized")
        || lower.contains("authentication required")
}

fn fallback_docker_config(strip_auths: bool) -> Option<PathBuf> {
    let user = user_docker_dir()?;
    let mut config = if let Ok(raw) = fs::read_to_string(user.join("config.json")) {
        serde_json::from_str::<serde_json::Value>(&raw).ok()?
    } else {
        serde_json::Value::Object(serde_json::Map::new())
    };
    if let Some(object) = config.as_object_mut() {
        object.remove("credsStore");
        object.remove("credHelpers");
        if strip_auths {
            object.remove("auths");
        }
    }
    let dir_name = if strip_auths {
        "hgoj-deploy-docker-anon-config"
    } else {
        "hgoj-deploy-docker-config"
    };
    let dir = std::env::temp_dir().join(dir_name);
    fs::create_dir_all(&dir).ok()?;
    fs::write(
        dir.join("config.json"),
        serde_json::to_vec_pretty(&config).ok()?,
    )
    .ok()?;
    for name in ["contexts", "cli-plugins"] {
        let source = user.join(name);
        let target = dir.join(name);
        if source.exists() && !target.exists() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&source, &target).ok()?;
        }
    }
    Some(dir)
}

fn docker_command() -> Command {
    let mut command = Command::new(docker_bin());
    command.env("PATH", docker_path());
    command
}

pub fn ensure_docker_path() {
    let path = docker_path();
    std::env::set_var("PATH", path);
}

async fn run(program: &str, args: &[String], cwd: Option<&Path>) -> Result<String> {
    let mut command = Command::new(program);
    command.env("PATH", docker_path());
    command.args(args);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let output = command.output().await.map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            AppError::new(
                "docker.not_found",
                format!("{program} was not found; install Docker first"),
            )
            .with_param("program", program.to_string())
        } else {
            AppError::from(error)
        }
    })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let mut code = output.status.code().unwrap_or(-1);
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let mut message = if stderr.is_empty() { stdout } else { stderr };

    let retry_kind = if message.contains("docker-credential") {
        Some(false)
    } else if is_auth_denied_error(&message) {
        Some(true)
    } else {
        None
    };

    if let Some(strip_auths) = retry_kind {
        if let Some(config) = fallback_docker_config(strip_auths) {
            let mut retry = Command::new(program);
            retry.env("PATH", docker_path());
            retry.env("DOCKER_CONFIG", &config);
            retry.args(args);
            if let Some(dir) = cwd {
                retry.current_dir(dir);
            }
            if let Ok(retry_output) = retry.output().await {
                if retry_output.status.success() {
                    return Ok(String::from_utf8_lossy(&retry_output.stdout).into_owned());
                }
                code = retry_output.status.code().unwrap_or(-1);
                let retry_stderr = String::from_utf8_lossy(&retry_output.stderr)
                    .trim()
                    .to_string();
                let retry_stdout = String::from_utf8_lossy(&retry_output.stdout)
                    .trim()
                    .to_string();
                let retry_message = if retry_stderr.is_empty() {
                    retry_stdout
                } else {
                    retry_stderr
                };
                if strip_auths {
                    message.push_str("\n\nAnonymous pull retry also failed: ");
                } else {
                    message
                        .push_str("\n\nRetry without the keychain credential helper also failed: ");
                }
                message.push_str(&retry_message);
            }
        }
    }

    if let Some(hint) = docker_hint(&message) {
        message.push_str("\n\n");
        message.push_str(hint);
    }
    Err(command_failed(
        format!("{program} {}", args.join(" ")),
        code,
        message,
    ))
}

static DOCKER_BIN: OnceLock<String> = OnceLock::new();

pub fn docker_bin() -> &'static str {
    DOCKER_BIN.get_or_init(resolve_docker).as_str()
}

fn resolve_docker() -> String {
    if let Ok(value) = std::env::var("HGOJ_DOCKER_BIN") {
        if !value.trim().is_empty() {
            return value;
        }
    }
    let exe = if cfg!(windows) {
        "docker.exe"
    } else {
        "docker"
    };
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(&home).join(".orbstack/bin/docker"));
        candidates.push(PathBuf::from(&home).join(".docker/bin/docker"));
    }
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/docker"),
        PathBuf::from("/usr/local/bin/docker"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin/docker"),
        PathBuf::from("/usr/bin/docker"),
        PathBuf::from("C:/Program Files/Docker/Docker/resources/bin/docker.exe"),
        PathBuf::from("C:/ProgramData/DockerDesktop/version-bin/docker.exe"),
    ]);
    for candidate in candidates {
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }
    "docker".to_string()
}

pub async fn detect_docker() -> DockerStatus {
    let version = run(
        docker_bin(),
        &[
            "version".into(),
            "--format".into(),
            "{{.Server.Version}}".into(),
        ],
        None,
    )
    .await;
    let compose = run(
        docker_bin(),
        &["compose".into(), "version".into(), "--short".into()],
        None,
    )
    .await;
    DockerStatus {
        available: version.is_ok(),
        daemon_running: version.is_ok(),
        version: version.map(|v| v.trim().to_string()).unwrap_or_default(),
        compose_version: compose.map(|v| v.trim().to_string()).unwrap_or_default(),
    }
}

pub async fn compose(args: &[String], cwd: &Path) -> Result<String> {
    let mut full = vec!["compose".to_string()];
    full.extend(args.iter().cloned());
    run(docker_bin(), &full, Some(cwd)).await
}

async fn compose_stream_attempt(
    args: &[String],
    cwd: &Path,
    tx: mpsc::UnboundedSender<TaskLogEvent>,
    docker_config: Option<&Path>,
) -> Result<(std::process::ExitStatus, String)> {
    let mut full = vec!["compose".to_string()];
    full.extend(args.iter().cloned());
    let mut command = docker_command();
    command.args(&full).current_dir(cwd);
    if let Some(config) = docker_config {
        command.env("DOCKER_CONFIG", config);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to read Docker output")
            .with_param("stream", "stdout")
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to read Docker output")
            .with_param("stream", "stderr")
    })?;
    let tx_out = tx.clone();
    let out_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = tx_out.send(TaskLogEvent::raw(line));
        }
    });
    let stderr_buffer = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let buffer = stderr_buffer.clone();
    let err_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            {
                let mut buffer = buffer.lock().unwrap();
                if buffer.len() < 16_384 {
                    buffer.push_str(&line);
                    buffer.push('\n');
                }
            }
            let _ = tx.send(TaskLogEvent::raw(line));
        }
    });
    let status = child.wait().await?;
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        let _ = out_task.await;
        let _ = err_task.await;
    })
    .await;
    let message = stderr_buffer.lock().unwrap().clone();
    Ok((status, message))
}

pub async fn compose_stream(
    args: &[String],
    cwd: &Path,
    tx: mpsc::UnboundedSender<TaskLogEvent>,
) -> Result<()> {
    let (mut status, mut message) = compose_stream_attempt(args, cwd, tx.clone(), None).await?;
    if !status.success() && message.contains("docker-credential") {
        if let Some(config) = fallback_docker_config(false) {
            let _ = tx.send(TaskLogEvent::message("task.docker.keychain_retry"));
            let attempt = compose_stream_attempt(args, cwd, tx.clone(), Some(&config)).await?;
            status = attempt.0;
            message = attempt.1;
        }
    }
    if !status.success() && is_auth_denied_error(&message) {
        if let Some(config) = fallback_docker_config(true) {
            let _ = tx.send(TaskLogEvent::message("task.docker.anonymous_retry"));
            let attempt = compose_stream_attempt(args, cwd, tx, Some(&config)).await?;
            status = attempt.0;
            message = attempt.1;
        }
    }
    if !status.success() {
        let exit_code = status.code().unwrap_or(-1);
        let command = format!("docker compose {}", args.join(" "));
        let mut detail = if message.trim().is_empty() {
            "Docker Compose failed; see the live task log for details".to_string()
        } else {
            message
        };
        if let Some(hint) = docker_hint(&detail) {
            detail.push_str("\n\n");
            detail.push_str(hint);
        }
        return Err(AppError::new(
            "docker.compose_failed",
            format!("Command `{command}` failed with exit code {exit_code}"),
        )
        .with_param("command", command)
        .with_param("exitCode", exit_code)
        .with_detail(detail));
    }
    Ok(())
}

pub async fn start_stack(
    dir: &Path,
    project: &str,
    services: &[String],
    profile: Option<&str>,
) -> Result<()> {
    let mut args = vec![
        "-p".into(),
        project.into(),
        "up".into(),
        "-d".into(),
        "--remove-orphans".into(),
    ];
    if let Some(profile) = profile {
        args.insert(0, "--profile".into());
        args.insert(1, profile.into());
    }
    args.extend(services.iter().cloned());
    compose(&args, dir).await?;
    Ok(())
}

pub async fn start_stack_streamed(
    dir: &Path,
    project: &str,
    services: &[String],
    profile: Option<&str>,
    tx: mpsc::UnboundedSender<TaskLogEvent>,
) -> Result<()> {
    let mut args = vec![
        "-p".into(),
        project.into(),
        "up".into(),
        "-d".into(),
        "--remove-orphans".into(),
    ];
    if let Some(profile) = profile {
        args.insert(0, "--profile".into());
        args.insert(1, profile.into());
    }
    args.extend(services.iter().cloned());
    compose_stream(&args, dir, tx).await
}

pub async fn stop_stack_streamed(
    dir: &Path,
    project: &str,
    tx: mpsc::UnboundedSender<TaskLogEvent>,
) -> Result<()> {
    compose_stream(
        &[
            "-p".into(),
            project.into(),
            "down".into(),
            "--remove-orphans".into(),
        ],
        dir,
        tx,
    )
    .await
}

pub async fn stop_stack(dir: &Path, project: &str) -> Result<()> {
    compose(
        &[
            "-p".into(),
            project.into(),
            "down".into(),
            "--remove-orphans".into(),
        ],
        dir,
    )
    .await?;
    Ok(())
}

pub async fn stack_status(dir: &Path, project: &str) -> Result<StackStatus> {
    stack_status_file(dir, project, None).await
}

pub async fn stack_status_file(
    dir: &Path,
    project: &str,
    file: Option<&str>,
) -> Result<StackStatus> {
    let mut args = Vec::new();
    if let Some(file) = file {
        args.push("-f".to_string());
        args.push(file.to_string());
    }
    args.extend([
        "-p".to_string(),
        project.to_string(),
        "ps".to_string(),
        "--format".to_string(),
        "json".to_string(),
    ]);
    let raw = compose(&args, dir).await?;
    let mut services = Vec::new();
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&raw) {
        for item in items {
            services.push(parse_service(&item));
        }
    } else {
        for line in raw.lines().filter(|line| !line.trim().is_empty()) {
            if let Ok(item) = serde_json::from_str::<Value>(line) {
                services.push(parse_service(&item));
            }
        }
    }
    let running = services.iter().any(|service| service.state == "running");
    Ok(StackStatus {
        running,
        services,
        uptime_secs: 0,
    })
}

fn parse_service(item: &Value) -> ServiceStatus {
    let ports = item
        .get("Publishers")
        .and_then(Value::as_array)
        .map(|publishers| {
            publishers
                .iter()
                .filter_map(|publisher| {
                    let published = publisher.get("PublishedPort").and_then(Value::as_u64)?;
                    let target = publisher.get("TargetPort").and_then(Value::as_u64)?;
                    Some(format!("{published}->{target}"))
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    ServiceStatus {
        service: item
            .get("Service")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        state: item
            .get("State")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        health: item
            .get("Health")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        image: item
            .get("Image")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        ports,
    }
}

pub async fn wait_health(server_url: &str, expected_secs: u64) -> Result<()> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let url = format!("{}/api/v1/health", server_url.trim_end_matches('/'));
    let deadline = std::time::Instant::now() + Duration::from_secs(expected_secs);
    while std::time::Instant::now() < deadline {
        if let Ok(response) = client.get(&url).send().await {
            if response.status().is_success() {
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(AppError::new(
        "docker.health_timeout",
        format!("Timed out waiting for HGOJ API after {expected_secs}s"),
    )
    .with_param("seconds", expected_secs))
}

pub async fn ensure_image(image: &str) -> Result<()> {
    if run(
        docker_bin(),
        &["image".into(), "inspect".into(), image.into()],
        None,
    )
    .await
    .is_ok()
    {
        return Ok(());
    }
    run(docker_bin(), &["pull".into(), image.into()], None).await?;
    Ok(())
}

pub async fn start_judge_container(
    name: &str,
    image: &str,
    hub_url: &str,
    token: &str,
    worker_id: &str,
    concurrency: u8,
) -> Result<()> {
    ensure_image(image).await?;
    let _ = run(docker_bin(), &["rm".into(), "-f".into(), name.into()], None).await;
    let args = vec![
        "run".into(),
        "-d".into(),
        "--name".into(),
        name.into(),
        "--init".into(),
        "--restart".into(),
        "unless-stopped".into(),
        "--cap-add".into(),
        "SYS_PTRACE".into(),
        "--security-opt".into(),
        "seccomp=unconfined".into(),
        "--pids-limit".into(),
        "512".into(),
        "--memory".into(),
        "2g".into(),
        "-e".into(),
        format!("JUDGE_HUB_URL={hub_url}"),
        "-e".into(),
        format!("JUDGE_TOKEN={token}"),
        "-e".into(),
        format!("JUDGE_WORKER_ID={worker_id}"),
        "-e".into(),
        format!("JUDGE_CONCURRENCY={concurrency}"),
        "-e".into(),
        "JUDGE_WORK_DIR=/data/judge".into(),
        "-e".into(),
        "JUDGE_CACHE_DIR=/data/judge-cache".into(),
        "-e".into(),
        "JUDGE_USE_CHROOT=false".into(),
        "-e".into(),
        "JUDGE_USE_PTRACE=true".into(),
        "-e".into(),
        "JUDGE_USE_SECCOMP=true".into(),
        "-e".into(),
        "JUDGE_USE_LANDLOCK=true".into(),
        "-e".into(),
        "RUST_LOG=info,hgoj_judge=info,hgoj_sandbox=info".into(),
        image.into(),
    ];
    run(docker_bin(), &args, None).await?;
    Ok(())
}

pub async fn judge_status(name: &str) -> Result<String> {
    let status = run(
        docker_bin(),
        &[
            "inspect".into(),
            "-f".into(),
            "{{.State.Status}}".into(),
            name.into(),
        ],
        None,
    )
    .await?;
    Ok(status.trim().to_string())
}

pub async fn stop_judge_container(name: &str) -> Result<()> {
    let _ = run(docker_bin(), &["stop".into(), name.into()], None).await;
    let _ = run(docker_bin(), &["rm".into(), "-f".into(), name.into()], None).await;
    Ok(())
}

pub async fn logs_follow(
    dir: PathBuf,
    project: String,
    file: Option<String>,
    tx: mpsc::Sender<String>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let mut args = vec!["compose".to_string()];
    if let Some(file) = file {
        args.push("-f".to_string());
        args.push(file);
    }
    args.extend([
        "-p".to_string(),
        project,
        "logs".to_string(),
        "-f".to_string(),
        "--no-color".to_string(),
        "--tail".to_string(),
        "200".to_string(),
    ]);
    let mut child = docker_command()
        .args(args)
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to read Docker log output")
            .with_param("stream", "logs-stdout")
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to read Docker log output")
            .with_param("stream", "logs-stderr")
    })?;
    let mut out_lines = BufReader::new(stdout).lines();
    let mut err_lines = BufReader::new(stderr).lines();
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() { let _ = child.kill().await; break; }
            }
            line = out_lines.next_line() => {
                match line { Ok(Some(line)) => { if tx.send(line).await.is_err() { break; } }, _ => break }
            }
            line = err_lines.next_line() => {
                match line { Ok(Some(line)) => { if tx.send(line).await.is_err() { break; } }, _ => break }
            }
        }
    }
    let _ = child.kill().await;
    Ok(())
}

pub async fn backup_database(dir: &Path, project: &str, output: &Path) -> Result<u64> {
    let mut child = docker_command()
        .args([
            "compose", "-p", project, "exec", "-T", "postgres", "pg_dump", "-U", "hgoj", "-d",
            "hgoj",
        ])
        .current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdout = child.stdout.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to read pg_dump output")
            .with_param("stream", "backup-stdout")
    })?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = tokio::fs::File::create(output).await?;
    let bytes = tokio::io::copy(&mut stdout, &mut file).await?;
    let status = child.wait().await?;
    if !status.success() {
        return Err(AppError::new(
            "docker.backup_failed",
            "pg_dump failed while creating the database backup",
        ));
    }
    Ok(bytes)
}

pub async fn restore_database(dir: &Path, project: &str, input: &Path) -> Result<()> {
    let mut child = docker_command()
        .args([
            "compose", "-p", project, "exec", "-T", "postgres", "psql", "-U", "hgoj", "-d", "hgoj",
        ])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or_else(|| {
        AppError::new("docker.io_unavailable", "Unable to write restore input")
            .with_param("stream", "restore-stdin")
    })?;
    let bytes = tokio::fs::read(input).await?;
    tokio::io::AsyncWriteExt::write_all(&mut stdin, &bytes).await?;
    drop(stdin);
    let output = child.wait_with_output().await?;
    if !output.status.success() {
        let exit_code = output.status.code().unwrap_or(-1);
        return Err(AppError::new(
            "docker.restore_failed",
            format!("Restoring the database with psql failed with exit code {exit_code}"),
        )
        .with_param("exitCode", exit_code)
        .with_detail(String::from_utf8_lossy(&output.stderr).into_owned()));
    }
    Ok(())
}

pub async fn psql_query(dir: &Path, project: &str, sql: &str) -> Result<String> {
    let output = docker_command()
        .args([
            "compose", "-p", project, "exec", "-T", "postgres", "psql", "-U", "hgoj", "-d", "hgoj",
            "-Atc", sql,
        ])
        .current_dir(dir)
        .output()
        .await?;
    if !output.status.success() {
        let exit_code = output.status.code().unwrap_or(-1);
        return Err(AppError::new(
            "docker.psql_failed",
            format!("psql query failed with exit code {exit_code}"),
        )
        .with_param("exitCode", exit_code)
        .with_detail(String::from_utf8_lossy(&output.stderr).into_owned()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub async fn captcha_enabled(dir: &Path, project: &str) -> Result<bool> {
    let value = psql_query(
        dir,
        project,
        "SELECT value FROM settings WHERE key = 'site.captcha_enabled'",
    )
    .await?;
    Ok(value == "true")
}

pub async fn set_captcha_enabled(dir: &Path, project: &str, enabled: bool) -> Result<()> {
    let value = if enabled { "true" } else { "false" };
    psql_query(
        dir,
        project,
        &format!("UPDATE settings SET value = '{value}'::jsonb WHERE key = 'site.captcha_enabled'"),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn retries_without_keychain_helper() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("fake-docker");
        std::fs::write(
            &script,
            "#!/bin/sh\nif [ -n \"$DOCKER_CONFIG\" ]; then echo ok; exit 0; fi\necho 'error getting credentials - err: exec: \"docker-credential-osxkeychain\": executable file not found in $PATH' >&2\nexit 1\n",
        )
        .expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("chmod");
        }
        let result = run(&script.to_string_lossy(), &[], Some(dir.path())).await;
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(result.unwrap().trim(), "ok");
    }

    #[tokio::test]
    async fn retries_anonymously_on_denied_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("fake-docker-denied");
        std::fs::write(
            &script,
            "#!/bin/sh\nif [ -n \"$DOCKER_CONFIG\" ]; then\n  if grep -q '\"auths\"' \"$DOCKER_CONFIG/config.json\"; then exit 2; fi\n  echo anon-ok; exit 0\nfi\necho 'Error response from daemon: Head \"https://ghcr.io/v2/joewt/hgoj-api/manifests/v3.23.0\": denied: denied' >&2\nexit 1\n",
        )
        .expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("chmod");
        }
        let result = run(&script.to_string_lossy(), &[], Some(dir.path())).await;
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(result.unwrap().trim(), "anon-ok");
    }
}

#[tokio::test]
async fn compose_stream_retries_without_keychain_helper() {
    let dir = tempfile::tempdir().expect("tempdir");
    let script = dir.path().join("fake-docker");
    std::fs::write(
            &script,
            "#!/bin/sh\nif [ -n \"$DOCKER_CONFIG\" ]; then echo retried; exit 0; fi\necho 'error getting credentials - err: exec: \"docker-credential-osxkeychain\": executable file not found in $PATH' >&2\nexit 1\n",
        )
        .expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    std::env::set_var("HGOJ_DOCKER_BIN", &script);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = compose_stream(&["version".into()], dir.path(), tx).await;
    assert!(result.is_ok(), "{result:?}");
    let mut events = Vec::new();
    while let Ok(event) = rx.try_recv() {
        events.push(event);
    }
    assert!(events.iter().any(|event| {
        matches!(event, TaskLogEvent::Message { code, .. } if code == "task.docker.keychain_retry")
    }));
}
