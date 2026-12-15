use std::collections::BTreeMap;
use std::net::TcpListener;
use sysinfo::{Disks, System};

use crate::docker;
use crate::error::Result;
use crate::models::{CheckLevel, DeployConfig, EnvironmentCheck};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortCheck {
    pub port: u16,
    pub available: bool,
    pub current_stack: bool,
    pub reason_code: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reason_params: BTreeMap<String, String>,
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
            reason_code: "port.available".into(),
            reason: "Port is available".into(),
            reason_params: BTreeMap::new(),
        },
        Some(error) => {
            let mut params = BTreeMap::new();
            params.insert("error".into(), error.to_string());
            match error.kind() {
                std::io::ErrorKind::PermissionDenied => PortCheck {
                    port,
                    available: false,
                    current_stack: false,
                    reason_code: "port.permission_denied".into(),
                    reason: "No permission to bind this port (ports below 1024 usually require privileges)"
                        .into(),
                    reason_params: params,
                },
                _ => PortCheck {
                    port,
                    available: false,
                    current_stack: false,
                    reason_code: "port.in_use".into(),
                    reason: format!("Port is already in use: {error}"),
                    reason_params: params,
                },
            }
        }
    }
}

pub async fn run_checks(config: &DeployConfig) -> Result<Vec<EnvironmentCheck>> {
    let mut checks = Vec::new();
    let docker_status = docker::detect_docker().await;
    let docker_ok = docker_status.daemon_running;
    let mut docker_check = EnvironmentCheck::new(
        "docker",
        "Docker Engine",
        if docker_ok {
            CheckLevel::Ok
        } else {
            CheckLevel::Error
        },
        if docker_ok {
            format!("{} · Ready", docker_status.version)
        } else {
            "Docker daemon is not connected. Start Docker Desktop or the Docker service".into()
        },
    );
    if docker_ok {
        docker_check = docker_check
            .with_detail_code("doctor.docker.ready")
            .with_detail_param("version", docker_status.version.clone());
    } else {
        docker_check = docker_check.with_detail_code("doctor.docker.notRunning");
    }
    checks.push(docker_check);

    let compose_missing = docker_status.compose_version.is_empty();
    let mut compose_check = EnvironmentCheck::new(
        "compose",
        "Docker Compose",
        if compose_missing {
            CheckLevel::Error
        } else {
            CheckLevel::Ok
        },
        if compose_missing {
            "docker compose was not found".into()
        } else {
            docker_status.compose_version.clone()
        },
    );
    if compose_missing {
        compose_check = compose_check.with_detail_code("doctor.compose.missing");
    }
    checks.push(compose_check);

    let port_check = check_port(config.port);
    let port_ok = port_check.available;
    let mut port_check_item = EnvironmentCheck::new(
        "port",
        format!("Port {}", config.port),
        if port_ok {
            CheckLevel::Ok
        } else {
            CheckLevel::Warn
        },
        if port_ok {
            port_check.reason.clone()
        } else {
            format!(
                "{}; before starting, make sure this is not the HGOJ Deploy stack itself",
                port_check.reason
            )
        },
    )
    .with_detail_param("port", config.port.to_string());
    port_check_item = if port_ok {
        port_check_item.with_detail_code("doctor.port.available")
    } else {
        let mut item = port_check_item
            .with_detail_code("doctor.port.unavailable")
            .with_detail_param("reason", port_check.reason.clone())
            .with_detail_param("reasonCode", port_check.reason_code.clone());
        for (key, value) in &port_check.reason_params {
            item = item.with_detail_param(key.clone(), value.clone());
        }
        item
    };
    checks.push(port_check_item);

    let mut system = System::new();
    system.refresh_memory();
    let total_gb = system.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
    let memory_low = total_gb < 6.0;
    let gb_text = format!("{total_gb:.1}");
    checks.push(
        EnvironmentCheck::new(
            "memory",
            "Available memory",
            if memory_low {
                CheckLevel::Warn
            } else {
                CheckLevel::Ok
            },
            format!("{total_gb:.1} GB (recommended >= 6 GB; each local judge uses about 2 GB)"),
        )
        .with_detail_code(if memory_low {
            "doctor.memory.low"
        } else {
            "doctor.memory.ok"
        })
        .with_detail_param("gb", gb_text),
    );

    let disks = Disks::new_with_refreshed_list();
    let data_dir = std::path::PathBuf::from(&config.data_dir);
    let available = disks
        .list()
        .iter()
        .find(|disk| data_dir.starts_with(disk.mount_point()))
        .or_else(|| disks.list().first())
        .map(|disk| disk.available_space() as f64 / 1024.0 / 1024.0 / 1024.0)
        .unwrap_or(0.0);
    let disk_low = available < 10.0;
    let disk_text = format!("{available:.1}");
    checks.push(
        EnvironmentCheck::new(
            "disk",
            "Data disk space",
            if disk_low {
                CheckLevel::Warn
            } else {
                CheckLevel::Ok
            },
            format!("{available:.1} GB available"),
        )
        .with_detail_code(if disk_low {
            "doctor.disk.low"
        } else {
            "doctor.disk.ok"
        })
        .with_detail_param("gb", disk_text),
    );

    let release_mode = config.image_mode == crate::models::ImageMode::Release;
    let has_source = config.hgoj_dir.is_some();
    let mut source_check = EnvironmentCheck::new(
        "source",
        "HGOJ source / images",
        if has_source || release_mode {
            CheckLevel::Ok
        } else {
            CheckLevel::Warn
        },
        if let Some(dir) = &config.hgoj_dir {
            dir.clone()
        } else {
            "Pulling remote images; local source directory is not required".into()
        },
    );
    source_check = if let Some(dir) = &config.hgoj_dir {
        source_check
            .with_detail_code("doctor.source.present")
            .with_detail_param("path", dir.clone())
    } else {
        source_check.with_detail_code("doctor.source.missing")
    };
    checks.push(source_check);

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
        assert_eq!(check.reason_code, "port.in_use");
        assert!(check.reason.contains("in use"));
    }

    #[test]
    fn available_port_has_stable_reason_code() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener");
        let port = listener.local_addr().expect("addr").port();
        drop(listener);
        let check = check_port(port);
        assert!(check.available, "port {port} should be available");
        assert_eq!(check.reason_code, "port.available");
    }
}
