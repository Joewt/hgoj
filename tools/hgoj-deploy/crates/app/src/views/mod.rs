mod backups;
mod judges;
mod logs;
mod overlays;
mod overview;
mod services;
mod settings;
mod wizard;

use super::*;
use crate::i18n::short_path;
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, brand_mark, btn, icon_btn, pill, plain_dot, role_chip, status_dot, text_color,
    ButtonVariant, Theme, Tone,
};

use gpui::{
    div, prelude::*, px, rgba, AnyElement, Context, Div, Entity, FontWeight, IntoElement,
    MouseButton, SharedString, Window,
};

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::resolve(self.theme_mode, window);
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme.canvas)
            .text_color(text_color(theme.text))
            .text_size(px(13.0))
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_nav1))
            .on_action(cx.listener(Self::on_nav2))
            .on_action(cx.listener(Self::on_nav3))
            .on_action(cx.listener(Self::on_nav4))
            .on_action(cx.listener(Self::on_nav5))
            .on_action(cx.listener(Self::on_nav6))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_refresh_all))
            .on_action(cx.listener(Self::on_close_overlay))
            .on_action(cx.listener(Self::on_quit_app))
            .on_action(cx.listener(Self::on_open_site))
            .on_action(cx.listener(Self::on_hide_app));

        if let Some(error) = &self.startup_error {
            root = root.child(self.render_fatal_error(error, &theme, cx));
        } else if let Some(error) = &self.boot_error {
            root = root.child(self.render_boot_error(error, &theme, cx));
        } else if !self.ready {
            root = root.child(self.render_boot_loading(&theme));
        } else if let Some(config) = &self.config {
            if !config.wizard_completed {
                root = root.child(self.render_wizard(&theme, window, cx));
            } else {
                root = root.child(self.render_shell(&theme, window, cx));
            }
        } else {
            root = root.child(self.render_boot_loading(&theme));
        }

        if self.more_menu_open {
            root = root.child(self.render_more_menu_overlay(&theme, cx));
        }
        if self.add_judge_open {
            root = root.child(self.render_add_judge_overlay(&theme, window, cx));
        }
        if let Some(access) = &self.access_info {
            root = root.child(self.render_access_overlay(access, &theme, cx));
        }
        if let Some(remote) = &self.remote_detail {
            root = root.child(self.render_remote_detail_overlay(remote, &theme, cx));
        }
        if self.doctor_open {
            root = root.child(self.render_doctor_drawer(&theme, cx));
        }
        if self.env_editor_open {
            root = root.child(self.render_env_editor_drawer(&theme, window, cx));
        }
        if self.busy.is_some() {
            root = root.child(self.render_busy_overlay(&theme, cx));
        }
        if self.confirm_dialog.is_some() {
            root = root.child(self.render_confirm_overlay(&theme, cx));
        }
        if !self.toasts.is_empty() {
            root = root.child(self.render_toasts(&theme, cx));
        }
        root
    }
}

impl AppRoot {
    fn render_boot_loading(&self, theme: &Theme) -> Div {
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(14.0))
            .bg(theme.canvas)
            .child(brand_mark(46.0))
            .child(
                div()
                    .text_size(px(17.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(zh_en("正在启动 HGOJ Deploy…", "Starting HGOJ Deploy…")),
            )
            .child(
                div()
                    .text_color(text_color(theme.text_2))
                    .text_size(px(12.5))
                    .child(pick(
                        "正在初始化本地控制服务并读取配置",
                        "Initializing local control service and loading configuration",
                    )),
            )
    }

    fn render_boot_error(
        &self,
        error: &ErrorPayload,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .p(px(32.0))
            .bg(theme.canvas)
            .child(
                div()
                    .w(px(500.0))
                    .p(px(24.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.0))
                    .child(icon(IconName::Alert, 32.0, theme.danger))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(pick("启动失败", "Failed to start")),
                    )
                    .child(
                        div()
                            .w_full()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.danger_soft)
                            .text_size(px(12.0))
                            .text_color(text_color(theme.danger))
                            .child(error_text(error)),
                    )
                    .child(
                        btn(
                            "boot-retry",
                            pick("重试", "Retry"),
                            Some(IconName::Refresh),
                            ButtonVariant::Primary,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.boot_error = None;
                            this.refresh_config(cx);
                        })),
                    ),
            )
            .into_any_element()
    }

    fn render_fatal_error(
        &self,
        error: &ErrorPayload,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .p(px(32.0))
            .bg(theme.canvas)
            .child(
                div()
                    .w(px(500.0))
                    .p(px(24.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.0))
                    .child(icon(IconName::Alert, 32.0, theme.danger))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(pick(
                                "后台服务初始化失败",
                                "Background service failed to initialize",
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.danger_soft)
                            .text_size(px(12.0))
                            .text_color(text_color(theme.danger))
                            .child(error_text(error)),
                    )
                    .child(
                        btn(
                            "fatal-quit",
                            pick("退出", "Quit"),
                            Some(IconName::X),
                            ButtonVariant::Danger,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                    ),
            )
            .into_any_element()
    }

    fn render_toasts(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .bottom(px(42.0))
            .right(px(16.0))
            .w(px(360.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(self.toasts.iter().enumerate().map(|(idx, toast)| {
                let (color, ic) = match toast.kind {
                    ToastKind::Ok => (theme.ok, IconName::Check),
                    ToastKind::Err => (theme.danger, IconName::Alert),
                    ToastKind::Info => (theme.brand, IconName::Info),
                };
                div()
                    .id(("toast-item", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(9.0))
                    .pl(px(11.0))
                    .pr(px(12.0))
                    .py(px(10.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .border_l_3()
                    .border_color(color)
                    .rounded(px(10.0))
                    .shadow_lg()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if idx < this.toasts.len() {
                            this.toasts.remove(idx);
                            cx.notify();
                        }
                    }))
                    .child(icon(ic, 15.0, color))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.0))
                            .text_color(text_color(theme.text))
                            .child(toast.message.clone()),
                    )
            }))
    }

    fn render_shell(&self, theme: &Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(self.render_sidebar(theme, cx))
                    .child(div().w(px(1.0)).h_full().bg(theme.border))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .child(self.render_topbar(theme, cx))
                            .child(
                                div()
                                    .id("content-scroll")
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .min_w(px(0.0))
                                    .overflow_y_scroll()
                                    .px(px(24.0))
                                    .py(px(18.0))
                                    .child(self.render_current_view(theme, window, cx)),
                            ),
                    ),
            )
            .child(self.render_statusbar(theme, cx))
    }

    fn render_sidebar(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        let svc_count = if let Some(s) = &self.status {
            if !s.stack.services.is_empty() {
                s.stack.services.len()
            } else {
                5 + s.local_judges.len()
            }
        } else {
            5 + self
                .config
                .as_ref()
                .map(|c| c.local_judges.len())
                .unwrap_or(0)
        };
        let judge_count = self.total_machines_no_cx();

        let mut nav = div().flex().flex_col().gap(px(3.0)).w_full().px(px(8.0));
        for view in self.visible_views() {
            let active = self.view == view;
            let bg = if active {
                theme.brand_soft
            } else {
                rgba(0x00000000)
            };
            let fg = if active { theme.brand } else { theme.text_2 };
            let hover = if active {
                theme.brand_soft
            } else {
                theme.hover
            };
            let ic = match view {
                ViewId::Overview => IconName::Grid,
                ViewId::Services => IconName::Server,
                ViewId::Judges => IconName::Judge,
                ViewId::Logs => IconName::Terminal,
                ViewId::Backups => IconName::Archive,
                ViewId::Settings => IconName::Sliders,
            };
            let badge_num: Option<String> = match view {
                ViewId::Services if role == Role::Server => Some(svc_count.to_string()),
                ViewId::Judges if role == Role::Server => Some(judge_count.to_string()),
                _ => None,
            };
            let id = format!("nav-{view:?}");
            let mut item = div()
                .id(id)
                .relative()
                .h(px(38.0))
                .w_full()
                .px(px(10.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .rounded(px(8.0))
                .bg(bg)
                .text_color(text_color(if active { theme.brand } else { theme.text }))
                .text_size(px(13.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_view(view, cx);
                }));
            if active {
                item = item.child(
                    div()
                        .absolute()
                        .left(px(-8.0))
                        .top(px(9.0))
                        .bottom(px(9.0))
                        .w(px(3.0))
                        .rounded_r_full()
                        .bg(theme.brand),
                );
            }
            item = item
                .child(icon(ic, 16.0, fg))
                .child(div().flex_1().truncate().child(view.title()));
            if let Some(num) = badge_num {
                item = item.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(if active {
                            theme.brand.opacity(0.16)
                        } else {
                            theme.subtle
                        })
                        .text_size(px(10.5))
                        .text_color(text_color(if active { theme.brand } else { theme.text_2 }))
                        .child(num),
                );
            }
            nav = nav.child(item);
        }

        let (status_label, _, status_tone) = self.status_meta();
        let mini_sub = if role == Role::Server {
            self.status
                .as_ref()
                .map(|s| {
                    if s.docker.daemon_running {
                        format!("Docker {}", s.docker.version)
                    } else {
                        pick("Docker 未连接", "Docker offline")
                    }
                })
                .unwrap_or_else(|| pick("检测 Docker…", "Checking Docker…"))
        } else {
            let url = self.server_url();
            if url.is_empty() {
                pick("未配置主控端", "No master URL")
            } else {
                url
            }
        };

        let (theme_icon, theme_label) = match self.theme_mode {
            ThemeMode::System => (IconName::Monitor, pick("跟随系统", "System")),
            ThemeMode::Dark => (IconName::Moon, pick("深色主题", "Dark")),
            ThemeMode::Light => (IconName::Sun, pick("浅色主题", "Light")),
        };
        let lang_label = match lang() {
            Lang::Zh => "EN",
            Lang::En => "中文",
        };
        let hover_bg = theme.hover;

        div()
            .w(px(220.0))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .child(
                div()
                    .px(px(16.0))
                    .pt(px(16.0))
                    .pb(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(brand_mark(34.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_size(px(14.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(text_color(theme.text))
                                            .child("HGOJ Deploy"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(text_color(theme.text_3))
                                            .truncate()
                                            .child(pick("内网比赛部署与运维", "LAN Contest Ops")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(role_chip(
                                if role == Role::Server {
                                    pick("主控端", "Master")
                                } else {
                                    pick("判题机", "Judge")
                                },
                                theme,
                            ))
                            .when_some(
                                self.config.as_ref().map(|c| c.image_tag.clone()),
                                |this, tag| {
                                    this.child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(text_color(theme.text_3))
                                            .child(tag),
                                    )
                                },
                            ),
                    ),
            )
            .child(nav)
            .child(div().flex_1())
            .child(
                div()
                    .p(px(10.0))
                    .border_t_1()
                    .border_color(theme.border)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(9.0))
                            .rounded(px(9.0))
                            .bg(theme.subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.0))
                            .child(status_dot(status_tone, false, theme))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(text_color(theme.text))
                                            .truncate()
                                            .child(status_label),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(text_color(theme.text_2))
                                            .truncate()
                                            .child(mini_sub),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("sidebar-theme-btn")
                                    .flex_1()
                                    .h(px(30.0))
                                    .px(px(9.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.surface)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.5))
                                    .text_color(text_color(theme.text_2))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cycle_theme_mode(cx);
                                    }))
                                    .child(icon(theme_icon, 14.0, theme.text_2))
                                    .child(theme_label),
                            )
                            .child(
                                div()
                                    .id("sidebar-lang-btn")
                                    .h(px(30.0))
                                    .px(px(9.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.surface)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(11.5))
                                    .text_color(text_color(theme.text_2))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_language(cx);
                                    }))
                                    .child(icon(IconName::Globe, 13.0, theme.text_2))
                                    .child(lang_label),
                            ),
                    ),
            )
    }

    fn render_topbar(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        let (status_label, _, status_tone) = self.status_meta();
        let running = if role == Role::Server {
            self.status
                .as_ref()
                .map(|s| s.stack.running)
                .unwrap_or(false)
        } else {
            self.judge_running == Some(true)
        };

        let mut actions = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(pill(status_label, status_tone, true, theme));

        if role == Role::Server {
            actions = actions.child(
                btn(
                    "topbar-primary",
                    pick("打开比赛系统", "Open Site"),
                    Some(IconName::External),
                    ButtonVariant::Primary,
                    false,
                    !running,
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if running {
                        this.open_contest_site(cx);
                    }
                })),
            );
        } else {
            actions = actions.child(
                btn(
                    "topbar-primary",
                    pick("重新连接", "Reconnect"),
                    Some(IconName::Refresh),
                    ButtonVariant::Primary,
                    false,
                    false,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.start_judge_flow(cx))),
            );
        }

        actions = actions.child(
            icon_btn("topbar-more", IconName::More, self.more_menu_open, theme).on_click(
                cx.listener(|this, _, _, cx| {
                    this.more_menu_open = !this.more_menu_open;
                    cx.notify();
                }),
            ),
        );

        div()
            .h(px(64.0))
            .flex_none()
            .w_full()
            .px(px(24.0))
            .bg(theme.canvas)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(19.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_color(theme.text))
                            .child(self.view.title()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(text_color(theme.text_2))
                            .truncate()
                            .child(self.view.subtitle(role)),
                    ),
            )
            .child(actions)
    }

    fn render_more_menu_overlay(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        let hover_bg = theme.hover;
        let menu_item = |id: &'static str, ic: IconName, label: String, danger: bool| {
            let fg = if danger { theme.danger } else { theme.text };
            let ic_fg = if danger { theme.danger } else { theme.text_2 };
            div()
                .id(id)
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.5))
                .text_color(text_color(fg))
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .child(icon(ic, 14.0, ic_fg))
                .child(label)
        };

        div()
            .id("more-menu-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.more_menu_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("more-menu-pop")
                    .absolute()
                    .top(px(56.0))
                    .right(px(24.0))
                    .w(px(204.0))
                    .p(px(5.0))
                    .rounded(px(10.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        menu_item(
                            "menu-refresh",
                            IconName::Refresh,
                            pick("刷新全部状态", "Refresh All"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            this.refresh_all(cx);
                        })),
                    )
                    .child(
                        menu_item(
                            "menu-env-editor",
                            IconName::FileCode,
                            pick("服务环境变量（Env）", "Service Env Editor"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            this.open_env_editor("api", cx);
                        })),
                    )
                    .child(
                        menu_item(
                            "menu-doctor",
                            IconName::Shield,
                            pick("环境诊断", "Environment Checkup"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            this.refresh_doctor(cx, true);
                        })),
                    )
                    .child(
                        menu_item(
                            "menu-copy-url",
                            IconName::Copy,
                            if role == Role::Server {
                                pick("复制内网地址", "Copy LAN Address")
                            } else {
                                pick("复制主控端地址", "Copy Master Address")
                            },
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.more_menu_open = false;
                            let url = if role == Role::Server {
                                let lan = this.lan_url();
                                if lan.is_empty() {
                                    this.server_url()
                                } else {
                                    lan
                                }
                            } else {
                                this.server_url()
                            };
                            this.copy_text(url, pick("地址已复制", "Address copied"), cx);
                        })),
                    )
                    .child(div().my(px(3.0)).h(px(1.0)).bg(theme.border))
                    .child(
                        menu_item(
                            "menu-wizard",
                            IconName::Sliders,
                            pick("重新运行初始化向导", "Re-run Setup Wizard"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            this.reset_wizard_flow(cx);
                        })),
                    )
                    .child(
                        menu_item(
                            "menu-clear-data",
                            IconName::Trash,
                            pick("清除数据并重置", "Clear Data & Reset"),
                            true,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            this.clear_all_data_flow(cx);
                        })),
                    )
                    .child(
                        menu_item(
                            "menu-hide",
                            IconName::Tray,
                            pick("隐藏到后台", "Hide Window"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more_menu_open = false;
                            cx.hide();
                        })),
                    )
                    .child(
                        menu_item("menu-quit", IconName::X, pick("退出应用", "Quit App"), true)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.more_menu_open = false;
                                this.quit_with_confirm(cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_statusbar(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let role = self.config.as_ref().map(|c| c.role).unwrap_or(Role::Server);
        let docker_ok = self
            .status
            .as_ref()
            .map(|s| s.docker.daemon_running)
            .unwrap_or(false);
        let docker_text = if self.status.is_none() {
            pick("Docker 检测中", "Docker checking")
        } else if docker_ok {
            pick("Docker 正常", "Docker OK")
        } else {
            pick("Docker 未运行", "Docker offline")
        };
        let docker_color = if docker_ok { theme.ok } else { theme.warn };

        let judge_summary = if role == Role::Server {
            let machines = self.total_machines_no_cx();
            let slots = self.total_slots_no_cx();
            pick(
                format!("判题 {machines} 台 / {slots} 位"),
                format!("Judges {machines} / {slots} slots"),
            )
        } else {
            let slots = self.total_slots_no_cx();
            let (st, _, _) = self.status_meta();
            pick(
                format!("判题位 {slots} · {st}"),
                format!("{slots} slots · {st}"),
            )
        };

        let (link_label, link_copy_value) = if role == Role::Server {
            let dir = self
                .config
                .as_ref()
                .map(|c| c.data_dir.clone())
                .unwrap_or_default();
            (
                pick(
                    format!("数据目录 {}", short_path(&dir)),
                    format!("Data {}", short_path(&dir)),
                ),
                dir,
            )
        } else {
            let url = self.server_url();
            (pick(format!("主控端 {url}"), format!("Master {url}")), url)
        };

        let shortcut_hint = if cfg!(target_os = "macos") {
            let n = self.visible_views().len();
            pick(format!("⌘1–{n} 切换"), format!("⌘1–{n} switch"))
        } else {
            let n = self.visible_views().len();
            pick(format!("Ctrl+1–{n} 切换"), format!("Ctrl+1–{n} switch"))
        };

        let brand = theme.brand;
        div()
            .h(px(30.0))
            .flex_none()
            .w_full()
            .px(px(14.0))
            .bg(theme.surface)
            .border_t_1()
            .border_color(theme.border)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .text_color(text_color(theme.text_2))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .child(plain_dot(docker_color, 7.0))
                            .child(docker_text),
                    )
                    .child(div().text_color(text_color(theme.border_strong)).child("·"))
                    .child(judge_summary)
                    .when(!link_copy_value.is_empty(), |this| {
                        let value = link_copy_value.clone();
                        this.child(div().text_color(text_color(theme.border_strong)).child("·"))
                            .child(
                                div()
                                    .id("statusbar-copy-link")
                                    .text_color(text_color(brand))
                                    .cursor_pointer()
                                    .hover(|s| s.underline())
                                    .truncate()
                                    .child(link_label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text(
                                            value.clone(),
                                            pick("已复制到剪贴板", "Copied to clipboard"),
                                            cx,
                                        );
                                    })),
                            )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .flex_none()
                    .child(
                        div()
                            .text_color(text_color(theme.text_3))
                            .child(shortcut_hint),
                    )
                    .child(div().text_color(text_color(theme.border_strong)).child("·"))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            )
    }

    fn render_current_view(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.view {
            ViewId::Overview => self.render_overview(theme, cx),
            ViewId::Services => self.render_services(theme, cx),
            ViewId::Judges => self.render_judges(theme, window, cx),
            ViewId::Logs => self.render_logs(theme, window, cx),
            ViewId::Backups => self.render_backups(theme, cx),
            ViewId::Settings => self.render_settings(theme, window, cx),
        }
    }

    fn input_box(
        &self,
        input: &Entity<TextInput>,
        width: Option<f32>,
        theme: &Theme,
        window: &Window,
        cx: &App,
    ) -> Div {
        let focused = input.read(cx).is_focused(window);
        let mut el = div()
            .h(px(34.0))
            .px(px(10.0))
            .bg(if theme.dark {
                theme.canvas
            } else {
                theme.surface
            })
            .border_1()
            .border_color(if focused { theme.brand } else { theme.border })
            .rounded(px(8.0))
            .flex()
            .items_center()
            .min_w(px(0.0));
        if let Some(w) = width {
            el = el.w(px(w));
        } else {
            el = el.flex_1();
        }
        el.child(input.clone())
    }

    fn password_box(
        &self,
        id: &'static str,
        input: &Entity<TextInput>,
        width: Option<f32>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let focused = input.read(cx).is_focused(window);
        let secure = input.read(cx).is_secure();
        let target = input.clone();
        let mut el = div()
            .h(px(34.0))
            .pl(px(10.0))
            .pr(px(4.0))
            .bg(if theme.dark {
                theme.canvas
            } else {
                theme.surface
            })
            .border_1()
            .border_color(if focused { theme.brand } else { theme.border })
            .rounded(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .min_w(px(0.0));
        if let Some(w) = width {
            el = el.w(px(w));
        } else {
            el = el.flex_1();
        }
        el.child(div().flex_1().h_full().min_w(px(0.0)).child(input.clone()))
            .child(
                icon_btn(
                    id,
                    if secure {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    },
                    !secure,
                    theme,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    target.update(cx, |input, cx| {
                        input.toggle_secure(cx);
                    });
                })),
            )
    }

    fn field_col(
        &self,
        label: impl Into<SharedString>,
        control: impl IntoElement,
        theme: &Theme,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .min_w(px(0.0))
            .flex_1()
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(text_color(theme.text_2))
                    .child(label.into()),
            )
            .child(control)
    }

    pub(super) fn service_label(id: &str) -> String {
        match id {
            "web" => pick("比赛网站", "Web"),
            "api" => pick("业务接口", "API"),
            "postgres" => pick("数据库", "Database"),
            "redis" => pick("缓存", "Cache"),
            "rustfs" => pick("对象存储", "Object Storage"),
            _ if id.starts_with("judge") => {
                let suffix = id.trim_start_matches("judge-");
                if suffix.is_empty() || suffix == "judge" {
                    pick("判题服务", "Judge")
                } else {
                    pick(format!("判题服务 {suffix}"), format!("Judge {suffix}"))
                }
            }
            _ => id.to_string(),
        }
    }

    fn service_desc(id: &str) -> String {
        match id {
            "web" => pick("nginx + 前端", "nginx + frontend"),
            "api" => pick(
                "REST / SSE / 判题控制面",
                "REST / SSE / judge control plane",
            ),
            "postgres" => "PostgreSQL 18".to_string(),
            "redis" => "Redis 7".to_string(),
            "rustfs" => "RustFS (S3)".to_string(),
            _ if id.starts_with("judge") => "HGOJ judge worker".to_string(),
            _ => String::new(),
        }
    }

    fn state_label(value: &str) -> String {
        match value {
            "running" | "up" | "healthy" => pick("运行中", "Running"),
            "restarting" => pick("重启中", "Restarting"),
            "created" => pick("已创建", "Created"),
            "exited" | "stopped" | "dead" | "removing" => pick("已停止", "Stopped"),
            "" => pick("未知", "Unknown"),
            other => other.to_string(),
        }
    }

    fn state_tone(value: &str) -> Tone {
        match value {
            "running" | "up" | "healthy" => Tone::Ok,
            "restarting" | "created" => Tone::Warn,
            "exited" | "stopped" | "dead" | "removing" => Tone::Danger,
            _ => Tone::Neutral,
        }
    }

    fn health_label(value: &str) -> String {
        match value {
            "" => "—".to_string(),
            "healthy" => pick("通过", "Healthy"),
            "unhealthy" => pick("失败", "Unhealthy"),
            "starting" => pick("检查中", "Starting"),
            other => other.to_string(),
        }
    }

    fn health_tone(value: &str) -> Tone {
        match value {
            "healthy" => Tone::Ok,
            "unhealthy" => Tone::Danger,
            "starting" => Tone::Warn,
            _ => Tone::Neutral,
        }
    }

    fn node_status_label(value: &str) -> String {
        match value {
            "online" => pick("在线", "Online"),
            "draining" => pick("排空中", "Draining"),
            "offline" => pick("离线", "Offline"),
            "" => pick("未知", "Unknown"),
            other => other.to_string(),
        }
    }

    fn node_status_tone(value: &str) -> Tone {
        match value {
            "online" => Tone::Ok,
            "draining" => Tone::Warn,
            "offline" => Tone::Neutral,
            _ => Tone::Warn,
        }
    }

    fn remote_status_label(value: &str) -> String {
        match value {
            "pending" => pick("待接入", "Pending"),
            "online" => pick("在线", "Online"),
            "draining" => pick("排空中", "Draining"),
            "offline" => pick("离线", "Offline"),
            other => other.to_string(),
        }
    }

    fn remote_status_tone(value: &str) -> Tone {
        match value {
            "online" => Tone::Ok,
            "pending" | "draining" => Tone::Warn,
            "offline" => Tone::Neutral,
            _ => Tone::Neutral,
        }
    }

    fn status_meta(&self) -> (String, String, Tone) {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        if is_server {
            if !self.status_error.is_empty() && self.status.is_none() {
                return (
                    pick("状态未知", "Status unknown"),
                    pick("无法读取运行状态", "Unable to read runtime status"),
                    Tone::Warn,
                );
            }
            if !self
                .status
                .as_ref()
                .map(|s| s.stack.running)
                .unwrap_or(false)
            {
                return (
                    pick("已停止", "Stopped"),
                    pick("比赛系统未运行", "Contest system is not running"),
                    Tone::Neutral,
                );
            }
            if self.total_machines_no_cx() == 0 {
                return (
                    pick("无判题机", "No judges"),
                    pick(
                        "提交会排队，请添加判题机",
                        "Submissions will queue; add a judge",
                    ),
                    Tone::Warn,
                );
            }
            (
                pick("运行中", "Running"),
                pick("比赛系统已就绪", "Contest system is ready"),
                Tone::Ok,
            )
        } else {
            match self.judge_running {
                Some(true) => (
                    pick("已启动", "Running"),
                    pick("本机判题容器已启动", "Local judge container is running"),
                    Tone::Ok,
                ),
                Some(false) => (
                    pick("已停止", "Stopped"),
                    pick("本机判题容器未启动", "Local judge container is not running"),
                    Tone::Neutral,
                ),
                None => (
                    pick("待检测", "Pending"),
                    pick(
                        "执行启动或停止后显示本次会话状态",
                        "Start or stop the judge to show session state",
                    ),
                    Tone::Warn,
                ),
            }
        }
    }

    fn total_machines_no_cx(&self) -> u32 {
        let server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        if server {
            let local = self
                .status
                .as_ref()
                .map(|s| s.local_judges.len())
                .unwrap_or_else(|| {
                    self.config
                        .as_ref()
                        .map(|c| c.local_judges.len())
                        .unwrap_or(0)
                });
            local as u32 + self.remote_online_count_no_cx() as u32
        } else {
            self.config
                .as_ref()
                .map(|c| c.judge.instances as u32)
                .unwrap_or(0)
        }
    }

    fn remote_online_count_no_cx(&self) -> usize {
        if let Some(overview) = &self.admin_overview {
            let local_ids: Vec<String> = self
                .status
                .as_ref()
                .map(|s| s.local_judges.iter().map(|j| j.id.clone()).collect())
                .unwrap_or_else(|| {
                    self.config
                        .as_ref()
                        .map(|c| c.local_judges.iter().map(|j| j.id.clone()).collect())
                        .unwrap_or_default()
                });
            overview
                .nodes
                .iter()
                .filter(|node| !local_ids.contains(&node.node_id) && node.status == "online")
                .count()
        } else {
            self.remote_judges()
                .iter()
                .filter(|judge| judge.status == "online")
                .count()
        }
    }

    fn local_slots_no_cx(&self) -> u32 {
        if let Some(status) = &self.status {
            status
                .local_judges
                .iter()
                .map(|j| j.concurrency as u32 * j.instances.max(1) as u32)
                .sum()
        } else {
            self.config
                .as_ref()
                .map(|c| {
                    c.local_judges
                        .iter()
                        .map(|j| j.concurrency as u32 * j.instances.max(1) as u32)
                        .sum()
                })
                .unwrap_or(0)
        }
    }

    fn remote_slots_no_cx(&self) -> u32 {
        if let Some(overview) = &self.admin_overview {
            let local_ids: Vec<String> = self
                .status
                .as_ref()
                .map(|s| s.local_judges.iter().map(|j| j.id.clone()).collect())
                .unwrap_or_else(|| {
                    self.config
                        .as_ref()
                        .map(|c| c.local_judges.iter().map(|j| j.id.clone()).collect())
                        .unwrap_or_default()
                });
            overview
                .nodes
                .iter()
                .filter(|n| !local_ids.contains(&n.node_id) && n.status == "online")
                .map(|n| n.max_concurrency as u32)
                .sum()
        } else {
            self.remote_judges()
                .iter()
                .filter(|j| j.status == "online")
                .map(|j| j.concurrency as u32)
                .sum()
        }
    }

    fn total_slots_no_cx(&self) -> u32 {
        let server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        if server {
            self.local_slots_no_cx() + self.remote_slots_no_cx()
        } else {
            self.config
                .as_ref()
                .map(|c| c.judge.instances as u32 * c.judge.concurrency as u32)
                .unwrap_or(0)
        }
    }

    fn resolved_image_preview(&self, cx: &App) -> (String, String, String) {
        let tag = {
            let raw = self.read_input(&self.inputs.version, cx);
            let t = raw.trim();
            if t.is_empty() {
                hgoj_deploy_core::models::DEFAULT_IMAGE_TAG.to_string()
            } else {
                t.to_string()
            }
        };
        let api = non_empty(self.read_input(&self.inputs.custom_api, cx))
            .unwrap_or_else(|| format!("ghcr.io/joewt/hgoj-api:{tag}"));
        let judge = non_empty(self.read_input(&self.inputs.custom_judge, cx))
            .unwrap_or_else(|| format!("ghcr.io/joewt/hgoj-judge:{tag}"));
        let web = non_empty(self.read_input(&self.inputs.custom_web, cx))
            .unwrap_or_else(|| format!("ghcr.io/joewt/hgoj-web:{tag}"));
        (api, judge, web)
    }

    fn apply_mirror_preset(&mut self, registry: Option<&str>, cx: &mut Context<Self>) {
        if let Some(reg) = registry {
            let raw = self.read_input(&self.inputs.version, cx);
            let tag = if raw.trim().is_empty() {
                hgoj_deploy_core::models::DEFAULT_IMAGE_TAG.to_string()
            } else {
                raw.trim().to_string()
            };
            self.set_input(
                &self.inputs.custom_api.clone(),
                format!("{reg}/hgoj-api:{tag}"),
                cx,
            );
            self.set_input(
                &self.inputs.custom_judge.clone(),
                format!("{reg}/hgoj-judge:{tag}"),
                cx,
            );
            self.set_input(
                &self.inputs.custom_web.clone(),
                format!("{reg}/hgoj-web:{tag}"),
                cx,
            );
        } else {
            self.set_input(&self.inputs.custom_api.clone(), "", cx);
            self.set_input(&self.inputs.custom_judge.clone(), "", cx);
            self.set_input(&self.inputs.custom_web.clone(), "", cx);
        }
        cx.notify();
    }

    fn render_version_picker_list(
        &self,
        id_prefix: &'static str,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.read_input(&self.inputs.version, cx);
        let hover_bg = theme.hover;
        div()
            .id(format!("{id_prefix}-ver-list"))
            .w_full()
            .max_h(px(210.0))
            .overflow_y_scroll()
            .rounded(px(8.0))
            .border_1()
            .border_color(theme.border)
            .bg(if theme.dark {
                theme.canvas
            } else {
                theme.surface
            })
            .p(px(4.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(self.versions.iter().enumerate().map(|(idx, ver)| {
                let selected = versions_equal(&current, &ver.tag);
                let tag = ver.tag.clone();
                let date = ver
                    .published_at
                    .as_deref()
                    .map(|s| s.chars().take(10).collect::<String>())
                    .unwrap_or_default();
                div()
                    .id((id_prefix, idx))
                    .h(px(30.0))
                    .px(px(9.0))
                    .rounded(px(6.0))
                    .bg(if selected {
                        theme.brand_soft
                    } else {
                        rgba(0x00000000)
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(if selected { theme.brand_soft } else { hover_bg }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_input(&this.inputs.version.clone(), tag.clone(), cx);
                        this.version_picker_open = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(text_color(if selected {
                                        theme.brand
                                    } else {
                                        theme.text
                                    }))
                                    .child(ver.tag.clone()),
                            )
                            .when(ver.prerelease, |this| {
                                this.child(badge(pick("预发布", "Pre"), Tone::Warn, theme))
                            })
                            .when(ver.source == "tag", |this| {
                                this.child(badge("Tag", Tone::Neutral, theme))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .when(!date.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(text_color(theme.text_3))
                                        .child(date),
                                )
                            })
                            .when(selected, |this| {
                                this.child(icon(IconName::Check, 13.0, theme.brand))
                            }),
                    )
            }))
            .into_any_element()
    }
}
