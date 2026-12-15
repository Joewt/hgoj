use super::super::*;
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, banner_box, btn, card, kv_tile, pill, section_head, stat_card_icon, status_dot,
    text_color, ButtonVariant, Theme, Tone,
};

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Window};

impl AppRoot {
    pub(super) fn render_judges(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        if is_server {
            self.render_server_judges(theme, cx)
        } else {
            self.render_judge_role_view(theme, window, cx)
        }
    }

    fn render_server_judges(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let local_judges = self.local_judges(cx);
        let remote_judges = self.remote_judges();
        let online_nodes = self.online_nodes(cx);
        let local_slots = self.local_slots_no_cx();
        let remote_slots = self.remote_slots_no_cx();
        let total_slots = local_slots + remote_slots;
        let remote_online = self.remote_online_count_no_cx();
        let admin_logged_in = self
            .status
            .as_ref()
            .map(|s| s.admin_logged_in)
            .unwrap_or(false);
        let running = self
            .status
            .as_ref()
            .map(|s| s.stack.running)
            .unwrap_or(false);
        let server_ver = self
            .config
            .as_ref()
            .map(|c| c.image_tag.clone())
            .unwrap_or_default();
        let hover_bg = theme.hover;

        let mut page = div().flex().flex_col().gap(px(16.0)).w_full();

        // Top toolbar
        page = page.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(text_color(theme.text_2))
                        .child(pick(
                            "判题机可以分布在多台电脑上；主控端只负责调度与下发任务。",
                            "Judges can run on multiple machines; the master only dispatches jobs.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(
                            btn(
                                "judges-add",
                                pick("添加判题机", "Add Judge"),
                                Some(IconName::Plus),
                                ButtonVariant::Primary,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_add_judge(JudgeLocation::Remote, cx);
                            })),
                        )
                        .child(
                            btn(
                                "judges-refresh",
                                pick("刷新", "Refresh"),
                                Some(IconName::Refresh),
                                ButtonVariant::Default,
                                false,
                                self.admin_overview_loading,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_status(false, cx);
                                this.load_admin_overview(false, cx);
                            })),
                        ),
                ),
        );

        // 3 Stat cards
        page = page.child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .w_full()
                .child(stat_card_icon(
                    IconName::Judge,
                    pick("在线判题位", "Online Slots"),
                    total_slots.to_string(),
                    pick("位", ""),
                    pick(
                        format!("本机 {local_slots} + 远程 {remote_slots}"),
                        format!("Local {local_slots} + Remote {remote_slots}"),
                    ),
                    theme,
                ))
                .child(stat_card_icon(
                    IconName::Server,
                    pick("本机判题", "Local Judges"),
                    local_judges.len().to_string(),
                    pick("台", ""),
                    pick(
                        format!("共 {local_slots} 判题位"),
                        format!("{local_slots} slots"),
                    ),
                    theme,
                ))
                .child(stat_card_icon(
                    IconName::Globe,
                    pick("远程判题", "Remote Judges"),
                    remote_online.to_string(),
                    pick("台在线", "online"),
                    pick(
                        format!("已登记 {} 台 · {remote_slots} 判题位", remote_judges.len()),
                        format!("{} registered · {remote_slots} slots", remote_judges.len()),
                    ),
                    theme,
                )),
        );

        // Local Judges panel
        let mut local_card = card(theme).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_head(
                    Some(IconName::Cpu),
                    pick("本机判题", "Local Judges"),
                    theme,
                ))
                .child(
                    btn(
                        "judges-add-local",
                        pick("添加本机判题", "Add Local"),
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

        if local_judges.is_empty() {
            local_card = local_card.child(
                div()
                    .py(px(12.0))
                    .text_center()
                    .text_size(px(12.5))
                    .text_color(text_color(theme.text_3))
                    .child(pick(
                        "本机未配置判题容器（仅做主控端调度）。",
                        "No local judge containers configured (master-only mode).",
                    )),
            );
        } else {
            let mut list = div()
                .flex()
                .flex_col()
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden();
            for (idx, judge) in local_judges.into_iter().enumerate() {
                let tone = Self::state_tone(&judge.status);
                let jid_restart = judge.id.clone();
                let jname_restart = judge.name.clone();
                let jid_logs = judge.id.clone();
                let jid_remove = judge.id.clone();
                let jname_remove = judge.name.clone();
                let mut row = div()
                    .px(px(14.0))
                    .py(px(11.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .hover(move |s| s.bg(hover_bg))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .w(px(32.0))
                                    .h(px(32.0))
                                    .flex_none()
                                    .rounded(px(8.0))
                                    .bg(theme.subtle)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(IconName::Judge, 15.0, theme.brand)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .child(judge.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(text_color(theme.text_3))
                                            .child(pick(
                                                format!(
                                                    "本机 · {} 并发 · {}",
                                                    judge.concurrency, judge.version
                                                ),
                                                format!(
                                                    "Local · {} jobs · {}",
                                                    judge.concurrency, judge.version
                                                ),
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_dot(tone, false, theme))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .child(Self::state_label(&judge.status)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                btn(
                                    ("j-lj-restart", idx),
                                    pick("重启", "Restart"),
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    !running,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        if running {
                                            this.restart_service_flow(
                                                jid_restart.clone(),
                                                jname_restart.clone(),
                                                window,
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    ("j-lj-logs", idx),
                                    pick("日志", "Logs"),
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.log_service_filter = jid_logs.clone();
                                        this.set_view(ViewId::Logs, cx);
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    ("j-lj-remove", idx),
                                    pick("移除", "Remove"),
                                    None,
                                    ButtonVariant::GhostDanger,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.remove_local_judge_flow(
                                            jid_remove.clone(),
                                            jname_remove.clone(),
                                            window,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    );
                if idx > 0 {
                    row = row.border_t_1().border_color(theme.border);
                }
                list = list.child(row);
            }
            local_card = local_card.child(list);
        }
        local_card = local_card.child(
            div()
                .text_size(px(11.0))
                .text_color(text_color(theme.text_3))
                .child(pick(
                    "每台本机判题约占 2 GB 内存；若本机仅做调度，可移除全部本机判题并只接入远程判题机。",
                    "Each local judge uses ~2 GB RAM; remove all local judges to run in master-only mode.",
                )),
        );
        page = page.child(local_card);

        // Registered Remote Judges panel
        let mut reg_card = card(theme).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_head(
                    Some(IconName::Server),
                    pick("已登记的远程判题机", "Registered Remote Judges"),
                    theme,
                ))
                .child(
                    btn(
                        "judges-add-remote",
                        pick("登记远程判题机", "Add Remote"),
                        Some(IconName::Plus),
                        ButtonVariant::Default,
                        true,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_add_judge(JudgeLocation::Remote, cx);
                    })),
                ),
        );

        if remote_judges.is_empty() {
            reg_card = reg_card.child(
                div()
                    .py(px(12.0))
                    .text_center()
                    .text_size(px(12.5))
                    .text_color(text_color(theme.text_3))
                    .child(pick(
                        "尚未登记远程判题机。点击「添加判题机」生成接入令牌后，在另一台电脑选择「判题机」角色填入即可。",
                        "No remote judges registered yet. Click \"Add Judge\" to create credentials for another machine.",
                    )),
            );
        } else {
            let mut list = div()
                .flex()
                .flex_col()
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden();
            for (idx, remote) in remote_judges.into_iter().enumerate() {
                let tone = Self::remote_status_tone(&remote.status);
                let mismatch = !remote.version.is_empty()
                    && !server_ver.is_empty()
                    && !versions_equal(&remote.version, &server_ver);
                let r_detail = remote.clone();
                let r_remove = remote.clone();
                let mut row = div()
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .hover(move |s| s.bg(hover_bg))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(remote.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_color(theme.text_3))
                                    .truncate()
                                    .child(format!(
                                        "{} · {} 并发",
                                        if remote.host.is_empty() {
                                            "pending"
                                        } else {
                                            &remote.host
                                        },
                                        remote.concurrency
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_dot(tone, false, theme))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .child(Self::remote_status_label(&remote.status)),
                            ),
                    )
                    .when(mismatch, |this| {
                        this.child(badge(
                            pick("版本不一致", "Version mismatch"),
                            Tone::Warn,
                            theme,
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                btn(
                                    ("j-rem-detail", idx),
                                    pick("详情", "Details"),
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.remote_detail = Some(r_detail.clone());
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    ("j-rem-remove", idx),
                                    pick("移除", "Remove"),
                                    None,
                                    ButtonVariant::GhostDanger,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.remove_remote_judge_flow(r_remove.clone(), window, cx);
                                    },
                                )),
                            ),
                    );
                if idx > 0 {
                    row = row.border_t_1().border_color(theme.border);
                }
                list = list.child(row);
            }
            reg_card = reg_card.child(list);
        }
        page = page.child(reg_card);

        // Live Online Nodes from HGOJ Admin API
        let mut online_card = card(theme).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(section_head(
                            Some(IconName::Globe),
                            pick(
                                "实时在线节点（HGOJ admin API）",
                                "Live Online Nodes (admin API)",
                            ),
                            theme,
                        ))
                        .child(pill(
                            pick(
                                format!(
                                    "{} 在线",
                                    online_nodes.iter().filter(|n| n.status == "online").count()
                                ),
                                format!(
                                    "{} online",
                                    online_nodes.iter().filter(|n| n.status == "online").count()
                                ),
                            ),
                            Tone::Ok,
                            false,
                            theme,
                        )),
                )
                .child(
                    btn(
                        "judges-manage-tokens",
                        pick("令牌管理", "Manage Tokens"),
                        Some(IconName::Key),
                        ButtonVariant::Default,
                        true,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewId::Settings, cx))),
                ),
        );

        if !admin_logged_in {
            online_card = online_card.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme.brand_soft)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(text_color(theme.text))
                            .child(pick(
                                "登录后可实时查看全部已连接远程判题节点的心跳、负载并支持强制断开。",
                                "Log in as admin to inspect live node heartbeats, load, and disconnect misbehaving nodes.",
                            )),
                    )
                    .child(
                        btn(
                            "judges-goto-login",
                            pick("前往登录", "Log In"),
                            Some(IconName::Arrow),
                            ButtonVariant::Primary,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewId::Settings, cx))),
                    ),
            );
        } else {
            if !self.admin_overview_error.is_empty() {
                online_card = online_card.child(banner_box(
                    IconName::Alert,
                    self.admin_overview_error.clone(),
                    Tone::Warn,
                    theme,
                ));
            }
            let mismatch_count = online_nodes
                .iter()
                .filter(|n| {
                    !n.version.is_empty()
                        && !server_ver.is_empty()
                        && !versions_equal(&n.version, &server_ver)
                })
                .count();
            if mismatch_count > 0 {
                online_card = online_card.child(banner_box(
                    IconName::Alert,
                    pick(
                        format!("有 {mismatch_count} 台在线判题节点版本与主控端（{server_ver}）不一致。"),
                        format!("{mismatch_count} online judge node(s) do not match master version ({server_ver})."),
                    ),
                    Tone::Warn,
                    theme,
                ));
            }
            if online_nodes.is_empty() {
                online_card = online_card.child(
                    div()
                        .py(px(12.0))
                        .text_center()
                        .text_size(px(12.5))
                        .text_color(text_color(theme.text_3))
                        .child(pick("暂无远程在线节点", "No remote online nodes")),
                );
            } else {
                let mut tbl = div()
                    .flex()
                    .flex_col()
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(
                        div()
                            .px(px(14.0))
                            .py(px(8.0))
                            .bg(theme.subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color(theme.text_3))
                            .child(div().flex_1().child(pick("节点名称", "Node")))
                            .child(div().w(px(82.0)).child(pick("状态", "Status")))
                            .child(div().w(px(76.0)).child(pick("负载", "Load")))
                            .child(div().w(px(96.0)).child(pick("版本", "Version")))
                            .child(div().w(px(90.0)).child(pick("最后心跳", "Heartbeat")))
                            .child(div().w(px(72.0)).text_right().child(pick("操作", "Action"))),
                    );
                for (idx, node) in online_nodes.into_iter().enumerate() {
                    let tone = Self::node_status_tone(&node.status);
                    let mismatch = !node.version.is_empty()
                        && !server_ver.is_empty()
                        && !versions_equal(&node.version, &server_ver);
                    let nid = node.node_id.clone();
                    let label = if node.display_name.is_empty() {
                        node.node_id.clone()
                    } else {
                        node.display_name.clone()
                    };
                    let is_online = node.status == "online";
                    tbl =
                        tbl.child(
                            div()
                                .px(px(14.0))
                                .py(px(10.0))
                                .border_t_1()
                                .border_color(theme.border)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(10.0))
                                .hover(move |s| s.bg(hover_bg))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .truncate()
                                                .child(label.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(text_color(theme.text_3))
                                                .truncate()
                                                .child(node.node_id.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(82.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(status_dot(tone, false, theme))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .child(Self::node_status_label(&node.status)),
                                        ),
                                )
                                .child(div().w(px(76.0)).text_size(px(12.0)).child(format!(
                                    "{}/{}",
                                    node.active_jobs, node.max_concurrency
                                )))
                                .child(
                                    div()
                                        .w(px(96.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(div().text_size(px(12.0)).truncate().child(
                                            if node.version.is_empty() {
                                                "—".into()
                                            } else {
                                                node.version.clone()
                                            },
                                        ))
                                        .when(mismatch, |this| {
                                            this.child(badge(
                                                pick("不一致", "Mismatch"),
                                                Tone::Warn,
                                                theme,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .w(px(90.0))
                                        .text_size(px(11.5))
                                        .text_color(text_color(theme.text_2))
                                        .child(format_relative(node.last_heartbeat_at.as_deref())),
                                )
                                .child(
                                    div().w(px(72.0)).flex().justify_end().child(
                                        btn(
                                            ("j-node-disc", idx),
                                            pick("断开", "Kick"),
                                            None,
                                            ButtonVariant::GhostDanger,
                                            true,
                                            !is_online,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if is_online {
                                                    this.disconnect_node_flow(
                                                        nid.clone(),
                                                        label.clone(),
                                                        cx,
                                                    );
                                                }
                                            }),
                                        ),
                                    ),
                                ),
                        );
                }
                online_card = online_card.child(tbl);
            }
        }
        page = page.child(online_card);
        page.into_any_element()
    }

    fn render_judge_role_view(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let running = self.judge_running == Some(true);
        let (st_label, _, st_tone) = self.status_meta();
        let inst = self.judge_instances;
        let conc = self.judge_concurrency;
        let total_slots = inst as u32 * conc as u32;

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .child(
                card(theme).child(
                    div()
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
                                .gap(px(10.0))
                                .child(status_dot(st_tone, true, theme))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(pick("本机判题容器", "Local Judge Worker")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(text_color(theme.text_2))
                                                .child(format!(
                                                    "{st_label} · {} · {total_slots} {}",
                                                    self.server_url(),
                                                    pick("判题位", "slots")
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(8.0))
                                .child(
                                    btn(
                                        "jr-start",
                                        if running {
                                            pick("重新连接", "Reconnect")
                                        } else {
                                            pick("启动判题", "Start Judge")
                                        },
                                        Some(IconName::Play),
                                        ButtonVariant::Primary,
                                        false,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.start_judge_flow(cx);
                                        },
                                    )),
                                )
                                .when(running, |this| {
                                    this.child(
                                        btn(
                                            "jr-stop",
                                            pick("停止", "Stop"),
                                            Some(IconName::Stop),
                                            ButtonVariant::GhostDanger,
                                            false,
                                            false,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, window, cx| {
                                                this.stop_judge_flow(window, cx);
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    btn(
                                        "jr-logs",
                                        pick("日志", "Logs"),
                                        Some(IconName::Terminal),
                                        ButtonVariant::Default,
                                        false,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.set_view(ViewId::Logs, cx);
                                        },
                                    )),
                                ),
                        ),
                ),
            )
            .child(
                card(theme)
                    .child(section_head(
                        Some(IconName::Sliders),
                        pick("接入配置", "Connection Configuration"),
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(self.field_col(
                                pick("主控端地址", "Master Server URL"),
                                self.input_box(
                                    &self.inputs.judge_server_url,
                                    None,
                                    theme,
                                    window,
                                    cx,
                                ),
                                theme,
                            ))
                            .child(self.field_col(
                                pick("判题机名称", "Judge Name"),
                                self.input_box(&self.inputs.judge_name, None, theme, window, cx),
                                theme,
                            )),
                    )
                    .child(
                        div()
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
                                    .gap(px(18.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(text_color(theme.text_2))
                                                    .child(pick("实例数", "Instances")),
                                            )
                                            .child(
                                                btn(
                                                    "jr-inst-dec",
                                                    "−",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    inst <= 1,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.judge_instances > 1 {
                                                        this.judge_instances -= 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .w(px(24.0))
                                                    .text_center()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(inst.to_string()),
                                            )
                                            .child(
                                                btn(
                                                    "jr-inst-inc",
                                                    "+",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    inst >= 4,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.judge_instances < 4 {
                                                        this.judge_instances += 1;
                                                        cx.notify();
                                                    }
                                                })),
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
                                                    .text_size(px(12.0))
                                                    .text_color(text_color(theme.text_2))
                                                    .child(pick("单机并发", "Concurrency")),
                                            )
                                            .child(
                                                btn(
                                                    "jr-conc-dec",
                                                    "−",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    conc <= 1,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.judge_concurrency > 1 {
                                                        this.judge_concurrency -= 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .w(px(24.0))
                                                    .text_center()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(conc.to_string()),
                                            )
                                            .child(
                                                btn(
                                                    "jr-conc-inc",
                                                    "+",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    conc >= 8,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.judge_concurrency < 8 {
                                                        this.judge_concurrency += 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            ),
                                    )
                                    .child(pill(
                                        pick(
                                            format!("总计 {total_slots} 判题位"),
                                            format!("{total_slots} total slots"),
                                        ),
                                        Tone::Info,
                                        false,
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(
                                        btn(
                                            "jr-update-token",
                                            pick("更换令牌", "Update Token"),
                                            Some(IconName::Key),
                                            ButtonVariant::Default,
                                            false,
                                            false,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.open_add_judge(JudgeLocation::Local, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        btn(
                                            "jr-save-reconnect",
                                            pick("保存并重连", "Save & Reconnect"),
                                            Some(IconName::Save),
                                            ButtonVariant::Primary,
                                            false,
                                            false,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.save_judge_role_config(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    ),
            )
            .child(
                card(theme)
                    .child(section_head(
                        Some(IconName::Cpu),
                        pick("本机资源与版本", "Local Resources & Version"),
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(10.0))
                            .child(kv_tile(
                                pick("镜像版本", "Image Tag"),
                                self.config
                                    .as_ref()
                                    .map(|c| c.image_tag.clone())
                                    .unwrap_or_default(),
                                theme,
                            ))
                            .child(kv_tile(
                                pick("镜像平台", "Platform"),
                                self.config
                                    .as_ref()
                                    .and_then(|c| c.image_platform.clone())
                                    .unwrap_or_else(|| pick("自动", "Auto")),
                                theme,
                            ))
                            .child(kv_tile(
                                pick("数据目录", "Data Dir"),
                                self.config
                                    .as_ref()
                                    .map(|c| c.data_dir.clone())
                                    .unwrap_or_default(),
                                theme,
                            )),
                    ),
            )
            .into_any_element()
    }
}
