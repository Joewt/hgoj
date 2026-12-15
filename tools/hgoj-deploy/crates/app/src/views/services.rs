use super::super::*;
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, banner_box, btn, card, pill, section_head, status_dot, text_color, ButtonVariant, Theme,
    Tone,
};

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight};
use hgoj_deploy_core::ServiceStatus;

impl AppRoot {
    pub(super) fn render_services(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let docker_ok = self
            .status
            .as_ref()
            .map(|s| s.docker.daemon_running)
            .unwrap_or(true);
        let running = self
            .status
            .as_ref()
            .map(|s| s.stack.running)
            .unwrap_or(false);
        let all_services: Vec<ServiceStatus> = self
            .status
            .as_ref()
            .map(|s| s.stack.services.clone())
            .unwrap_or_default();
        let core_services: Vec<ServiceStatus> = all_services
            .iter()
            .filter(|s| !s.service.starts_with("judge"))
            .cloned()
            .collect();
        let local_judges = self.local_judges(cx);
        let local_slots = self.local_slots_no_cx();
        let total_count = core_services.len().max(5) + local_judges.len();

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
                            format!(
                                "共 {total_count} 个服务（含 {} 台本机判题容器）",
                                local_judges.len()
                            ),
                            format!(
                                "{total_count} services total ({} local judge containers)",
                                local_judges.len()
                            ),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .when(!running, |this| {
                            this.child(
                                btn(
                                    "svc-start-all",
                                    pick("启动全部", "Start All"),
                                    Some(IconName::Play),
                                    ButtonVariant::Primary,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.start_server_flow(cx))),
                            )
                        })
                        .when(running, |this| {
                            this.child(
                                btn(
                                    "svc-restart-all",
                                    pick("全部重启", "Restart All"),
                                    Some(IconName::Rotate),
                                    ButtonVariant::Default,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.restart_server_flow(window, cx);
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    "svc-stop-all",
                                    pick("全部停止", "Stop All"),
                                    Some(IconName::Stop),
                                    ButtonVariant::GhostDanger,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.stop_server_flow(window, cx);
                                    },
                                )),
                            )
                        })
                        .child(
                            btn(
                                "svc-refresh",
                                pick("刷新", "Refresh"),
                                Some(IconName::Refresh),
                                ButtonVariant::Default,
                                false,
                                self.status_refreshing,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.status_refreshing {
                                    this.refresh_status(false, cx);
                                }
                            })),
                        ),
                ),
        );

        if !docker_ok {
            page = page.child(banner_box(
                IconName::Alert,
                pick(
                    "Docker 守护进程未运行，请先启动 Docker Desktop / OrbStack。",
                    "Docker daemon is not running. Start Docker Desktop or OrbStack first.",
                ),
                Tone::Danger,
                theme,
            ));
        }

        // Core services table
        let mut core_table = div()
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
                    .gap(px(12.0))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(text_color(theme.text_3))
                    .child(div().w(px(210.0)).child(pick("服务", "Service")))
                    .child(div().w(px(100.0)).child(pick("状态", "State")))
                    .child(div().w(px(84.0)).child(pick("健康", "Health")))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(pick("镜像 / 端口", "Image / Ports")),
                    )
                    .child(
                        div()
                            .w(px(210.0))
                            .text_right()
                            .child(pick("操作", "Actions")),
                    ),
            );

        let rows_to_show: Vec<ServiceStatus> = if core_services.is_empty() {
            ["web", "api", "postgres", "redis", "rustfs"]
                .into_iter()
                .map(|id| ServiceStatus {
                    service: id.into(),
                    state: "stopped".into(),
                    health: String::new(),
                    ports: String::new(),
                    image: String::new(),
                })
                .collect()
        } else {
            core_services
        };

        let hover_bg = theme.hover;
        for (idx, svc) in rows_to_show.into_iter().enumerate() {
            let tone = Self::state_tone(&svc.state);
            let h_tone = Self::health_tone(&svc.health);
            let svc_id_restart = svc.service.clone();
            let svc_name_restart = Self::service_label(&svc.service);
            let svc_id_logs = svc.service.clone();
            let svc_id_env = svc.service.clone();
            let env_override_count = self
                .config
                .as_ref()
                .and_then(|c| c.env_overrides.get(&svc.service))
                .map(|m| m.len())
                .unwrap_or(0);
            let detail_line = if !svc.image.is_empty() && !svc.ports.is_empty() {
                format!("{} · {}", svc.image, svc.ports)
            } else if !svc.image.is_empty() {
                svc.image.clone()
            } else if !svc.ports.is_empty() {
                svc.ports.clone()
            } else {
                "—".into()
            };

            core_table = core_table.child(
                div()
                    .px(px(14.0))
                    .py(px(11.0))
                    .border_t_1()
                    .border_color(theme.border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .hover(move |s| s.bg(hover_bg))
                    .child(
                        div()
                            .w(px(210.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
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
                                    .child(icon(
                                        IconName::for_service(&svc.service),
                                        16.0,
                                        theme.brand,
                                    )),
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
                                            .child(Self::service_label(&svc.service)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(text_color(theme.text_3))
                                            .truncate()
                                            .child(Self::service_desc(&svc.service)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(100.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_dot(tone, false, theme))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .child(Self::state_label(&svc.state)),
                            ),
                    )
                    .child(div().w(px(84.0)).child(badge(
                        Self::health_label(&svc.health),
                        h_tone,
                        theme,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.5))
                            .text_color(text_color(theme.text_2))
                            .truncate()
                            .child(detail_line),
                    )
                    .child(
                        div()
                            .w(px(210.0))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(6.0))
                            .child(
                                btn(
                                    ("svc-env", idx),
                                    if env_override_count > 0 {
                                        format!("Env ({env_override_count})")
                                    } else {
                                        "Env".into()
                                    },
                                    Some(IconName::FileCode),
                                    if env_override_count > 0 {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Default
                                    },
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.open_env_editor(svc_id_env.clone(), cx);
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    ("svc-restart", idx),
                                    pick("重启", "Restart"),
                                    Some(IconName::Rotate),
                                    ButtonVariant::Default,
                                    true,
                                    !running,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        if running {
                                            this.restart_service_flow(
                                                svc_id_restart.clone(),
                                                svc_name_restart.clone(),
                                                window,
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                            .child(
                                btn(
                                    ("svc-logs", idx),
                                    pick("日志", "Logs"),
                                    Some(IconName::Terminal),
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.log_service_filter = svc_id_logs.clone();
                                        this.set_view(ViewId::Logs, cx);
                                    },
                                )),
                            ),
                    ),
            );
        }

        page = page.child(
            card(theme)
                .child(section_head(
                    Some(IconName::Server),
                    pick("核心运行服务", "Core Runtime Services"),
                    theme,
                ))
                .child(core_table),
        );

        // Local Judge containers section
        let mut lj_card = card(theme).child(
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
                            Some(IconName::Judge),
                            pick("本机判题容器", "Local Judge Containers"),
                            theme,
                        ))
                        .child(pill(
                            pick(
                                format!("{} 台 · {local_slots} 判题位", local_judges.len()),
                                format!("{} workers · {local_slots} slots", local_judges.len()),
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
                        .gap(px(6.0))
                        .child(
                            btn(
                                "svc-judge-env",
                                {
                                    let count = self
                                        .config
                                        .as_ref()
                                        .and_then(|c| c.env_overrides.get("judge"))
                                        .map(|m| m.len())
                                        .unwrap_or(0);
                                    if count > 0 {
                                        format!("Env ({count})")
                                    } else {
                                        "Env".into()
                                    }
                                },
                                Some(IconName::FileCode),
                                ButtonVariant::Default,
                                true,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_env_editor("judge", cx);
                            })),
                        )
                        .child(
                            btn(
                                "svc-add-local-judge",
                                pick("添加本机判题", "Add Local Judge"),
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
                ),
        );

        if local_judges.is_empty() {
            lj_card = lj_card.child(
                div()
                    .py(px(14.0))
                    .text_center()
                    .text_size(px(12.5))
                    .text_color(text_color(theme.text_3))
                    .child(pick(
                        "暂无本机判题容器；可添加本机判题或接入远程判题机。",
                        "No local judge containers; add a local judge or connect remote judges.",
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
                let jid_dec = judge.id.clone();
                let jname_dec = judge.name.clone();
                let jid_inc = judge.id.clone();
                let jname_inc = judge.name.clone();
                let jid_restart = judge.id.clone();
                let jname_restart = judge.name.clone();
                let jid_logs = judge.id.clone();
                let jid_remove = judge.id.clone();
                let jname_remove = judge.name.clone();
                let cur_c = judge.concurrency;

                let mut row =
                    div()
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
                                        .child(icon(IconName::Judge, 16.0, theme.brand)),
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
                                                .text_size(px(11.0))
                                                .text_color(text_color(theme.text_3))
                                                .truncate()
                                                .child(format!(
                                                    "{} · {}",
                                                    judge.container_name, judge.version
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
                                        .text_size(px(12.0))
                                        .child(Self::state_label(&judge.status)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    btn(
                                        ("svc-lj-dec", idx),
                                        "−",
                                        None,
                                        ButtonVariant::Default,
                                        true,
                                        cur_c <= 1,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            if cur_c > 1 {
                                                this.scale_local_judge_flow(
                                                    jid_dec.clone(),
                                                    jname_dec.clone(),
                                                    cur_c - 1,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                                )
                                .child(
                                    div().w(px(54.0)).text_center().text_size(px(12.0)).child(
                                        pick(format!("{cur_c} 并发"), format!("{cur_c} jobs")),
                                    ),
                                )
                                .child(
                                    btn(
                                        ("svc-lj-inc", idx),
                                        "+",
                                        None,
                                        ButtonVariant::Default,
                                        true,
                                        cur_c >= 8,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            if cur_c < 8 {
                                                this.scale_local_judge_flow(
                                                    jid_inc.clone(),
                                                    jname_inc.clone(),
                                                    cur_c + 1,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    btn(
                                        ("svc-lj-restart", idx),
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
                                        ("svc-lj-logs", idx),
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
                                        ("svc-lj-remove", idx),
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
            lj_card = lj_card.child(list);
        }

        page = page.child(lj_card);
        page.into_any_element()
    }
}
