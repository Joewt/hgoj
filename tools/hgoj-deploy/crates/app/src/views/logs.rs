use super::super::*;
use crate::icons::{icon, IconName};
use crate::ui::{banner_box, btn, switch_toggle, text_color, ButtonVariant, Theme, Tone};

use gpui::{div, prelude::*, px, rgb, rgba, AnyElement, Context, FontWeight, Window};

impl AppRoot {
    pub(super) fn render_logs(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let filtered = self.filtered_logs(cx);
        let total_filtered = filtered.len();
        let display_start = total_filtered.saturating_sub(800);
        let visible = &filtered[display_start..];
        let new_count = self.log_new_count;
        let following = self.log_follow;

        let service_chips: Vec<(&str, String)> = if is_server {
            vec![
                ("all", pick("全部", "All")),
                ("web", pick("网站", "Web")),
                ("api", pick("接口", "API")),
                ("postgres", pick("数据库", "DB")),
                ("redis", pick("缓存", "Redis")),
                ("rustfs", pick("对象存储", "RustFS")),
                ("judge", pick("判题", "Judge")),
            ]
        } else {
            vec![
                ("all", pick("全部", "All")),
                ("judge", pick("判题", "Judge")),
            ]
        };

        let levels = ["ALL", "INFO", "WARN", "ERROR", "DEBUG"];
        let hover_bg = theme.hover;

        let mut page = div().flex().flex_col().gap(px(12.0)).w_full().h_full();

        if let Some(error) = &self.log_error {
            page = page.child(banner_box(
                IconName::Alert,
                error_text(error),
                Tone::Danger,
                theme,
            ));
        }

        // Toolbar row 1: Service chips + Search + Actions
        page = page.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .children(service_chips.into_iter().map(|(key, label)| {
                            let active = self.log_service_filter == key;
                            let k = key.to_string();
                            div()
                                .id(format!("log-svc-{key}"))
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(if active {
                                    theme.brand_soft
                                } else {
                                    theme.surface
                                })
                                .border_1()
                                .border_color(if active { theme.brand } else { theme.border })
                                .text_size(px(12.0))
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(text_color(if active {
                                    theme.brand
                                } else {
                                    theme.text_2
                                }))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .hover(move |s| {
                                    s.bg(if active { theme.brand_soft } else { hover_bg })
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.log_service_filter = k.clone();
                                    cx.notify();
                                }))
                                .child(label)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .h(px(30.0))
                                .w(px(210.0))
                                .px(px(9.0))
                                .rounded(px(8.0))
                                .bg(if theme.dark {
                                    theme.canvas
                                } else {
                                    theme.surface
                                })
                                .border_1()
                                .border_color(
                                    if self.inputs.logs_search.read(cx).is_focused(window) {
                                        theme.brand
                                    } else {
                                        theme.border
                                    },
                                )
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(icon(IconName::Search, 13.0, theme.text_3))
                                .child(
                                    div()
                                        .flex_1()
                                        .h_full()
                                        .min_w(px(0.0))
                                        .child(self.inputs.logs_search.clone()),
                                ),
                        )
                        .child(
                            btn(
                                "log-copy-visible",
                                pick("复制", "Copy"),
                                Some(IconName::Copy),
                                ButtonVariant::Default,
                                true,
                                total_filtered == 0,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let lines = this.filtered_logs(cx);
                                if lines.is_empty() {
                                    return;
                                }
                                let text = lines
                                    .iter()
                                    .map(|l| {
                                        format!(
                                            "{} [{}] {}: {}",
                                            l.time,
                                            l.level.label(),
                                            l.service,
                                            l.message
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                this.copy_text(
                                    text,
                                    pick(
                                        format!("已复制 {} 行日志", lines.len()),
                                        format!("Copied {} log lines", lines.len()),
                                    ),
                                    cx,
                                );
                            })),
                        )
                        .child(
                            btn(
                                "log-export",
                                pick("导出", "Export"),
                                Some(IconName::Download),
                                ButtonVariant::Default,
                                true,
                                total_filtered == 0,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.export_logs_flow(window, cx);
                                },
                            )),
                        )
                        .child(
                            btn(
                                "log-clear",
                                pick("清空", "Clear"),
                                Some(IconName::Trash),
                                ButtonVariant::Ghost,
                                true,
                                self.logs.is_empty(),
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.logs.clear();
                                this.log_new_count = 0;
                                cx.notify();
                            })),
                        ),
                ),
        );

        // Toolbar row 2: Level filter chips + Follow toggle
        page = page.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .children(levels.into_iter().map(|lvl| {
                            let active = self.log_level_filter == lvl;
                            let lv = lvl.to_string();
                            let active_color = match lvl {
                                "ERROR" => theme.danger,
                                "WARN" => theme.warn,
                                "INFO" => theme.brand,
                                _ => theme.text_2,
                            };
                            div()
                                .id(format!("log-lvl-{lvl}"))
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .bg(if active {
                                    active_color.opacity(0.16)
                                } else {
                                    rgba(0x00000000)
                                })
                                .border_1()
                                .border_color(if active {
                                    active_color.opacity(0.45)
                                } else {
                                    theme.border
                                })
                                .text_size(px(11.0))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(text_color(if active {
                                    active_color
                                } else {
                                    theme.text_3
                                }))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.log_level_filter = lv.clone();
                                    cx.notify();
                                }))
                                .child(lvl)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(text_color(theme.text_2))
                                .child(pick("自动跟随最新", "Auto-follow")),
                        )
                        .child(
                            switch_toggle("log-follow-switch", following, theme).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.log_follow = !this.log_follow;
                                    if this.log_follow {
                                        this.log_new_count = 0;
                                        this.log_scroll.scroll_to_bottom();
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        );

        // Dark Terminal Log Panel (matches Tauri's always-dark .logpanel)
        let mut terminal = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(460.0))
            .w_full()
            .rounded(px(12.0))
            .bg(theme.term_bg)
            .border_1()
            .border_color(theme.term_border)
            .overflow_hidden()
            .child(
                div()
                    .px(px(14.0))
                    .py(px(8.0))
                    .bg(theme.term_bg_deep)
                    .border_b_1()
                    .border_color(theme.term_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.5))
                    .text_color(text_color(theme.term_muted))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon(IconName::Terminal, 13.0, theme.term_muted))
                            .child(pick(
                                format!(
                                    "实时日志流 · 显示 {}/{} 行（缓冲 {} 行）",
                                    visible.len(),
                                    total_filtered,
                                    self.logs.len()
                                ),
                                format!(
                                    "Live log stream · showing {}/{} ({} buffered)",
                                    visible.len(),
                                    total_filtered,
                                    self.logs.len()
                                ),
                            )),
                    )
                    .child(
                        div()
                            .text_color(text_color(if following {
                                rgb(0x4ade80)
                            } else {
                                rgb(0xfbbf24)
                            }))
                            .child(if following {
                                pick("● 跟随中", "● Following")
                            } else {
                                pick("⏸ 已暂停跟随", "⏸ Paused")
                            }),
                    ),
            )
            .child(
                div()
                    .id("logs-scroll-body")
                    .track_scroll(&self.log_scroll)
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .when(visible.is_empty(), |this| {
                        this.child(
                            div()
                                .py(px(32.0))
                                .text_center()
                                .text_size(px(12.5))
                                .text_color(text_color(theme.term_muted))
                                .child(pick(
                                    "暂无匹配日志。若服务已启动，容器输出会实时出现在这里。",
                                    "No matching logs yet. Container output will stream here while services run.",
                                )),
                        )
                    })
                    .children(visible.iter().map(|line| {
                        let lvl_color = match line.level {
                            LogLevel::Info => rgb(0x93c5fd),
                            LogLevel::Warn => rgb(0xfbbf24),
                            LogLevel::Error => rgb(0xf87171),
                            LogLevel::Debug => rgb(0x64748b),
                        };
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .hover(|s| s.bg(rgba(0x94a3b814)))
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(px(8.0))
                            .text_size(px(11.5))
                            .child(
                                div()
                                    .w(px(60.0))
                                    .flex_none()
                                    .text_color(text_color(theme.term_muted))
                                    .child(line.time.clone()),
                            )
                            .child(
                                div()
                                    .w(px(44.0))
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_color(lvl_color))
                                    .child(line.level.label()),
                            )
                            .child(
                                div()
                                    .w(px(74.0))
                                    .flex_none()
                                    .text_color(text_color(rgb(0x94a3b8)))
                                    .truncate()
                                    .child(line.service.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_color(text_color(theme.term_text))
                                    .child(line.message.clone()),
                            )
                    })),
            );

        if !following || new_count > 0 {
            terminal = terminal.child(
                div()
                    .px(px(14.0))
                    .py(px(7.0))
                    .bg(theme.term_bg_deep)
                    .border_t_1()
                    .border_color(theme.term_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_color(theme.term_muted))
                            .child(if new_count > 0 {
                                pick(
                                    format!("暂停期间收到 {new_count} 条新日志"),
                                    format!("{new_count} new log line(s) while paused"),
                                )
                            } else {
                                pick("已暂停自动滚动", "Auto-scroll paused")
                            }),
                    )
                    .child(
                        div()
                            .id("log-jump-bottom")
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color(rgb(0x93c5fd)))
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.log_follow = true;
                                this.log_new_count = 0;
                                this.log_scroll.scroll_to_bottom();
                                cx.notify();
                            }))
                            .child(pick("跳到最新 ↓", "Jump to latest ↓")),
                    ),
            );
        }

        page = page.child(terminal);
        page.into_any_element()
    }
}
