use super::super::*;
use crate::i18n::{doctor_detail, doctor_label, error_with_detail, level_text};
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, banner_box, btn, divider, icon_btn, kv_tile, pill, seg_container, seg_item, text_color,
    ButtonVariant, Theme, Tone,
};

use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, MouseButton, Window,
};
use hgoj_deploy_core::models::CheckLevel;

impl AppRoot {
    pub(super) fn render_add_judge_overlay(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let admin_logged_in = self
            .status
            .as_ref()
            .map(|s| s.admin_logged_in)
            .unwrap_or(false);
        let can_generate = admin_logged_in && !self.add_judge_generating && !self.add_judge_busy;
        let est_mem = format!("{:.1} GB", self.add_judge_concurrency as f32 * 2.0);
        let busy = self.add_judge_busy;

        let mut body = div().flex().flex_col().gap(px(14.0));

        if is_server {
            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color(theme.text_2))
                            .child(pick("运行位置", "Location")),
                    )
                    .child(
                        seg_container(theme)
                            .child(
                                seg_item(
                                    "add-judge-loc-local",
                                    pick("本机", "Local"),
                                    self.add_judge_location == JudgeLocation::Local,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.open_add_judge(JudgeLocation::Local, cx);
                                    },
                                )),
                            )
                            .child(
                                seg_item(
                                    "add-judge-loc-remote",
                                    pick("远程", "Remote"),
                                    self.add_judge_location == JudgeLocation::Remote,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.open_add_judge(JudgeLocation::Remote, cx);
                                    },
                                )),
                            ),
                    ),
            );
        }

        body = body.child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.0))
                .child(self.field_col(
                    pick("判题机名称", "Judge Name"),
                    self.input_box(&self.inputs.add_judge_name, None, theme, window, cx),
                    theme,
                ))
                .child(self.field_col(
                    pick("API 地址", "API Address"),
                    self.input_box(&self.inputs.add_judge_address, None, theme, window, cx),
                    theme,
                )),
        );

        let show_token = !is_server || self.add_judge_location == JudgeLocation::Remote || true;
        if show_token {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color(theme.text_2))
                            .child(pick("判题令牌", "Judge Token")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.password_box(
                                "add-judge-token-eye",
                                &self.inputs.add_judge_token,
                                None,
                                theme,
                                window,
                                cx,
                            ))
                            .when(is_server, |this| {
                                this.child(
                                    btn(
                                        "add-judge-gen-btn",
                                        if self.add_judge_generating {
                                            pick("生成中…", "Generating…")
                                        } else {
                                            pick("从后台生成", "Generate")
                                        },
                                        Some(IconName::Key),
                                        ButtonVariant::Default,
                                        false,
                                        !can_generate,
                                        theme,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if can_generate {
                                            this.generate_add_judge_token(cx);
                                        }
                                    })),
                                )
                            }),
                    )
                    .when(self.add_judge_generated, |this| {
                        this.child(banner_box(
                            IconName::Check,
                            pick(
                                "已通过 HGOJ admin API 生成新令牌，关闭后无法再次查看明文。",
                                "Generated a new token via HGOJ admin API; plaintext won't be shown again after closing.",
                            ),
                            Tone::Ok,
                            theme,
                        ))
                    })
                    .when(is_server && !admin_logged_in, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(theme.brand_soft)
                                .text_size(px(11.5))
                                .text_color(text_color(theme.text_2))
                                .child(pick(
                                    "若需从后台自动生成令牌，请先在设置中登录管理员。",
                                    "Log in as administrator in Settings to generate tokens automatically.",
                                ))
                                .child(
                                    btn(
                                        "add-judge-go-settings",
                                        pick("前往登录", "Go to Settings"),
                                        None,
                                        ButtonVariant::Ghost,
                                        true,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.add_judge_open = false;
                                        this.set_view(ViewId::Settings, cx);
                                    })),
                                ),
                        )
                    })
                    .when(!is_server, |this| {
                        this.child(banner_box(
                            IconName::Info,
                            pick(
                                "留空则继续使用已保存的本机令牌；填入新令牌将更新本机密钥并重新连接主控端。",
                                "Leave blank to keep the saved token; entering a new token updates local secrets and reconnects.",
                            ),
                            Tone::Info,
                            theme,
                        ))
                    }),
            );
        }

        // Concurrency stepper + estimated memory
        let cur_conc = self.add_judge_concurrency;
        body = body.child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .flex_1()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(text_color(theme.text_2))
                                .child(pick("单机并发（1–8）", "Concurrency (1–8)")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    btn(
                                        "add-judge-conc-dec",
                                        "−",
                                        None,
                                        ButtonVariant::Default,
                                        true,
                                        cur_conc <= 1,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.add_judge_concurrency > 1 {
                                                this.add_judge_concurrency -= 1;
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                                .child(
                                    div()
                                        .w(px(36.0))
                                        .text_center()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(cur_conc.to_string()),
                                )
                                .child(
                                    btn(
                                        "add-judge-conc-inc",
                                        "+",
                                        None,
                                        ButtonVariant::Default,
                                        true,
                                        cur_conc >= 8,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.add_judge_concurrency < 8 {
                                                this.add_judge_concurrency += 1;
                                                cx.notify();
                                            }
                                        },
                                    )),
                                ),
                        ),
                )
                .child(kv_tile(pick("预计占用内存", "Est. Memory"), est_mem, theme)),
        );

        if !self.add_judge_error.is_empty() {
            body = body.child(banner_box(
                IconName::Alert,
                self.add_judge_error.clone(),
                Tone::Danger,
                theme,
            ));
        }

        let subtitle = if is_server {
            pick(
                "添加本机或远程判题机；主控端与判题机共用同一套接入参数。",
                "Add a local or remote judge worker using the same connection parameters.",
            )
        } else {
            pick(
                "更新当前判题机的接入地址、名称、令牌与并发数，并立即重连。",
                "Update this judge node's master address, name, token, and concurrency, then reconnect.",
            )
        };

        div()
            .id("add-judge-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.add_judge_busy {
                        this.add_judge_open = false;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("add-judge-modal")
                    .w(px(500.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(if is_server {
                                                pick("添加判题机", "Add Judge")
                                            } else {
                                                pick("配置本机判题机", "Configure Local Judge")
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(text_color(theme.text_2))
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                icon_btn("add-judge-x", IconName::X, false, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if !this.add_judge_busy {
                                            this.add_judge_open = false;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ),
                    )
                    .child(body)
                    .child(divider(theme))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_color(theme.text_3))
                                    .child(pick(
                                        "远程判题机只需主动出站连接，无需开放端口",
                                        "Remote judges connect outbound only — no open ports needed",
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(
                                        btn(
                                            "add-judge-cancel",
                                            pick("取消", "Cancel"),
                                            None,
                                            ButtonVariant::Default,
                                            false,
                                            busy,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.add_judge_busy {
                                                this.add_judge_open = false;
                                                cx.notify();
                                            }
                                        })),
                                    )
                                    .child(
                                        btn(
                                            "add-judge-submit",
                                            if busy {
                                                pick("提交中…", "Submitting…")
                                            } else if is_server {
                                                pick("添加", "Add")
                                            } else {
                                                pick("保存并连接", "Save & Connect")
                                            },
                                            Some(IconName::Check),
                                            ButtonVariant::Primary,
                                            false,
                                            busy,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.add_judge_busy {
                                                this.add_judge_flow(cx);
                                            }
                                        })),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_access_overlay(
        &self,
        access: &hgoj_deploy_core::AccessInfo,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let block_text = format!(
            "Name: {}\nServer URL: {}\nToken: {}",
            access.name, access.address, access.token
        );
        let token_copy = access.token.clone();

        div()
            .id("access-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.access_info = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("access-modal")
                    .w(px(480.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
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
                                    .child(icon(IconName::Key, 18.0, theme.ok))
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(pick("远程判题机接入信息", "Remote Judge Access Info")),
                                    ),
                            )
                            .child(
                                icon_btn("access-x", IconName::X, false, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.access_info = None;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(banner_box(
                        IconName::Alert,
                        pick(
                            "令牌仅此一次展示！请立即复制并在目标判题机上选择「判题机」角色填入，切勿公开截图。",
                            "This token is shown once only! Copy it now and paste it on the remote judge machine; do not share screenshots.",
                        ),
                        Tone::Warn,
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(kv_tile(pick("判题机名称", "Judge Name"), access.name.clone(), theme))
                            .child(kv_tile(pick("主控端 API 地址", "Master API URL"), access.address.clone(), theme))
                            .child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(theme.subtle)
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(text_color(theme.text_3))
                                            .child(pick("接入令牌", "Access Token")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .text_size(px(12.0))
                                                    .text_color(text_color(theme.text))
                                                    .truncate()
                                                    .child(access.token.clone()),
                                            )
                                            .child(
                                                btn(
                                                    "access-copy-tok",
                                                    pick("复制令牌", "Copy Token"),
                                                    Some(IconName::Copy),
                                                    ButtonVariant::Default,
                                                    true,
                                                    false,
                                                    theme,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.copy_text(
                                                        token_copy.clone(),
                                                        pick("令牌已复制", "Token copied"),
                                                        cx,
                                                    );
                                                })),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                btn(
                                    "access-copy-all",
                                    pick("复制全部接入信息", "Copy All Info"),
                                    Some(IconName::Copy),
                                    ButtonVariant::Primary,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(
                                        block_text.clone(),
                                        pick("接入信息已复制", "Access info copied"),
                                        cx,
                                    );
                                })),
                            )
                            .child(
                                btn(
                                    "access-close",
                                    pick("我已保存，关闭", "Done"),
                                    None,
                                    ButtonVariant::Default,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.access_info = None;
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_remote_detail_overlay(
        &self,
        remote: &RemoteJudge,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let server_ver = self
            .config
            .as_ref()
            .map(|c| c.image_tag.clone())
            .unwrap_or_default();
        let mismatch = !remote.version.is_empty()
            && !server_ver.is_empty()
            && !versions_equal(&remote.version, &server_ver);
        let remote_clone = remote.clone();

        div()
            .id("remote-detail-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.remote_detail = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("remote-detail-modal")
                    .w(px(460.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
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
                                    .child(icon(IconName::Server, 17.0, theme.brand))
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(remote.name.clone()),
                                    ),
                            )
                            .child(
                                icon_btn("remote-detail-x", IconName::X, false, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.remote_detail = None;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .when(mismatch, |this| {
                        this.child(banner_box(
                            IconName::Alert,
                            pick(
                                format!(
                                    "判题机版本（{}）与主控端（{server_ver}）不一致，建议升级保持一致。",
                                    remote.version
                                ),
                                format!(
                                    "Judge version ({}) differs from master ({server_ver}); keep versions aligned.",
                                    remote.version
                                ),
                            ),
                            Tone::Warn,
                            theme,
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(kv_tile(
                                        pick("状态", "Status"),
                                        Self::remote_status_label(&remote.status),
                                        theme,
                                    ))
                                    .child(kv_tile(
                                        pick("并发", "Concurrency"),
                                        pick(
                                            format!("{} 并发", remote.concurrency),
                                            format!("{} slots", remote.concurrency),
                                        ),
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(kv_tile(
                                        pick("主机", "Host"),
                                        if remote.host.is_empty() {
                                            "—".into()
                                        } else {
                                            remote.host.clone()
                                        },
                                        theme,
                                    ))
                                    .child(kv_tile(
                                        pick("版本", "Version"),
                                        if remote.version.is_empty() {
                                            "—".into()
                                        } else {
                                            remote.version.clone()
                                        },
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(kv_tile(
                                        "Node ID",
                                        if remote.node_id.is_empty() {
                                            "—".into()
                                        } else {
                                            remote.node_id.clone()
                                        },
                                        theme,
                                    ))
                                    .child(kv_tile(
                                        "Token ID",
                                        remote
                                            .token_id
                                            .map(|id| format!("#{id}"))
                                            .unwrap_or_else(|| "—".into()),
                                        theme,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                btn(
                                    "remote-detail-remove",
                                    pick("移除登记", "Remove"),
                                    Some(IconName::Trash),
                                    ButtonVariant::GhostDanger,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.remote_detail = None;
                                    this.remove_remote_judge_flow(remote_clone.clone(), window, cx);
                                })),
                            )
                            .child(
                                btn(
                                    "remote-detail-close",
                                    pick("关闭", "Close"),
                                    None,
                                    ButtonVariant::Default,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.remote_detail = None;
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_doctor_drawer(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let ok_count = self
            .doctor_checks
            .iter()
            .filter(|c| c.level == CheckLevel::Ok)
            .count();
        let warn_count = self
            .doctor_checks
            .iter()
            .filter(|c| c.level == CheckLevel::Warn)
            .count();
        let err_count = self
            .doctor_checks
            .iter()
            .filter(|c| c.level == CheckLevel::Error)
            .count();

        let diag_text = self
            .doctor_checks
            .iter()
            .map(|c| {
                format!(
                    "[{}] {}: {}",
                    level_text(&c.level),
                    doctor_label(c),
                    doctor_detail(c)
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        div()
            .id("doctor-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .flex_row()
            .justify_end()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.doctor_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("doctor-drawer")
                    .w(px(440.0))
                    .h_full()
                    .bg(theme.surface)
                    .border_l_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(16.0))
                            .border_b_1()
                            .border_color(theme.border)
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
                                    .child(icon(IconName::Shield, 17.0, theme.brand))
                                    .child(
                                        div()
                                            .text_size(px(15.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(pick("环境诊断", "Environment Checkup")),
                                    ),
                            )
                            .child(
                                icon_btn("doctor-close", IconName::X, false, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.doctor_open = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("doctor-body")
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .p(px(20.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(pill(
                                        pick(format!("通过 {ok_count}"), format!("{ok_count} OK")),
                                        Tone::Ok,
                                        true,
                                        theme,
                                    ))
                                    .when(warn_count > 0, |this| {
                                        this.child(pill(
                                            pick(
                                                format!("警告 {warn_count}"),
                                                format!("{warn_count} Warn"),
                                            ),
                                            Tone::Warn,
                                            true,
                                            theme,
                                        ))
                                    })
                                    .when(err_count > 0, |this| {
                                        this.child(pill(
                                            pick(
                                                format!("失败 {err_count}"),
                                                format!("{err_count} Error"),
                                            ),
                                            Tone::Danger,
                                            true,
                                            theme,
                                        ))
                                    }),
                            )
                            .when(!self.doctor_error.is_empty(), |this| {
                                this.child(banner_box(
                                    IconName::Alert,
                                    self.doctor_error.clone(),
                                    Tone::Danger,
                                    theme,
                                ))
                            })
                            .when(self.doctor_loading, |this| {
                                this.child(
                                    div()
                                        .py(px(12.0))
                                        .text_size(px(12.5))
                                        .text_color(text_color(theme.text_2))
                                        .child(pick("正在检测环境…", "Checking environment…")),
                                )
                            })
                            .children(self.doctor_checks.iter().map(|check| {
                                let (tone, ic) = match check.level {
                                    CheckLevel::Ok => (Tone::Ok, IconName::Check),
                                    CheckLevel::Warn => (Tone::Warn, IconName::Alert),
                                    CheckLevel::Error => (Tone::Danger, IconName::X),
                                };
                                div()
                                    .p(px(12.0))
                                    .rounded(px(10.0))
                                    .bg(theme.subtle)
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .gap(px(10.0))
                                    .child(div().mt(px(2.0)).child(icon(ic, 15.0, theme.tone(tone))))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .child(doctor_label(check)),
                                                    )
                                                    .child(badge(
                                                        level_text(&check.level),
                                                        tone,
                                                        theme,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(text_color(theme.text_2))
                                                    .child(doctor_detail(check)),
                                            ),
                                    )
                            }))
                            .child(
                                div()
                                    .pt(px(4.0))
                                    .text_size(px(11.0))
                                    .text_color(text_color(theme.text_3))
                                    .child(pick(
                                        "诊断信息不包含题目内容或管理员密码；日志中的令牌已脱敏。",
                                        "Diagnostics do not contain problem data or admin passwords; tokens are redacted.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                btn(
                                    "doctor-copy",
                                    pick("复制诊断信息", "Copy Diagnostics"),
                                    Some(IconName::Copy),
                                    ButtonVariant::Default,
                                    false,
                                    diag_text.is_empty(),
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !diag_text.is_empty() {
                                        this.copy_text(
                                            diag_text.clone(),
                                            pick("诊断信息已复制", "Diagnostics copied"),
                                            cx,
                                        );
                                    }
                                })),
                            )
                            .child(
                                btn(
                                    "doctor-recheck",
                                    pick("重新检测", "Recheck"),
                                    Some(IconName::Refresh),
                                    ButtonVariant::Primary,
                                    false,
                                    self.doctor_loading,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.doctor_loading {
                                        this.refresh_doctor(cx, true);
                                    }
                                })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_busy_overlay(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some(busy) = &self.busy else {
            return div().into_any_element();
        };
        let total = busy.steps.len().max(1);
        let done_count = busy
            .steps
            .iter()
            .filter(|s| s.state == StepState::Done)
            .count();
        let pct = if busy.done {
            100.0
        } else {
            ((done_count as f32 + if busy.running { 0.45 } else { 0.0 }) / total as f32 * 100.0)
                .clamp(6.0, 95.0)
        };
        let err_full = busy.error.as_ref().map(error_with_detail);

        div()
            .id("busy-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("busy-modal")
                    .w(px(540.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(busy.title.clone()),
                            )
                            .child(pill(
                                if busy.running {
                                    pick("执行中…", "Running…")
                                } else if busy.error.is_some() {
                                    pick("执行失败", "Failed")
                                } else {
                                    pick("已完成", "Completed")
                                },
                                if busy.running {
                                    Tone::Info
                                } else if busy.error.is_some() {
                                    Tone::Danger
                                } else {
                                    Tone::Ok
                                },
                                true,
                                theme,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(theme.subtle)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct / 100.0))
                                    .rounded_full()
                                    .bg(if busy.error.is_some() {
                                        theme.danger
                                    } else if busy.done {
                                        theme.ok
                                    } else {
                                        theme.brand
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(busy.steps.iter().map(|step| {
                                let (ic, color) = match step.state {
                                    StepState::Done => (IconName::Check, theme.ok),
                                    StepState::Active => (IconName::Clock, theme.brand),
                                    StepState::Error => (IconName::X, theme.danger),
                                    StepState::Pending => (IconName::Clock, theme.text_3),
                                };
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon(ic, 14.0, color))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(text_color(match step.state {
                                                StepState::Pending => theme.text_3,
                                                StepState::Error => theme.danger,
                                                _ => theme.text,
                                            }))
                                            .font_weight(if step.state == StepState::Active {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .child(step.label.clone()),
                                    )
                            })),
                    )
                    .when(!self.creation_logs.is_empty(), |this| {
                        let start = self.creation_logs.len().saturating_sub(240);
                        this.child(
                            div()
                                .id("busy-log-scroll")
                                .track_scroll(&self.busy_log_scroll)
                                .w_full()
                                .h(px(190.0))
                                .overflow_y_scroll()
                                .p(px(10.0))
                                .rounded(px(10.0))
                                .bg(theme.term_bg_deep)
                                .border_1()
                                .border_color(theme.term_border)
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .children(self.creation_logs[start..].iter().map(|entry| {
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(text_color(theme.term_text))
                                        .child(entry.display())
                                })),
                        )
                    })
                    .when_some(err_full.clone(), |this, err| {
                        this.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(8.0))
                                .bg(theme.danger_soft)
                                .border_1()
                                .border_color(theme.danger.opacity(0.3))
                                .text_size(px(11.5))
                                .text_color(text_color(theme.danger))
                                .child(err),
                        )
                    })
                    .when(!busy.running, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap(px(8.0))
                                .when_some(err_full, |row, err| {
                                    row.child(
                                        btn(
                                            "busy-copy-err",
                                            pick("复制错误", "Copy Error"),
                                            Some(IconName::Copy),
                                            ButtonVariant::Default,
                                            false,
                                            false,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.copy_text(
                                                    err.clone(),
                                                    pick("错误信息已复制", "Error copied"),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    btn(
                                        "busy-close",
                                        pick("关闭", "Close"),
                                        None,
                                        ButtonVariant::Primary,
                                        false,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.busy = None;
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_confirm_overlay(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(dialog) = &self.confirm_dialog else {
            return div().into_any_element();
        };
        let danger = dialog.danger;
        let title = dialog.title.clone();
        let message = dialog.message.clone();
        let warning = dialog.warning.clone();
        let confirm_label = dialog.confirm_label.clone();

        div()
            .id("confirm-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.cancel_confirm_dialog(cx)),
            )
            .child(
                div()
                    .id("confirm-modal")
                    .w(px(440.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.0))
                            .child(icon(
                                if danger {
                                    IconName::Alert
                                } else {
                                    IconName::Info
                                },
                                18.0,
                                if danger { theme.danger } else { theme.brand },
                            ))
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(text_color(theme.text_2))
                            .child(message),
                    )
                    .when_some(warning, |this, warn| {
                        this.child(banner_box(
                            IconName::Alert,
                            warn,
                            if danger { Tone::Danger } else { Tone::Warn },
                            theme,
                        ))
                    })
                    .child(
                        div()
                            .pt(px(4.0))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                btn(
                                    "confirm-cancel",
                                    pick("取消", "Cancel"),
                                    None,
                                    ButtonVariant::Default,
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.cancel_confirm_dialog(cx)),
                                ),
                            )
                            .child(
                                btn(
                                    "confirm-ok",
                                    confirm_label,
                                    None,
                                    if danger {
                                        ButtonVariant::Danger
                                    } else {
                                        ButtonVariant::Primary
                                    },
                                    false,
                                    false,
                                    theme,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.execute_confirm_dialog(cx)),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_env_editor_drawer(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let services: &[&str] = if is_server {
            &["api", "rustfs", "judge", "postgres", "redis", "web"]
        } else {
            &["judge"]
        };
        let active_svc = self.env_editor_service.clone();
        let active_label = Self::service_label(&active_svc);
        let override_count = self.env_entries.iter().filter(|e| e.overridden).count();
        let query = self
            .read_input(&self.inputs.env_search, cx)
            .trim()
            .to_lowercase();
        let filtered: Vec<ServiceEnvEntry> = self
            .env_entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.key.to_lowercase().contains(&query)
                    || e.value.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        let presets: &[(&str, &str)] = match active_svc.as_str() {
            "api" => &[
                ("RUST_LOG", "debug,hgoj_api=debug"),
                ("COOKIE_SECURE", "false"),
                ("STORAGE_BACKEND", "s3"),
                ("S3_ENDPOINT", "http://rustfs:9000"),
                ("S3_BUCKET", "hgoj-assets"),
                ("JUDGE_SIM_ENABLE", "true"),
                ("JUDGE_SIM_THRESHOLD", "75"),
                ("AUDIT_LOG_RETENTION_DAYS", "180"),
                ("SMTP_HOST", "smtp.example.com"),
                ("SMTP_PORT", "465"),
                ("WEBAUTHN_RP_ID", "localhost"),
                ("TURNSTILE_SITE_KEY", ""),
            ],
            "judge" => &[
                ("RUST_LOG", "debug,hgoj_judge=debug,hgoj_sandbox=debug"),
                ("JUDGE_MAX_TOTAL_TIME_MS", "15000"),
                ("JUDGE_HTTP_TIMEOUT_SECS", "300"),
                ("JUDGE_CACHE_MAX_BYTES", "2147483648"),
                ("JUDGE_USE_SECCOMP", "true"),
                ("JUDGE_USE_LANDLOCK", "true"),
            ],
            "rustfs" => &[
                ("RUSTFS_OBS_LOGGER_LEVEL", "info"),
                ("RUSTFS_CONSOLE_ENABLE", "true"),
                ("RUSTFS_REGION", "us-east-1"),
            ],
            "postgres" => &[("TZ", "Asia/Shanghai")],
            "redis" => &[("TZ", "Asia/Shanghai")],
            _ => &[("TZ", "Asia/Shanghai")],
        };

        let hover_bg = theme.hover;
        let saving = self.env_saving;

        div()
            .id("env-drawer-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(theme.overlay)
            .flex()
            .flex_row()
            .justify_end()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.env_saving {
                        this.env_editor_open = false;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("env-drawer")
                    .w(px(700.0))
                    .h_full()
                    .bg(theme.surface)
                    .border_l_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(15.0))
                            .border_b_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(9.0))
                                    .child(icon(IconName::FileCode, 18.0, theme.brand))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(15.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(pick(
                                                        "服务环境变量编辑器（Env）",
                                                        "Service Environment Editor",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(text_color(theme.text_2))
                                                    .child(pick(
                                                        "精确添加、覆盖或恢复任意服务环境变量，支持粘贴 .env 并重建容器生效",
                                                        "Add, override, or reset env vars per service; supports pasting .env and recreating containers",
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                icon_btn("env-drawer-close", IconName::X, false, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if !this.env_saving {
                                            this.env_editor_open = false;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ),
                    )
                    // Service tabs bar
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(10.0))
                            .border_b_1()
                            .border_color(theme.border)
                            .bg(theme.subtle)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .children(services.iter().map(|svc| {
                                let selected = active_svc == *svc;
                                let count = self
                                    .config
                                    .as_ref()
                                    .and_then(|c| c.env_overrides.get(*svc))
                                    .map(|m| m.len())
                                    .unwrap_or(0);
                                let svc_str = svc.to_string();
                                div()
                                    .id(format!("env-tab-{svc}"))
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(if selected {
                                        theme.surface
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .border_1()
                                    .border_color(if selected {
                                        theme.brand
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(if selected { theme.surface } else { hover_bg })
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.env_editor_service != svc_str {
                                            this.env_editor_service = svc_str.clone();
                                            this.env_error.clear();
                                            this.set_input(&this.inputs.env_key.clone(), "", cx);
                                            this.set_input(&this.inputs.env_value.clone(), "", cx);
                                            this.load_service_env(svc_str.clone(), cx);
                                        }
                                    }))
                                    .child(icon(
                                        IconName::for_service(svc),
                                        13.0,
                                        if selected { theme.brand } else { theme.text_2 },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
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
                                            .child(Self::service_label(svc)),
                                    )
                                    .when(count > 0, |this| {
                                        this.child(badge(count.to_string(), Tone::Info, theme))
                                    })
                            })),
                    )
                    // Editor body
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .p(px(18.0))
                            // Add / Override form
                            .child(
                                div()
                                    .p(px(12.0))
                                    .rounded(px(10.0))
                                    .bg(theme.subtle)
                                    .border_1()
                                    .border_color(theme.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(pick(
                                                        format!("添加或覆盖 {active_label} ({active_svc}) 环境变量"),
                                                        format!("Add or override {active_label} ({active_svc}) env var"),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(px(6.0))
                                                    .child(
                                                        btn(
                                                            "env-import-clip",
                                                            pick("粘贴导入 .env", "Paste .env"),
                                                            Some(IconName::Plus),
                                                            ButtonVariant::Default,
                                                            true,
                                                            saving,
                                                            theme,
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            if !this.env_saving {
                                                                this.import_env_from_clipboard_flow(cx);
                                                            }
                                                        })),
                                                    )
                                                    .child(
                                                        btn(
                                                            "env-export-clip",
                                                            pick("导出 .env", "Copy .env"),
                                                            Some(IconName::Copy),
                                                            ButtonVariant::Default,
                                                            true,
                                                            self.env_entries.is_empty(),
                                                            theme,
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.export_env_to_clipboard_flow(cx);
                                                        })),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(self.input_box(
                                                &self.inputs.env_key,
                                                Some(210.0),
                                                theme,
                                                window,
                                                cx,
                                            ))
                                            .child(self.input_box(
                                                &self.inputs.env_value,
                                                None,
                                                theme,
                                                window,
                                                cx,
                                            ))
                                            .child(
                                                btn(
                                                    "env-save-entry",
                                                    if saving {
                                                        pick("保存中…", "Saving…")
                                                    } else {
                                                        pick("保存覆盖", "Save")
                                                    },
                                                    Some(IconName::Check),
                                                    ButtonVariant::Primary,
                                                    false,
                                                    saving,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if !this.env_saving {
                                                        this.save_env_entry_flow(cx);
                                                    }
                                                })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(text_color(theme.text_3))
                                                    .child(pick("常用变量：", "Presets:")),
                                            )
                                            .children(presets.iter().enumerate().map(
                                                |(i, (pk, pv))| {
                                                    let k = (*pk).to_string();
                                                    let v = (*pv).to_string();
                                                    div()
                                                        .id(("env-preset", i))
                                                        .px(px(7.0))
                                                        .py(px(2.0))
                                                        .rounded(px(5.0))
                                                        .bg(theme.surface)
                                                        .border_1()
                                                        .border_color(theme.border)
                                                        .text_size(px(11.0))
                                                        .text_color(text_color(theme.text_2))
                                                        .cursor_pointer()
                                                        .hover(move |s| s.bg(hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.set_input(
                                                                    &this.inputs.env_key.clone(),
                                                                    k.clone(),
                                                                    cx,
                                                                );
                                                                this.set_input(
                                                                    &this.inputs.env_value.clone(),
                                                                    v.clone(),
                                                                    cx,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(*pk)
                                                },
                                            )),
                                    ),
                            )
                            .when(!self.env_error.is_empty(), |this| {
                                this.child(banner_box(
                                    IconName::Alert,
                                    self.env_error.clone(),
                                    Tone::Danger,
                                    theme,
                                ))
                            })
                            // Search + stats row
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(text_color(theme.text_2))
                                            .child(pick(
                                                format!(
                                                    "生效变量 {} 项（自定义覆盖 {} 项）",
                                                    filtered.len(),
                                                    override_count
                                                ),
                                                format!(
                                                    "{} effective vars ({} overridden)",
                                                    filtered.len(),
                                                    override_count
                                                ),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .h(px(30.0))
                                            .w(px(230.0))
                                            .px(px(9.0))
                                            .rounded(px(8.0))
                                            .bg(if theme.dark {
                                                theme.canvas
                                            } else {
                                                theme.surface
                                            })
                                            .border_1()
                                            .border_color(
                                                if self.inputs.env_search.read(cx).is_focused(window)
                                                {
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
                                                    .child(self.inputs.env_search.clone()),
                                            ),
                                    ),
                            )
                            // Entries list
                            .child(
                                div()
                                    .id("env-entries-scroll")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(theme.border)
                                    .flex()
                                    .flex_col()
                                    .when(self.env_loading, |this| {
                                        this.child(
                                            div()
                                                .p(px(16.0))
                                                .text_size(px(12.5))
                                                .text_color(text_color(theme.text_3))
                                                .child(pick("正在加载环境变量…", "Loading env vars…")),
                                        )
                                    })
                                    .when(!self.env_loading && filtered.is_empty(), |this| {
                                        this.child(
                                            div()
                                                .p(px(24.0))
                                                .text_center()
                                                .text_size(px(12.5))
                                                .text_color(text_color(theme.text_3))
                                                .child(pick(
                                                    "暂无环境变量；可在上方表单添加自定义 KEY=VALUE。",
                                                    "No environment variables yet; add custom KEY=VALUE overrides above.",
                                                )),
                                        )
                                    })
                                    .children(filtered.into_iter().enumerate().map(
                                        |(idx, entry)| {
                                            let edit_k = entry.key.clone();
                                            let edit_v = if entry.overridden || !entry.sensitive {
                                                entry.value.clone()
                                            } else {
                                                String::new()
                                            };
                                            let copy_entry = entry.clone();
                                            let rm_k = entry.key.clone();
                                            let mut row = div()
                                                .px(px(12.0))
                                                .py(px(9.0))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .hover(move |s| s.bg(hover_bg))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(12.5))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(text_color(
                                                                            if entry.overridden {
                                                                                theme.brand
                                                                            } else {
                                                                                theme.text
                                                                            },
                                                                        ))
                                                                        .truncate()
                                                                        .child(entry.key.clone()),
                                                                )
                                                                .child(badge(
                                                                    if entry.overridden {
                                                                        pick("已覆盖", "Override")
                                                                    } else {
                                                                        pick("默认", "Default")
                                                                    },
                                                                    if entry.overridden {
                                                                        Tone::Info
                                                                    } else {
                                                                        Tone::Neutral
                                                                    },
                                                                    theme,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(11.5))
                                                                .text_color(text_color(
                                                                    theme.text_2,
                                                                ))
                                                                .truncate()
                                                                .child(if entry.value.is_empty() {
                                                                    pick("（空字符串）", "(empty)")
                                                                } else {
                                                                    entry.value.clone()
                                                                }),
                                                        )
                                                        .when_some(
                                                            entry.overridden.then_some(
                                                                entry.default_value.clone(),
                                                            ).flatten(),
                                                            |this, def_val| {
                                                                this.child(
                                                                    div()
                                                                        .text_size(px(10.5))
                                                                        .text_color(text_color(
                                                                            theme.text_3,
                                                                        ))
                                                                        .truncate()
                                                                        .child(pick(
                                                                            format!(
                                                                                "默认值：{def_val}"
                                                                            ),
                                                                            format!(
                                                                                "Default: {def_val}"
                                                                            ),
                                                                        )),
                                                                )
                                                            },
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap(px(6.0))
                                                        .flex_none()
                                                        .child(
                                                            btn(
                                                                ("env-row-copy", idx),
                                                                pick("复制", "Copy"),
                                                                Some(IconName::Copy),
                                                                ButtonVariant::Default,
                                                                true,
                                                                false,
                                                                theme,
                                                            )
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.copy_env_value_flow(
                                                                        copy_entry.clone(),
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                        )
                                                        .child(
                                                            btn(
                                                                ("env-row-edit", idx),
                                                                if entry.overridden {
                                                                    pick("修改", "Edit")
                                                                } else {
                                                                    pick("覆盖", "Override")
                                                                },
                                                                None,
                                                                ButtonVariant::Default,
                                                                true,
                                                                saving,
                                                                theme,
                                                            )
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.set_input(
                                                                        &this
                                                                            .inputs
                                                                            .env_key
                                                                            .clone(),
                                                                        edit_k.clone(),
                                                                        cx,
                                                                    );
                                                                    this.set_input(
                                                                        &this
                                                                            .inputs
                                                                            .env_value
                                                                            .clone(),
                                                                        edit_v.clone(),
                                                                        cx,
                                                                    );
                                                                    cx.notify();
                                                                },
                                                            )),
                                                        )
                                                        .when(entry.overridden, |this| {
                                                            this.child(
                                                                btn(
                                                                    ("env-row-reset", idx),
                                                                    pick("恢复默认", "Reset"),
                                                                    None,
                                                                    ButtonVariant::GhostDanger,
                                                                    true,
                                                                    saving,
                                                                    theme,
                                                                )
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if !this.env_saving {
                                                                            this.remove_env_entry_flow(
                                                                                rm_k.clone(),
                                                                                cx,
                                                                            );
                                                                        }
                                                                    },
                                                                )),
                                                            )
                                                        }),
                                                );
                                            if idx > 0 {
                                                row = row.border_t_1().border_color(theme.border);
                                            }
                                            row
                                        },
                                    )),
                            ),
                    )
                    // Footer
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                btn(
                                    "env-reset-all",
                                    pick("清空本服务覆盖", "Clear Service Overrides"),
                                    Some(IconName::Trash),
                                    ButtonVariant::GhostDanger,
                                    false,
                                    override_count == 0 || saving,
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if override_count > 0 && !this.env_saving {
                                        this.reset_service_env_flow(cx);
                                    }
                                })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(
                                        btn(
                                            "env-close-btn",
                                            pick("关闭", "Close"),
                                            None,
                                            ButtonVariant::Default,
                                            false,
                                            saving,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.env_saving {
                                                this.env_editor_open = false;
                                                cx.notify();
                                            }
                                        })),
                                    )
                                    .child(
                                        btn(
                                            "env-apply-btn",
                                            pick(
                                                format!("应用并重建 {active_label}"),
                                                format!("Apply & Recreate {active_label}"),
                                            ),
                                            Some(IconName::Rotate),
                                            ButtonVariant::Primary,
                                            false,
                                            saving,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.env_saving {
                                                this.apply_service_env_flow(cx);
                                            }
                                        })),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
