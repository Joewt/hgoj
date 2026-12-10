mod commands;
mod state;
mod tray;

use tauri::Emitter;

use state::AppState;

pub fn run() {
    let state = tauri::async_runtime::block_on(AppState::new())
        .expect("failed to initialize HGOJ Deploy state");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::detect_environment,
            commands::doctor_checks,
            commands::first_run,
            commands::start_server,
            commands::stop_server,
            commands::server_status,
            commands::add_judge,
            commands::list_hgoj_versions,
            commands::check_port,
            commands::prepare_version,
            commands::restart_service,
            commands::restart_all,
            commands::remove_local_judge,
            commands::admin_login,
            commands::start_browser_login,
            commands::poll_browser_login,
            commands::admin_logout,
            commands::admin_overview,
            commands::admin_tokens,
            commands::admin_create_token,
            commands::admin_revoke_token,
            commands::backup_now,
            commands::list_backups,
            commands::restore_backup,
            commands::start_logs,
            commands::stop_logs,
            commands::start_judge,
            commands::stop_judge,
            commands::open_external,
            commands::minimize_to_tray,
            commands::quit_app,
        ])
        .setup(|app| {
            tray::setup(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                let _ = window.emit("deploy://minimized", ());
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running HGOJ Deploy");
}
