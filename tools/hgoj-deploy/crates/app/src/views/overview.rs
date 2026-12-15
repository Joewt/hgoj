use super::super::*;
use crate::icons::{icon, IconName};
use crate::ui::{
    banner_box, btn, card, icon_btn, kv_tile, pill, plain_dot, section_head, stat_card_icon,
    status_dot, text_color, ButtonVariant, Theme, Tone,
};

use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight};

impl AppRoot {
    pub(super) fn render_overview(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let running = if is_server {
            self.status
                .as_ref()
                .map(|s| s.stack.running)
                .unwrap_or(false)
        } else {
            self.judge_running == Some(true)
        };
        let machines = self.total_machines_no_cx();
        let slots = self.total_slots_no_cx();
        let local_count = self.local_judges(cx).len();
        let local_slots = self.local_slots_no_cx();
        let remote_online = self.remote_online_count_no_cx();
        let remote_slots = self.remote_slots_no_cx();
        let remote_reg = self.remote_judges().len();

        let mut page = div().flex().flex_col().gap(px(16.0)).w_full();

        if is_server && running && machines == 0 {
            page = page.child(
                div()
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(theme.warn_soft)
                    .border_1()
                    .border_color(theme.warn.opacity(0.3))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.0))
                            .child(icon(IconName::Alert, 16.0, theme.warn))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(text_color(theme.text))
                                    .child(pick(
                                        "当前没有可用判题机，学生提交代码会一直排队。",
                                        "No judge workers available — student submissions will remain queued.",
                                    )),
                            ),
                    )
                    .child(
                        btn(
                            "ov-warn-add-judge",
                            pick("添加判题机", "Add Judge"),
                            Some(IconName::Plus),
                            ButtonVariant::Default,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_add_judge(JudgeLocation::Local, cx);
                        })),
                    ),
            );
        } else if !is_server && !running {
            page = page.child(banner_box(
                IconName::Info,
                pick(
                    "本机判题容器未运行。点击下方「启动判题」即可连接主控端开始判题。",
                    "Local judge container is not running. Click \"Start Judge\" below to connect to the master.",
                ),
                Tone::Warn,
                theme,
            ));
        }

        page = page.child(self.render_hero_card(theme, cx));

        // 4 Stat cards
        if is_server {
            page = page.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .w_full()
                    .child(stat_card_icon(
                        IconName::Server,
                        pick("判题机", "Judges"),
                        machines.to_string(),
                        pick("台", ""),
                        pick(
                            format!("本机 {local_count} · 远程 {remote_online}"),
                            format!("Local {local_count} · Remote {remote_online}"),
                        ),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Judge,
                        pick("判题位", "Judge Slots"),
                        slots.to_string(),
                        pick("位", ""),
                        pick(
                            format!("本机 {local_slots} · 远程 {remote_slots}"),
                            format!("Local {local_slots} · Remote {remote_slots}"),
                        ),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Cpu,
                        pick("本机判题", "Local Judges"),
                        local_count.to_string(),
                        pick("台", ""),
                        pick("本机判题容器", "Local judge containers"),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Globe,
                        pick("远程在线", "Remote Online"),
                        remote_online.to_string(),
                        pick("台", ""),
                        pick(
                            format!("已登记 {remote_reg} 台"),
                            format!("{remote_reg} registered"),
                        ),
                        theme,
                    )),
            );
        } else {
            let instances = self.config.as_ref().map(|c| c.judge.instances).unwrap_or(1);
            let conc = self
                .config
                .as_ref()
                .map(|c| c.judge.concurrency)
                .unwrap_or(4);
            let est_mem = format!("{:.1}", (instances as f32 * conc as f32) * 0.5 + 1.0);
            page = page.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .w_full()
                    .child(stat_card_icon(
                        IconName::Judge,
                        pick("判题位", "Judge Slots"),
                        slots.to_string(),
                        pick("位", ""),
                        pick("并发判题能力", "Concurrent judge slots"),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Server,
                        pick("实例数", "Instances"),
                        instances.to_string(),
                        pick("个", ""),
                        pick("本机容器实例", "Local worker containers"),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Scale,
                        pick("单机并发", "Concurrency"),
                        conc.to_string(),
                        pick("核", ""),
                        pick("每实例并发数", "Jobs per container"),
                        theme,
                    ))
                    .child(stat_card_icon(
                        IconName::Memory,
                        pick("预计内存", "Est. Memory"),
                        est_mem,
                        "GB",
                        pick("建议预留充足内存", "Recommended memory headroom"),
                        theme,
                    )),
            );
        }

        // Action row
        let mut action_left = div().flex().flex_row().items_center().gap(px(8.0));
        if is_server {
            if running {
                action_left = action_left
                    .child(
                        btn(
                            "ov-stop",
                            pick("停止服务", "Stop Service"),
                            Some(IconName::Stop),
                            ButtonVariant::GhostDanger,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.stop_server_flow(window, cx);
                        })),
                    )
                    .child(
                        btn(
                            "ov-restart",
                            pick("重启", "Restart"),
                            Some(IconName::Rotate),
                            ButtonVariant::Default,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.restart_server_flow(window, cx);
                        })),
                    )
                    .child(
                        btn(
                            "ov-backup",
                            pick("立即备份", "Backup Now"),
                            Some(IconName::Save),
                            ButtonVariant::Default,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.backup_now_flow(cx))),
                    );
            } else {
                action_left = action_left.child(
                    btn(
                        "ov-start",
                        pick("启动服务", "Start Service"),
                        Some(IconName::Play),
                        ButtonVariant::Primary,
                        false,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.start_server_flow(cx))),
                );
            }
            action_left = action_left.child(
                btn(
                    "ov-add-judge",
                    pick("添加判题机", "Add Judge"),
                    Some(IconName::Plus),
                    ButtonVariant::Default,
                    false,
                    false,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_add_judge(JudgeLocation::Remote, cx);
                })),
            );
        } else {
            if running {
                action_left = action_left
                    .child(
                        btn(
                            "ov-j-stop",
                            pick("停止判题", "Stop Judge"),
                            Some(IconName::Stop),
                            ButtonVariant::GhostDanger,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.stop_judge_flow(window, cx);
                        })),
                    )
                    .child(
                        btn(
                            "ov-j-restart",
                            pick("重启连接", "Restart"),
                            Some(IconName::Rotate),
                            ButtonVariant::Default,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.start_judge_flow(cx))),
                    );
            } else {
                action_left = action_left.child(
                    btn(
                        "ov-j-start",
                        pick("启动判题", "Start Judge"),
                        Some(IconName::Play),
                        ButtonVariant::Primary,
                        false,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.start_judge_flow(cx))),
                );
            }
            action_left = action_left.child(
                btn(
                    "ov-j-config",
                    pick("配置接入", "Configure"),
                    Some(IconName::Sliders),
                    ButtonVariant::Default,
                    false,
                    false,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_add_judge(JudgeLocation::Local, cx);
                })),
            );
        }

        let mut action_row = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(action_left);
        if is_server {
            let last_bk = self
                .backups
                .first()
                .map(|b| format!("{} ({})", b.created_at, format_bytes(b.size)))
                .unwrap_or_else(|| pick("暂无备份", "No backups yet"));
            action_row = action_row.child(
                div()
                    .text_size(px(12.0))
                    .text_color(text_color(theme.text_3))
                    .child(pick(
                        format!("上次备份：{last_bk}"),
                        format!("Last backup: {last_bk}"),
                    )),
            );
        }
        page = page.child(action_row);

        // Service status strip (Server) OR Connection info (Judge)
        if is_server {
            page = page.child(self.render_service_strip(theme, cx));
        } else {
            let cfg = self.config.as_ref();
            page = page.child(
                card(theme)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(section_head(
                                Some(IconName::Judge),
                                pick("接入信息", "Connection Info"),
                                theme,
                            ))
                            .child(
                                btn(
                                    "ov-goto-judges",
                                    pick("管理判题机", "Manage Judge"),
                                    Some(IconName::Arrow),
                                    ButtonVariant::Ghost,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.set_view(ViewId::Judges, cx);
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(10.0))
                            .child(kv_tile(
                                pick("主控端地址", "Master URL"),
                                self.server_url(),
                                theme,
                            ))
                            .child(kv_tile(
                                pick("判题机名称", "Judge Name"),
                                cfg.map(|c| c.judge.name.clone()).unwrap_or_default(),
                                theme,
                            ))
                            .child(kv_tile(
                                pick("镜像版本", "Image Tag"),
                                cfg.map(|c| c.image_tag.clone()).unwrap_or_default(),
                                theme,
                            )),
                    ),
            );
        }

        // Recent events card
        page = page.child(
            card(theme)
                .child(section_head(
                    Some(IconName::Clock),
                    pick("最近事件", "Recent Events"),
                    theme,
                ))
                .when(self.events.is_empty(), |this| {
                    this.child(
                        div()
                            .py(px(8.0))
                            .text_size(px(12.5))
                            .text_color(text_color(theme.text_3))
                            .child(pick("暂无事件记录", "No events yet")),
                    )
                })
                .children(self.events.iter().enumerate().map(|(i, ev)| {
                    let mut row = div()
                        .py(px(8.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(46.0))
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(text_color(theme.text_3))
                                .child(ev.time.clone()),
                        )
                        .child(plain_dot(theme.tone(ev.tone), 6.5))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(12.5))
                                .text_color(text_color(theme.text))
                                .child(ev.text.clone()),
                        );
                    if i > 0 {
                        row = row.border_t_1().border_color(theme.border);
                    }
                    row
                })),
        );

        // Dismissible initial password tip (Server only)
        if is_server && !self.tip_dismissed {
            page = page.child(
                div()
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(theme.brand_soft)
                    .border_1()
                    .border_color(theme.brand.opacity(0.25))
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
                            .gap(px(8.0))
                            .child(icon(IconName::Info, 15.0, theme.brand))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(text_color(theme.text))
                                    .child(pick(
                                        "安全提示：首次登录 HGOJ 比赛后台后，建议及时修改初始管理员密码并创建一次赛前备份。",
                                        "Tip: After first login to HGOJ admin, change the initial password and create a pre-contest backup.",
                                    )),
                            ),
                    )
                    .child(
                        icon_btn("ov-dismiss-tip", IconName::X, false, theme)
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_tip(cx))),
                    ),
            );
        }

        page.into_any_element()
    }

    fn render_hero_card(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let (label, desc, tone) = self.status_meta();
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let running = if is_server {
            self.status
                .as_ref()
                .map(|s| s.stack.running)
                .unwrap_or(false)
        } else {
            self.judge_running == Some(true)
        };
        let url = self.server_url();
        let lan = self.lan_url();
        let display_url = if is_server && !lan.is_empty() {
            lan
        } else {
            url.clone()
        };

        let tint_bg = match tone {
            Tone::Ok => theme.brand_soft,
            Tone::Warn => theme.warn_soft,
            Tone::Danger => theme.danger_soft,
            _ => theme.subtle,
        };

        let mut url_bar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0));
        if !display_url.is_empty() {
            let copy_target = display_url.clone();
            url_bar = url_bar
                .child(
                    div()
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.subtle)
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .text_color(text_color(theme.text))
                        .child(display_url),
                )
                .child(
                    btn(
                        "hero-copy-url",
                        pick("复制", "Copy"),
                        Some(IconName::Copy),
                        ButtonVariant::Default,
                        true,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text(
                            copy_target.clone(),
                            pick("地址已复制", "Address copied"),
                            cx,
                        );
                    })),
                );
            if is_server && running {
                url_bar = url_bar.child(
                    btn(
                        "hero-open-site",
                        pick("打开比赛系统", "Open Site"),
                        Some(IconName::External),
                        ButtonVariant::Primary,
                        true,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_contest_site(cx))),
                );
            } else if !is_server {
                url_bar = url_bar
                    .child(
                        btn(
                            "hero-j-reconnect",
                            pick("重新连接", "Reconnect"),
                            Some(IconName::Refresh),
                            ButtonVariant::Primary,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.start_judge_flow(cx))),
                    )
                    .child(
                        btn(
                            "hero-j-logs",
                            pick("查看日志", "Logs"),
                            Some(IconName::Terminal),
                            ButtonVariant::Default,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewId::Logs, cx))),
                    );
            }
        }

        let mut right = div().flex().flex_col().items_end().gap(px(8.0));
        if running {
            let uptime = if is_server {
                format_uptime(self.uptime_seconds())
            } else {
                format_uptime(self.judge_elapsed_seconds())
            };
            right = right.child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(text_color(theme.text_3))
                            .child(pick("已运行", "Uptime")),
                    )
                    .child(
                        div()
                            .text_size(px(21.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_color(theme.text))
                            .child(uptime),
                    ),
            );
        }
        right = right.child(pill(
            if is_server {
                if running {
                    pick("比赛可访问", "Contest accessible")
                } else {
                    pick("学生无法访问", "Students cannot access")
                }
            } else {
                pick(
                    format!("{} 判题位", self.total_slots_no_cx()),
                    format!("{} slots", self.total_slots_no_cx()),
                )
            },
            if running { tone } else { Tone::Neutral },
            false,
            theme,
        ));

        div()
            .w_full()
            .rounded(px(14.0))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .child(div().w_full().h(px(3.0)).bg(theme.tone(tone)))
            .child(
                div()
                    .p(px(20.0))
                    .bg(tint_bg.opacity(0.45))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(status_dot(tone, true, theme))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(text_color(theme.text))
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(text_color(theme.text_2))
                                            .child(desc),
                                    ),
                            )
                            .child(url_bar),
                    )
                    .child(right),
            )
    }

    fn render_service_strip(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let services = self
            .status
            .as_ref()
            .map(|s| s.stack.services.clone())
            .unwrap_or_default();
        let local_count = self.local_judges(cx).len();
        let remote_online = self.remote_online_count_no_cx();
        let hover_bg = theme.hover;

        let mut chips = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0));

        if services.is_empty() {
            for svc_id in ["web", "api", "postgres", "redis", "rustfs"] {
                chips = chips.child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(theme.subtle)
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(12.0))
                        .child(plain_dot(theme.text_3, 7.0))
                        .child(Self::service_label(svc_id))
                        .child(
                            div()
                                .text_color(text_color(theme.text_3))
                                .child(pick("已停止", "Stopped")),
                        ),
                );
            }
        } else {
            for (idx, svc) in services.iter().enumerate() {
                let tone = Self::state_tone(&svc.state);
                let svc_filter = svc.service.clone();
                chips = chips.child(
                    div()
                        .id(("ov-svc-chip", idx))
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(theme.subtle)
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.log_service_filter = svc_filter.clone();
                            this.set_view(ViewId::Logs, cx);
                        }))
                        .child(plain_dot(theme.tone(tone), 7.0))
                        .child(
                            div()
                                .text_color(text_color(theme.text))
                                .child(Self::service_label(&svc.service)),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(text_color(theme.text_2))
                                .child(Self::state_label(&svc.state)),
                        ),
                );
            }
        }

        chips = chips
            .child(div().w(px(1.0)).h(px(18.0)).bg(theme.border))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(theme.subtle)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .child(plain_dot(
                        if local_count > 0 {
                            theme.ok
                        } else {
                            theme.text_3
                        },
                        7.0,
                    ))
                    .child(pick(
                        format!("本机判题 {local_count} 台"),
                        format!("Local {local_count}"),
                    )),
            )
            .child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(theme.subtle)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .child(plain_dot(
                        if remote_online > 0 {
                            theme.ok
                        } else {
                            theme.text_3
                        },
                        7.0,
                    ))
                    .child(pick(
                        format!("远程判题 {remote_online} 台"),
                        format!("Remote {remote_online}"),
                    )),
            )
            .child(
                btn(
                    "ov-manage-judges",
                    pick("管理判题机", "Manage Judges"),
                    None,
                    ButtonVariant::Default,
                    true,
                    false,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewId::Judges, cx))),
            );

        card(theme)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_head(
                        Some(IconName::Server),
                        pick("服务状态", "Service Status"),
                        theme,
                    ))
                    .child(
                        div()
                            .id("ov-view-all-svc")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(12.0))
                            .text_color(text_color(theme.brand))
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set_view(ViewId::Services, cx)),
                            )
                            .child(pick("查看全部", "View All"))
                            .child(icon(IconName::Arrow, 13.0, theme.brand)),
                    ),
            )
            .child(chips)
    }
}
