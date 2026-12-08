//! HGOJ Desktop（Tauri 2 正式桌面外壳）
//!
//! 架构：
//! - 进程内绑定 `127.0.0.1:0` 起 axum 回环服务器，托管前端静态产物并反代 `/api/*`；
//! - 上游会话 Cookie（`hgoj_sid`）由 Rust 持有，不回流 WebView；
//! - 本地回环鉴权使用「一次性引导 URL + `HttpOnly; SameSite=Strict` 本地代理 Cookie + Origin 校验」，
//!   `fetch` / 3 条 SSE（`EventSource`）/ 3 处 `window.open` 下载天然通过；
//! - 完整支持系统浏览器设备授权（Turnstile + Passkey）、托盘、判题/比赛通知、深链、单实例与设置页。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
    menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::sync::mpsc;

use hgoj_tauri::auth::{LocalAuthState, generate_secret_32};
use hgoj_tauri::commands::{self, DesktopAppState};
use hgoj_tauri::deep_link::extract_deep_link_from_args;
use hgoj_tauri::desktop::{
    open_external_url_checked, remove_instance_lock, send_system_notification,
    spawn_contest_reminder, spawn_judge_notifier, try_forward_to_existing_instance,
    write_instance_lock,
};
use hgoj_tauri::logging::DesktopLogger;
use hgoj_tauri::process::cleanup_orphan_sessions;
use hgoj_tauri::proxy::Proxy;
use hgoj_tauri::server::{ServerState, build_router};
use hgoj_tauri::settings::{
    CloseAction, DesktopSettingsPatch, SettingsStore, WindowStateSettings, app_config_dir,
};
use hgoj_tauri::toolchains::ToolchainManager;
use hgoj_tauri::workspace::WorkspaceManager;

fn resolve_dist_dir(app: &AppHandle) -> PathBuf {
    if let Ok(env_dir) = std::env::var("HGOJ_DIST") {
        let p = PathBuf::from(env_dir);
        if p.join("index.html").exists() {
            return p;
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        let bundled = res_dir.join("dist");
        if bundled.join("index.html").exists() {
            return bundled;
        }
    }
    let crate_dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist");
    if crate_dist.join("index.html").exists() {
        return crate_dist;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../frontend/dist")
}

fn bind_loopback_with_retry() -> std::io::Result<(std::net::TcpListener, u16)> {
    let mut last_err = None;
    for _ in 0..3 {
        match std::net::TcpListener::bind(("127.0.0.1", 0)) {
            Ok(listener) => {
                listener.set_nonblocking(true)?;
                let port = listener.local_addr()?.port();
                return Ok((listener, port));
            }
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("failed to bind loopback")))
}

fn open_settings_window(app: &AppHandle, port: u16) {
    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.show();
        let _ = existing.set_focus();
        return;
    }
    let Ok(url) = format!("http://127.0.0.1:{port}/__desktop/settings").parse::<tauri::Url>()
    else {
        return;
    };
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::External(url))
        .title("HGOJ Desktop 设置")
        .inner_size(740.0, 680.0)
        .min_inner_size(600.0, 520.0)
        .build();
}

fn navigate_main_window(app: &AppHandle, path: &str) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        if let Ok(js_path) = serde_json::to_string(path) {
            let _ = win.eval(format!("window.location.assign({js_path});"));
        }
    }
}

fn main() {
    let startup_t0 = Instant::now();
    let trace_startup = std::env::var("HGOJ_STARTUP_TRACE").ok().as_deref() == Some("1");

    let launch_args: Vec<String> = std::env::args().collect();
    let start_minimized = launch_args.iter().any(|a| a == "--minimized");

    // 单实例检查：已有实例运行时转交参数并立刻退出
    if try_forward_to_existing_instance(&launch_args) {
        return;
    }

    let settings = Arc::new(SettingsStore::load_default());
    let logger = Arc::new(DesktopLogger::new(app_config_dir().join("logs")));
    let cleaned_orphans = cleanup_orphan_sessions();
    if cleaned_orphans > 0 {
        logger.info(
            "process",
            &format!("cleaned up {cleaned_orphans} orphan child process(es) from prior crash"),
        );
    }
    let bundled_toolchains = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/toolchains");
    let toolchains = Arc::new(ToolchainManager::new(bundled_toolchains));
    let workspaces = Arc::new(WorkspaceManager::new_default());
    logger.info(
        "main",
        &format!(
            "starting HGOJ Desktop v{} upstream={}",
            env!("CARGO_PKG_VERSION"),
            settings.get().upstream
        ),
    );

    let (listener, port) = bind_loopback_with_retry().expect("bind 127.0.0.1:0");
    let local_auth = Arc::new(LocalAuthState::new(port));
    let proxy = Proxy::new(settings.get().upstream, Arc::clone(&logger));
    let ipc_secret = generate_secret_32();
    write_instance_lock(port, &ipc_secret);

    let (sub_tx, sub_rx) = mpsc::unbounded_channel::<i64>();
    proxy.set_submission_notifier(sub_tx);
    let (activate_tx, mut activate_rx) = mpsc::unbounded_channel::<Vec<String>>();

    let initial_deep_link = extract_deep_link_from_args(&launch_args);
    let initial_path = std::env::var("HGOJ_START_PATH")
        .ok()
        .or(initial_deep_link)
        .unwrap_or_else(|| "/".to_string());

    let app_state = DesktopAppState {
        port,
        auth: Arc::clone(&local_auth),
        proxy: Arc::clone(&proxy),
        settings: Arc::clone(&settings),
        logger: Arc::clone(&logger),
        toolchains: Arc::clone(&toolchains),
        workspaces: Arc::clone(&workspaces),
    };

    let builder = tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::reset_settings,
            commands::complete_onboarding,
            commands::check_health,
            commands::check_update,
            commands::copy_diagnostics,
            commands::open_logs_dir,
            commands::open_download_item,
            commands::open_external_url,
            commands::open_workbench,
            commands::close_all_workbenches,
            commands::wb_init_workspace,
            commands::wb_list_files,
            commands::wb_read_file,
            commands::wb_write_file,
            commands::wb_rename_file,
            commands::wb_delete_file,
            commands::wb_open_in_external_editor,
            commands::wb_compile,
            commands::wb_run_local,
            commands::wb_format_code,
            commands::wb_detect_local_includes,
            commands::wb_get_toolchains,
            commands::wb_repair_toolchain,
            commands::wb_install_macos_clt,
            commands::wb_check_toolchain_updates,
            commands::wb_update_toolchain_pack,
            commands::wb_install_toolchain_pack,
            commands::wb_uninstall_toolchain_pack,
            commands::wb_issue_ws_ticket,
        ])
        .setup(move |app| {
            let dist_dir = resolve_dist_dir(app.handle());
            let server_state = ServerState {
                auth: Arc::clone(&local_auth),
                proxy: Arc::clone(&proxy),
                logger: Arc::clone(&logger),
                toolchains: Arc::clone(&toolchains),
                workspaces: Arc::clone(&workspaces),
                settings: Some(Arc::clone(&settings)),
                dist_dir,
                ipc_secret: ipc_secret.clone(),
                activate_tx: Some(activate_tx),
            };
            let router = build_router(server_state);

            tauri::async_runtime::spawn(async move {
                let tokio_listener =
                    tokio::net::TcpListener::from_std(listener).expect("tokio listener");
                if let Err(err) = axum::serve(tokio_listener, router).await {
                    eprintln!("HGOJ Desktop loopback server exited: {err}");
                }
            });

            // 后台判题通知 & 比赛提醒
            spawn_judge_notifier(
                sub_rx,
                Arc::clone(&proxy),
                Arc::clone(&settings),
                Arc::clone(&logger),
            );
            spawn_contest_reminder(
                Arc::clone(&proxy),
                Arc::clone(&settings),
                Arc::clone(&logger),
            );

            // 单实例二次拉起监听
            let app_handle_ipc = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Some(args) = activate_rx.recv().await {
                    if let Some(path) = extract_deep_link_from_args(&args) {
                        navigate_main_window(&app_handle_ipc, &path);
                    } else if let Some(win) = app_handle_ipc.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
            });

            // 主窗口入口：首次未配置进引导页，否则经 /__desktop_auth 建本地 Cookie 后直达目标页
            let state_ref = app.state::<DesktopAppState>();
            let start_url_str = if settings.needs_onboarding() {
                format!("http://127.0.0.1:{port}/__desktop/onboarding")
            } else {
                state_ref.bootstrap_url(&initial_path)
            };
            let start_url: tauri::Url = start_url_str.parse()?;

            let cfg = settings.get();
            let local_origin = format!("http://127.0.0.1:{port}");
            let init_script = format!(
                "window.__HGOJ_DESKTOP__ = Object.freeze({{ version: {:?} }});",
                env!("CARGO_PKG_VERSION")
            );

            let nav_origin = local_origin.clone();
            let new_win_origin = local_origin.clone();
            let dl_proxy = Arc::clone(&proxy);
            let dl_settings = Arc::clone(&settings);
            let dl_logger = Arc::clone(&logger);
            let new_win_app = app.handle().clone();

            let mut win_builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::External(start_url))
                    .title("HGOJ Desktop")
                    .inner_size(cfg.window.width.max(960.0), cfg.window.height.max(640.0))
                    .min_inner_size(960.0, 640.0)
                    .visible(!start_minimized)
                    .disable_drag_drop_handler()
                    .initialization_script(&init_script)
                    .on_navigation(move |url| {
                        let origin = url.origin().ascii_serialization();
                        if origin.eq_ignore_ascii_case(&nav_origin) {
                            return true;
                        }
                        let _ = open_external_url_checked(url.as_str());
                        false
                    })
                    .on_new_window(move |url, _features| {
                        let origin = url.origin().ascii_serialization();
                        if origin.eq_ignore_ascii_case(&new_win_origin) {
                            if url.path().starts_with("/api/") {
                                let path_q = match url.query() {
                                    Some(q) => format!("{}?{q}", url.path()),
                                    None => url.path().to_string(),
                                };
                                let p = Arc::clone(&dl_proxy);
                                let s = Arc::clone(&dl_settings);
                                let l = Arc::clone(&dl_logger);
                                tauri::async_runtime::spawn(async move {
                                    let dir = s.effective_download_dir();
                                    match p.download_api_to_dir(&path_q, &dir).await {
                                        Ok(saved) => {
                                            l.info(
                                                "download",
                                                &format!("saved export to {}", saved.display()),
                                            );
                                            let name = saved
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or("文件");
                                            send_system_notification(
                                                "下载完成",
                                                &format!("已保存 {name} 至下载目录"),
                                            );
                                        }
                                        Err(err) => {
                                            l.warn("download", &err);
                                            send_system_notification("下载失败", &err);
                                        }
                                    }
                                });
                            } else {
                                let path_q = match url.query() {
                                    Some(q) => format!("{}?{q}", url.path()),
                                    None => url.path().to_string(),
                                };
                                navigate_main_window(&new_win_app, &path_q);
                            }
                        } else {
                            let _ = open_external_url_checked(url.as_str());
                        }
                        tauri::webview::NewWindowResponse::Deny
                    });

            if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y)
                && (-4000..=12000).contains(&x)
                && (-2000..=8000).contains(&y)
            {
                win_builder = win_builder.position(f64::from(x), f64::from(y));
            }
            if cfg.window.maximized {
                win_builder = win_builder.maximized(true);
            }

            let main_win = win_builder.build()?;
            if (cfg.zoom - 1.0).abs() > f64::EPSILON {
                let _ = main_win.set_zoom(cfg.zoom);
            }

            // 系统托盘（打开 / 通知二级菜单 / 设置与关于 / 检查更新 / 退出）
            let show_item = MenuItemBuilder::with_id("show", "打开 HGOJ").build(app)?;
            let judge_toggle = CheckMenuItemBuilder::with_id("notif_judge", "判题结束通知")
                .checked(cfg.notifications.judge)
                .build(app)?;
            let contest_toggle = CheckMenuItemBuilder::with_id("notif_contest", "比赛开始提醒")
                .checked(cfg.notifications.contest)
                .build(app)?;
            let notif_submenu = SubmenuBuilder::with_id(app, "notifications", "通知开关")
                .items(&[&judge_toggle, &contest_toggle])
                .build()?;
            let settings_item = MenuItemBuilder::with_id("settings", "设置与关于").build(app)?;
            let update_item = MenuItemBuilder::with_id("check_update", "检查更新").build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "退出").build(app)?;

            let tray_menu = MenuBuilder::new(app)
                .items(&[
                    &show_item,
                    &notif_submenu,
                    &settings_item,
                    &update_item,
                    &quit_item,
                ])
                .build()?;

            let mut tray = TrayIconBuilder::with_id("hgoj")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .tooltip("HGOJ Desktop");
            #[cfg(target_os = "macos")]
            {
                let tray_icon = tauri::include_image!("icons/tray-template.png");
                tray = tray.icon_templated(tray_icon);
            }
            #[cfg(not(target_os = "macos"))]
            {
                let tray_icon = tauri::include_image!("icons/tray.png");
                tray = tray.icon(tray_icon);
            }

            let tray_settings = Arc::clone(&settings);
            tray.on_tray_icon_event(|tray_icon, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                    && let Some(win) = tray_icon.app_handle().get_webview_window("main")
                {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
            })
            .on_menu_event(move |app, event| match event.id().as_ref() {
                "show" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
                "notif_judge" => {
                    let mut notif = tray_settings.get().notifications;
                    notif.judge = !notif.judge;
                    let _ = tray_settings.update(DesktopSettingsPatch {
                        notifications: Some(notif),
                        ..Default::default()
                    });
                }
                "notif_contest" => {
                    let mut notif = tray_settings.get().notifications;
                    notif.contest = !notif.contest;
                    let _ = tray_settings.update(DesktopSettingsPatch {
                        notifications: Some(notif),
                        ..Default::default()
                    });
                }
                "settings" => open_settings_window(app, port),
                "check_update" => {
                    let s = Arc::clone(&tray_settings);
                    tauri::async_runtime::spawn(async move {
                        let res = hgoj_tauri::desktop::check_update_manifest(&s).await;
                        send_system_notification("HGOJ Desktop 更新检查", &res.message);
                    });
                }
                "quit" => {
                    remove_instance_lock();
                    app.exit(0);
                }
                _ => {}
            })
            .build(app)?;

            if trace_startup {
                logger.info(
                    "startup",
                    &format!("ready_ms={}", startup_t0.elapsed().as_millis()),
                );
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    let state = window.state::<DesktopAppState>();
                    // 持久化最后一次窗口尺寸与位置
                    if let (Ok(size), Ok(pos), Ok(max)) = (
                        window.inner_size(),
                        window.outer_position(),
                        window.is_maximized(),
                    ) {
                        let scale = window.scale_factor().unwrap_or(1.0);
                        let _ = state.settings.update(DesktopSettingsPatch {
                            window: Some(WindowStateSettings {
                                width: (f64::from(size.width) / scale).max(960.0),
                                height: (f64::from(size.height) / scale).max(640.0),
                                x: Some(pos.x),
                                y: Some(pos.y),
                                maximized: max,
                            }),
                            ..Default::default()
                        });
                    }
                    match state.settings.get().close_action {
                        CloseAction::Tray => {
                            api.prevent_close();
                            let _ = window.hide();
                        }
                        CloseAction::Quit => {
                            remove_instance_lock();
                        }
                    }
                }
                tauri::WindowEvent::Destroyed => {
                    remove_instance_lock();
                }
                _ => {}
            }
        });

    builder
        .run(tauri::generate_context!())
        .expect("error while running HGOJ Desktop");
}
