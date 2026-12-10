use std::net::TcpListener;
use sysinfo::{Disks, System};

use crate::docker;
use crate::error::Result;
use crate::models::{CheckLevel, DeployConfig, EnvironmentCheck};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortCheck {
    pub port: u16,
    pub available: bool,
    pub current_stack: bool,
    pub reason: String,
}

pub fn check_port(port: u16) -> PortCheck {
    let mut last_error = None;
    for address in [
        std::net::SocketAddr::from(([0, 0, 0, 0], port)),
        std::net::SocketAddr::from(([127, 0, 0, 1], port)),
    ] {
        match TcpListener::bind(address) {
            Ok(listener) => drop(listener),
            Err(error) => {
                last_error = Some(error);
                break;
            }
        }
    }
    match last_error {
        None => PortCheck {
            port,
            available: true,
            current_stack: false,
            reason: "端口可用".into(),
        },
        Some(error) => PortCheck {
            port,
            available: false,
            current_stack: false,
            reason: match error.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    "没有权限绑定该端口（1024 以下端口通常需要特权）".into()
                }
                _ => format!("端口已被占用：{error}"),
            },
        },
    }
}

pub async fn run_checks(config: &DeployConfig) -> Result<Vec<EnvironmentCheck>> {
    let mut checks = Vec::new();
    let docker_status = docker::detect_docker().await;
    checks.push(EnvironmentCheck {
        id: "docker".into(),
        label: "Docker 引擎".into(),
        level: if docker_status.daemon_running {
            CheckLevel::Ok
        } else {
            CheckLevel::Error
        },
        detail: if docker_status.daemon_running {
            format!("{} · 已就绪", docker_status.version)
        } else {
            "未连接 Docker daemon，请启动 Docker Desktop/服务".into()
        },
    });
    checks.push(EnvironmentCheck {
        id: "compose".into(),
        label: "Docker Compose".into(),
        level: if docker_status.compose_version.is_empty() {
            CheckLevel::Error
        } else {
            CheckLevel::Ok
        },
        detail: if docker_status.compose_version.is_empty() {
            "未找到 docker compose".into()
        } else {
            docker_status.compose_version
        },
    });
    let port_check = check_port(config.port);
    checks.push(EnvironmentCheck {
        id: "port".into(),
        label: format!("端口 {}", config.port),
        level: if port_check.available {
            CheckLevel::Ok
        } else {
            CheckLevel::Warn
        },
        detail: if port_check.available {
            port_check.reason
        } else {
            format!("{}；启动前请确认不是 HGOJ Deploy 自己", port_check.reason)
        },
    });
    let mut system = System::new();
    system.refresh_memory();
    let total_gb = system.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
    checks.push(EnvironmentCheck {
        id: "memory".into(),
        label: "可用内存".into(),
        level: if total_gb < 6.0 {
            CheckLevel::Warn
        } else {
            CheckLevel::Ok
        },
        detail: format!("{:.1} GB（建议 ≥ 6 GB；每台本机判题约 2 GB）", total_gb),
    });
    let disks = Disks::new_with_refreshed_list();
    let data_dir = std::path::PathBuf::from(&config.data_dir);
    let available = disks
        .list()
        .iter()
        .find(|disk| data_dir.starts_with(disk.mount_point()))
        .or_else(|| disks.list().first())
        .map(|disk| disk.available_space() as f64 / 1024.0 / 1024.0 / 1024.0)
        .unwrap_or(0.0);
    checks.push(EnvironmentCheck {
        id: "disk".into(),
        label: "数据盘空间".into(),
        level: if available < 10.0 {
            CheckLevel::Warn
        } else {
            CheckLevel::Ok
        },
        detail: format!("{:.1} GB 可用", available),
    });
    checks.push(EnvironmentCheck {
        id: "source".into(),
        label: "HGOJ 源码/镜像".into(),
        level: if config.hgoj_dir.is_some()
            || config.image_mode == crate::models::ImageMode::Release
        {
            CheckLevel::Ok
        } else {
            CheckLevel::Warn
        },
        detail: if let Some(dir) = &config.hgoj_dir {
            dir.clone()
        } else {
            "未找到源码目录；发布镜像模式可忽略".into()
        },
    });
    Ok(checks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bound_port() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener");
        let port = listener.local_addr().expect("addr").port();
        let check = check_port(port);
        assert!(!check.available, "port {port} should be occupied");
    }
}
