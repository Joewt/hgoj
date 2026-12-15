mod app;
mod bus;
mod i18n;
mod icons;
mod input;
mod ui;

use gpui::{
    prelude::*, px, size, App, Bounds, Focusable, Menu, MenuItem, OsAction, TitlebarOptions,
    WindowBounds, WindowOptions,
};
use gpui_platform::application;
use hgoj_deploy_core::models::ThemeMode;

use crate::app::{AppRoot, HideApp, OpenSettings, OpenSite, QuitApp, RefreshAll};
use crate::i18n::pick;
use crate::ui::UiThemeGlobal;

fn main() {
    i18n::init_lang();
    let app = application();
    app.on_reopen(|cx| {
        cx.activate(true);
    });
    app.run(|cx: &mut App| {
        cx.set_global(UiThemeGlobal {
            mode: ThemeMode::System,
        });
        input::bind_input_keys(cx);
        app::bind_app_keys(cx);
        cx.set_app_identity("ac.hgoj.deploy", "HGOJ Deploy");

        let root = cx.new(AppRoot::new);
        root.update(cx, |root, cx| root.start(cx));

        // Global action fallbacks so native menu bar & Dock menu work even when window is hidden
        let root_for_quit = root.clone();
        cx.on_action(move |_: &QuitApp, cx| {
            root_for_quit.update(cx, |root, cx| root.quit_with_confirm(cx));
        });
        let root_for_site = root.clone();
        cx.on_action(move |_: &OpenSite, cx| {
            root_for_site.update(cx, |root, cx| root.open_contest_site(cx));
        });
        let root_for_settings = root.clone();
        cx.on_action(move |_: &OpenSettings, cx| {
            cx.activate(true);
            root_for_settings.update(cx, |root, cx| root.open_settings_view(cx));
        });
        cx.on_action(|_: &HideApp, cx| {
            cx.hide();
        });

        cx.set_menus(vec![
            Menu::new("HGOJ Deploy").items([
                MenuItem::action(pick("设置…", "Settings…"), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(pick("打开比赛系统", "Open Contest Site"), OpenSite),
                MenuItem::action(pick("刷新状态", "Refresh Status"), RefreshAll),
                MenuItem::separator(),
                MenuItem::action(pick("隐藏 HGOJ Deploy", "Hide HGOJ Deploy"), HideApp),
                MenuItem::action(pick("退出 HGOJ Deploy", "Quit HGOJ Deploy"), QuitApp),
            ]),
            Menu::new(pick("编辑", "Edit")).items([
                MenuItem::os_action(pick("剪切", "Cut"), input::Cut, OsAction::Cut),
                MenuItem::os_action(pick("复制", "Copy"), input::Copy, OsAction::Copy),
                MenuItem::os_action(pick("粘贴", "Paste"), input::Paste, OsAction::Paste),
                MenuItem::os_action(
                    pick("全选", "Select All"),
                    input::SelectAll,
                    OsAction::SelectAll,
                ),
            ]),
        ]);

        cx.set_dock_menu(vec![
            MenuItem::action(pick("打开比赛系统", "Open Contest Site"), OpenSite),
            MenuItem::action(pick("打开设置", "Open Settings"), OpenSettings),
            MenuItem::separator(),
            MenuItem::action(pick("退出 HGOJ Deploy", "Quit HGOJ Deploy"), QuitApp),
        ]);

        let root_for_quit_hook = root.clone();
        cx.on_app_quit(move |cx| {
            root_for_quit_hook.update(cx, |root, _| root.shutdown_runtime());
            async {}
        })
        .detach();

        let root_for_window = root.clone();
        let bounds = Bounds::centered(None, size(px(1220.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1024.0), px(680.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("HGOJ Deploy".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                let root_close = root_for_window.clone();
                window.on_window_should_close(cx, move |_window, cx| {
                    let critical = root_close.read(cx).is_critical_task_running();
                    if critical {
                        root_close.update(cx, |root, cx| {
                            root.quit_with_confirm(cx);
                        });
                        return false;
                    }
                    #[cfg(target_os = "macos")]
                    {
                        // Keep running in background (Dock click reopens window);
                        // contest Docker containers stay alive.
                        cx.hide();
                        false
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        true
                    }
                });
                let focus = root_for_window.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                root_for_window
            },
        )
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
