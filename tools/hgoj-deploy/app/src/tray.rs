use hgoj_deploy_core::compose::PROJECT_NAME;
use hgoj_deploy_core::docker;
use hgoj_deploy_core::models::Role;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "打开控制台").build(app)?;
    let site = MenuItemBuilder::with_id("site", "打开比赛网站").build(app)?;
    let stop = MenuItemBuilder::with_id("stop", "停止服务").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "退出 HGOJ Deploy").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&open, &site, &stop, &quit])
        .build()?;
    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "site" => {
                let (role, server_url, judge_url) = tauri::async_runtime::block_on(async {
                    let state = app.state::<AppState>();
                    let config = state.config.lock().await;
                    (
                        config.role,
                        config.server_url.clone(),
                        config.judge.server_url.clone(),
                    )
                });
                let url = if role == Role::Judge {
                    judge_url
                } else {
                    server_url
                };
                if !url.trim().is_empty() {
                    let _ = open::that(url);
                }
            }
            "stop" => {
                let (role, data_dir) = tauri::async_runtime::block_on(async {
                    let state = app.state::<AppState>();
                    let config = state.config.lock().await;
                    (config.role, config.data_dir.clone())
                });
                let app_handle: AppHandle = (*app).clone();
                tauri::async_runtime::spawn(async move {
                    let paths = hgoj_deploy_core::paths::AppPaths::resolve(&data_dir);
                    if role == Role::Judge {
                        let _ = docker::compose(
                            &[
                                "-f".into(),
                                "judge-compose.yml".into(),
                                "-p".into(),
                                "hgoj-deploy-judge".into(),
                                "down".into(),
                            ],
                            &paths.compose_dir,
                        )
                        .await;
                    } else {
                        let _ = docker::stop_stack(&paths.compose_dir, PROJECT_NAME).await;
                    }
                    let _ = app_handle.emit("deploy://stopped", ());
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
