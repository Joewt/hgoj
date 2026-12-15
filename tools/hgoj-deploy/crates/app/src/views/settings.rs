use super::super::*;
use crate::i18n::firewall_command;
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, banner_box, btn, card, divider, kv_tile, pill, section_head, seg_container, seg_item,
    switch_toggle, text_color, ButtonVariant, Theme, Tone,
};

use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight, Window};

impl AppRoot {
    pub(super) fn render_settings(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let dirty = self.is_settings_dirty(cx);
        let saving = self.settings_saving || self.settings_port_checking;

        let mut page = div().flex().flex_col().gap(px(16.0)).w_full();

        // Sticky-style action bar
        page = page.child(
            div()
                .px(px(16.0))
                .py(px(11.0))
                .rounded(px(12.0))
                .bg(theme.surface)
                .border_1()
                .border_color(if dirty {
                    theme.brand.opacity(0.45)
                } else {
                    theme.border
                })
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
                        .gap(px(8.0))
                        .child(icon(
                            if dirty {
                                IconName::Alert
                            } else {
                                IconName::Check
                            },
                            15.0,
                            if dirty { theme.warn } else { theme.ok },
                        ))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(if dirty {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(text_color(if dirty {
                                    theme.text
                                } else {
                                    theme.text_2
                                }))
                                .child(if dirty {
                                    pick("有未保存的修改", "You have unsaved changes")
                                } else {
                                    pick("配置已同步", "All settings saved")
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(
                            btn(
                                "set-discard",
                                pick("放弃修改", "Discard"),
                                None,
                                ButtonVariant::Default,
                                false,
                                !dirty || saving,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if dirty && !saving {
                                        this.discard_settings(cx);
                                    }
                                },
                            )),
                        )
                        .child(
                            btn(
                                "set-save",
                                if saving {
                                    pick("保存中…", "Saving…")
                                } else {
                                    pick("保存设置", "Save Settings")
                                },
                                Some(IconName::Save),
                                ButtonVariant::Primary,
                                false,
                                !dirty || saving,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if dirty && !saving {
                                        this.save_settings_flow(cx);
                                    }
                                },
                            )),
                        ),
                ),
        );

        if is_server {
            page = page
                .child(self.render_settings_network(theme, window, cx))
                .child(self.render_settings_judge_scale(theme, cx))
                .child(self.render_settings_admin(theme, window, cx))
                .child(self.render_settings_data(theme, cx));
        } else {
            page = page
                .child(self.render_settings_judge_master(theme, window, cx))
                .child(self.render_settings_data(theme, cx));
        }

        page = page
            .child(self.render_settings_env_card(theme, cx))
            .child(self.render_settings_version(theme, window, cx))
            .child(self.render_settings_advanced(theme, cx));

        page.into_any_element()
    }

    fn render_settings_network(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let port_num: u16 = self
            .read_input(&self.inputs.port, cx)
            .trim()
            .parse()
            .unwrap_or(8080);
        let (fw_cmd, fw_label) = firewall_command(port_num);
        let port_hint = self.settings_port_check.as_ref().map(|c| {
            (
                c.available,
                port_reason_text(&c.reason_code, &c.reason, &c.reason_params),
            )
        });
        let data_dir = self.read_input(&self.inputs.data_dir, cx);

        card(theme)
            .child(section_head(
                Some(IconName::Web),
                pick("网络与访问", "Network & Access"),
                theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .w(px(210.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_color(theme.text_2))
                                    .child(pick("对外端口", "Public Port")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .child(self.input_box(
                                        &self.inputs.port,
                                        None,
                                        theme,
                                        window,
                                        cx,
                                    ))
                                    .child(
                                        btn(
                                            "set-check-port",
                                            if self.settings_port_checking {
                                                pick("检测中", "…")
                                            } else {
                                                pick("检测", "Check")
                                            },
                                            None,
                                            ButtonVariant::Default,
                                            false,
                                            self.settings_port_checking,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if !this.settings_port_checking {
                                                    this.check_settings_port(cx);
                                                }
                                            }),
                                        ),
                                    ),
                            )
                            .when_some(port_hint, |this, (ok, msg)| {
                                this.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(text_color(if ok {
                                            theme.ok
                                        } else {
                                            theme.danger
                                        }))
                                        .child(msg),
                                )
                            }),
                    )
                    .child(self.field_col(
                        pick("监听地址", "Bind Address"),
                        self.input_box(&self.inputs.bind_addr, None, theme, window, cx),
                        theme,
                    ))
                    .child(
                        self.field_col(
                            pick("服务地址（供管理 API 使用）", "Service URL (for Admin API)"),
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(self.input_box(
                                    &self.inputs.server_url,
                                    None,
                                    theme,
                                    window,
                                    cx,
                                ))
                                .child(
                                    btn(
                                        "set-copy-url",
                                        pick("复制", "Copy"),
                                        Some(IconName::Copy),
                                        ButtonVariant::Default,
                                        false,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let url = this.read_input(&this.inputs.server_url, cx);
                                            this.copy_text(
                                                url,
                                                pick("服务地址已复制", "URL copied"),
                                                cx,
                                            );
                                        },
                                    )),
                                ),
                            theme,
                        ),
                    ),
            )
            .child(
                self.field_col(
                    pick("数据目录", "Data Directory"),
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(self.input_box(&self.inputs.data_dir, None, theme, window, cx))
                        .child(
                            btn(
                                "set-browse-dir",
                                pick("更改", "Browse"),
                                Some(IconName::Folder),
                                ButtonVariant::Default,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.choose_data_dir(window, cx);
                                },
                            )),
                        )
                        .child(
                            btn(
                                "set-open-dir",
                                pick("打开", "Open"),
                                Some(IconName::External),
                                ButtonVariant::Default,
                                false,
                                data_dir.is_empty(),
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !data_dir.is_empty() {
                                        this.open_path(data_dir.clone(), cx);
                                    }
                                },
                            )),
                        ),
                    theme,
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pt(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_color(theme.text_3))
                            .child(pick(
                                "修改端口或监听地址后，保存并重启服务生效。",
                                "Save and restart services after changing port or bind address.",
                            )),
                    )
                    .child(
                        btn(
                            "set-copy-fw",
                            fw_label,
                            Some(IconName::Shield),
                            ButtonVariant::Default,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_text(
                                fw_cmd.clone(),
                                pick("防火墙命令已复制", "Firewall command copied"),
                                cx,
                            );
                        })),
                    ),
            )
    }

    fn render_settings_judge_scale(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let local_count = self.local_judges(cx).len();
        let remote_count = self.remote_judges().len();
        let auto_local = self.settings_auto_local_judge;
        let conc = self.settings_local_concurrency;

        card(theme)
            .child(section_head(
                Some(IconName::Scale),
                pick("判题规模", "Judge Scale"),
                theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .p(px(10.0))
                    .rounded(px(9.0))
                    .bg(theme.subtle)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .child(pick(
                                format!("当前已配置：本机判题 {local_count} 台 · 远程判题登记 {remote_count} 台"),
                                format!("Configured: {local_count} local · {remote_count} remote registered"),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                btn(
                                    "set-add-local",
                                    pick("+ 本机", "+ Local"),
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_add_judge(JudgeLocation::Local, cx);
                                })),
                            )
                            .child(
                                btn(
                                    "set-add-remote",
                                    pick("+ 远程", "+ Remote"),
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_add_judge(JudgeLocation::Remote, cx);
                                })),
                            ),
                    ),
            )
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
                            .gap(px(10.0))
                            .child(
                                switch_toggle("set-auto-local", auto_local, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.settings_auto_local_judge =
                                            !this.settings_auto_local_judge;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .child(pick(
                                        "默认启用本机判题",
                                        "Enable local judge by default",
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
                                div()
                                    .text_size(px(12.0))
                                    .text_color(text_color(theme.text_2))
                                    .child(pick("默认单机并发", "Default concurrency")),
                            )
                            .child(
                                btn(
                                    "set-lconc-dec",
                                    "−",
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    conc <= 1,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.settings_local_concurrency > 1 {
                                        this.settings_local_concurrency -= 1;
                                        cx.notify();
                                    }
                                })),
                            )
                            .child(
                                div()
                                    .w(px(26.0))
                                    .text_center()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(conc.to_string()),
                            )
                            .child(
                                btn(
                                    "set-lconc-inc",
                                    "+",
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    conc >= 8,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.settings_local_concurrency < 8 {
                                        this.settings_local_concurrency += 1;
                                        cx.notify();
                                    }
                                })),
                            ),
                    ),
            )
    }

    fn render_settings_admin(&self, theme: &Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let logged_in = self
            .status
            .as_ref()
            .map(|s| s.admin_logged_in)
            .unwrap_or(false);
        let admin_user = self
            .config
            .as_ref()
            .map(|c| c.admin.username.clone())
            .unwrap_or_default();
        let hover_bg = theme.hover;

        let mut c = card(theme).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_head(
                    Some(IconName::Users),
                    pick("HGOJ 管理员与判题令牌", "HGOJ Administrator & Judge Tokens"),
                    theme,
                ))
                .child(pill(
                    if logged_in {
                        pick(
                            format!("已登录 ({admin_user})"),
                            format!("Signed in ({admin_user})"),
                        )
                    } else {
                        pick("未登录", "Not signed in")
                    },
                    if logged_in { Tone::Ok } else { Tone::Neutral },
                    true,
                    theme,
                )),
        );

        // Browser device login (recommended)
        c = c.child(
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
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(pick(
                                            "浏览器设备授权登录（推荐）",
                                            "Browser Device Authorization (Recommended)",
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(text_color(theme.text_2))
                                        .child(pick(
                                            "无需在客户端保存密码，也不受登录验证码影响。",
                                            "No password saved locally and bypasses login captcha cleanly.",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(8.0))
                                .child(
                                    btn(
                                        "set-browser-login",
                                        if self.browser_login_loading {
                                            pick("发起中…", "Starting…")
                                        } else {
                                            pick("浏览器登录", "Browser Login")
                                        },
                                        Some(IconName::External),
                                        ButtonVariant::Primary,
                                        false,
                                        self.browser_login_loading,
                                        theme,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.browser_login_loading {
                                            this.start_browser_login_flow(cx);
                                        }
                                    })),
                                )
                                .when(logged_in, |this| {
                                    this.child(
                                        btn(
                                            "set-admin-logout",
                                            pick("退出登录", "Log Out"),
                                            None,
                                            ButtonVariant::Default,
                                            false,
                                            false,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.logout_admin_flow(cx);
                                        })),
                                    )
                                }),
                        ),
                )
                .when_some(self.browser_login.clone(), |this, dev| {
                    this.child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.ok.opacity(0.4))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(text_color(theme.text_2))
                                            .child(pick(
                                                "请在打开的浏览器中核对并确认授权码：",
                                                "Confirm this verification code in your browser:",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(19.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(text_color(theme.ok))
                                            .child(dev.user_code.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .child(
                                        btn(
                                            "set-reopen-auth",
                                            pick("重新打开授权页", "Reopen Page"),
                                            Some(IconName::External),
                                            ButtonVariant::Default,
                                            true,
                                            false,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.reopen_browser_auth(cx);
                                        })),
                                    )
                                    .child(
                                        btn(
                                            "set-cancel-auth",
                                            pick("取消", "Cancel"),
                                            None,
                                            ButtonVariant::Ghost,
                                            true,
                                            false,
                                            theme,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.browser_login = None;
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                })
                .when(!self.browser_login_error.is_empty(), |this| {
                    this.child(banner_box(
                        IconName::Alert,
                        self.browser_login_error.clone(),
                        Tone::Danger,
                        theme,
                    ))
                }),
        );

        // Fallback password login
        c = c.child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(10.0))
                .child(self.field_col(
                    pick("管理员账号（备用密码登录）", "Username (Password fallback)"),
                    self.input_box(&self.inputs.admin_username, None, theme, window, cx),
                    theme,
                ))
                .child(self.field_col(
                    if self.admin_password_set {
                        pick(
                            "管理员密码（已保存，留空不修改）",
                            "Password (saved; leave blank to keep)",
                        )
                    } else {
                        pick("管理员密码", "Admin Password")
                    },
                    self.password_box(
                        "set-admin-pw-eye",
                        &self.inputs.admin_password,
                        None,
                        theme,
                        window,
                        cx,
                    ),
                    theme,
                ))
                .child(
                    btn(
                        "set-pw-login",
                        if self.settings_logging_in {
                            pick("登录中…", "Signing in…")
                        } else {
                            pick("登录并测试", "Log In & Test")
                        },
                        Some(IconName::Key),
                        ButtonVariant::Default,
                        false,
                        self.settings_logging_in,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.settings_logging_in {
                            this.login_admin_flow(cx);
                        }
                    })),
                ),
        );

        // Judge Tokens management
        c = c.child(divider(theme)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(pick("判题令牌列表", "Judge Tokens")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(self.input_box(
                            &self.inputs.token_name,
                            Some(190.0),
                            theme,
                            window,
                            cx,
                        ))
                        .child(
                            btn(
                                "set-create-tok",
                                if self.settings_creating_token {
                                    pick("创建中…", "Creating…")
                                } else {
                                    pick("创建令牌", "Create Token")
                                },
                                Some(IconName::Plus),
                                ButtonVariant::Default,
                                false,
                                !logged_in || self.settings_creating_token,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if logged_in && !this.settings_creating_token {
                                        this.create_token_flow(cx);
                                    }
                                },
                            )),
                        )
                        .child(
                            btn(
                                "set-refresh-toks",
                                pick("刷新", "Refresh"),
                                Some(IconName::Refresh),
                                ButtonVariant::Default,
                                false,
                                !logged_in || self.tokens_loading,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if logged_in && !this.tokens_loading {
                                        this.refresh_tokens(false, cx);
                                    }
                                },
                            )),
                        ),
                ),
        );

        if let Some(raw_tok) = &self.created_raw_token {
            let copy_val = raw_tok.clone();
            c = c.child(
                div()
                    .p(px(10.0))
                    .rounded(px(9.0))
                    .bg(theme.ok_soft)
                    .border_1()
                    .border_color(theme.ok.opacity(0.35))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.0))
                            .truncate()
                            .child(format!(
                                "{} {raw_tok}",
                                pick("新令牌（仅显示一次）：", "New token (shown once):")
                            )),
                    )
                    .child(
                        btn(
                            "set-copy-new-tok",
                            pick("复制", "Copy"),
                            Some(IconName::Copy),
                            ButtonVariant::Default,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_text(
                                copy_val.clone(),
                                pick("令牌已复制", "Token copied"),
                                cx,
                            );
                        })),
                    ),
            );
        }

        if !self.tokens_error.is_empty() {
            c = c.child(banner_box(
                IconName::Alert,
                self.tokens_error.clone(),
                Tone::Warn,
                theme,
            ));
        }

        if !self.tokens.is_empty() {
            let mut list = div()
                .flex()
                .flex_col()
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden();
            for (idx, tok) in self.tokens.iter().cloned().enumerate() {
                let revoked = !tok.is_active;
                let tok_revoke = tok.clone();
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
                            .flex()
                            .flex_col()
                            .min_w(px(0.0))
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .child(tok.name.clone()),
                                    )
                                    .child(badge(
                                        if revoked {
                                            pick("已撤销", "Revoked")
                                        } else {
                                            pick("有效", "Active")
                                        },
                                        if revoked { Tone::Neutral } else { Tone::Ok },
                                        theme,
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_color(theme.text_3))
                                    .child(format!(
                                        "{}… · {} {} · {} {}",
                                        tok.token_prefix,
                                        pick("创建", "Created"),
                                        format_timestamp(Some(&tok.created_at)),
                                        pick("最近使用", "Last used"),
                                        format_timestamp(tok.last_used_at.as_deref())
                                    )),
                            ),
                    )
                    .child(
                        btn(
                            ("set-tok-rev", idx),
                            pick("撤销", "Revoke"),
                            None,
                            ButtonVariant::GhostDanger,
                            true,
                            revoked,
                            theme,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                if !revoked {
                                    this.revoke_token_flow(tok_revoke.clone(), window, cx);
                                }
                            },
                        )),
                    );
                if idx > 0 {
                    row = row.border_t_1().border_color(theme.border);
                }
                list = list.child(row);
            }
            c = c.child(list);
        }

        c
    }

    fn render_settings_judge_master(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let inst = self.judge_instances;
        let conc = self.judge_concurrency;
        card(theme)
            .child(section_head(
                Some(IconName::Server),
                pick("主控端连接", "Master Connection"),
                theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(self.field_col(
                        pick("主控端 API 地址", "Master API URL"),
                        self.input_box(&self.inputs.judge_server_url, None, theme, window, cx),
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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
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
                                            "set-jinst-dec",
                                            "−",
                                            None,
                                            ButtonVariant::Default,
                                            true,
                                            inst <= 1,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if this.judge_instances > 1 {
                                                    this.judge_instances -= 1;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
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
                                            "set-jinst-inc",
                                            "+",
                                            None,
                                            ButtonVariant::Default,
                                            true,
                                            inst >= 4,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if this.judge_instances < 4 {
                                                    this.judge_instances += 1;
                                                    cx.notify();
                                                }
                                            }),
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
                                            .text_size(px(12.0))
                                            .text_color(text_color(theme.text_2))
                                            .child(pick("单机并发", "Concurrency")),
                                    )
                                    .child(
                                        btn(
                                            "set-jconc-dec",
                                            "−",
                                            None,
                                            ButtonVariant::Default,
                                            true,
                                            conc <= 1,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if this.judge_concurrency > 1 {
                                                    this.judge_concurrency -= 1;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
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
                                            "set-jconc-inc",
                                            "+",
                                            None,
                                            ButtonVariant::Default,
                                            true,
                                            conc >= 8,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if this.judge_concurrency < 8 {
                                                    this.judge_concurrency += 1;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        btn(
                            "set-j-update-tok",
                            pick("更新令牌", "Update Token"),
                            Some(IconName::Key),
                            ButtonVariant::Default,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_add_judge(JudgeLocation::Local, cx);
                        })),
                    ),
            )
    }

    fn render_settings_data(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let data_dir = self
            .config
            .as_ref()
            .map(|c| c.data_dir.clone())
            .unwrap_or_default();
        let backup_dir = format!("{data_dir}/backups");
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let d_open = data_dir.clone();
        let b_open = backup_dir.clone();

        card(theme)
            .child(section_head(
                Some(IconName::Folder),
                pick("数据目录", "Data Storage"),
                theme,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .p(px(10.0))
                            .rounded(px(9.0))
                            .bg(theme.subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(text_color(theme.text_3))
                                            .child(pick("配置与编排目录", "Config & Compose Dir")),
                                    )
                                    .child(div().text_size(px(12.0)).truncate().child(data_dir)),
                            )
                            .child(
                                btn(
                                    "set-data-open",
                                    pick("打开", "Open"),
                                    Some(IconName::External),
                                    ButtonVariant::Default,
                                    true,
                                    d_open.is_empty(),
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if !d_open.is_empty() {
                                            this.open_path(d_open.clone(), cx);
                                        }
                                    },
                                )),
                            ),
                    )
                    .when(is_server, |this| {
                        this.child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .p(px(10.0))
                                .rounded(px(9.0))
                                .bg(theme.subtle)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w(px(0.0))
                                        .flex_1()
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(text_color(theme.text_3))
                                                .child(pick("数据库备份目录", "Backup Directory")),
                                        )
                                        .child(
                                            div().text_size(px(12.0)).truncate().child(backup_dir),
                                        ),
                                )
                                .child(
                                    btn(
                                        "set-bk-open",
                                        pick("打开", "Open"),
                                        Some(IconName::External),
                                        ButtonVariant::Default,
                                        true,
                                        b_open.is_empty(),
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if !b_open.is_empty() {
                                                this.open_path(b_open.clone(), cx);
                                            }
                                        },
                                    )),
                                ),
                        )
                    }),
            )
            .child(divider(theme))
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
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_color(theme.danger))
                                    .child(pick("清除全部数据并重置", "Clear All Data & Reset")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(text_color(theme.text_3))
                                    .child(pick(
                                        "停止并删除容器、Docker 数据卷及本地配置/密钥/备份，然后从首启向导重新开始。",
                                        "Remove containers, Docker volumes, and local config/secrets/backups, then restart from the setup wizard.",
                                    )),
                            ),
                    )
                    .child(
                        btn(
                            "set-data-clear-all",
                            pick("清除数据并重新引导", "Clear Data & Reset"),
                            Some(IconName::Trash),
                            ButtonVariant::GhostDanger,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_all_data_flow(cx);
                        })),
                    ),
            )
    }

    fn render_settings_env_card(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let is_server = self.config.as_ref().map(|c| c.role) == Some(Role::Server);
        let services: &[&str] = if is_server {
            &["api", "rustfs", "judge", "postgres", "redis", "web"]
        } else {
            &["judge"]
        };
        let total_overrides: usize = self
            .config
            .as_ref()
            .map(|c| c.env_overrides.values().map(|m| m.len()).sum())
            .unwrap_or(0);
        let hover_bg = theme.hover;

        card(theme)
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
                            .child(section_head(
                                Some(IconName::FileCode),
                                pick("服务环境变量（Env 精确修改）", "Service Environment Variables"),
                                theme,
                            ))
                            .when(total_overrides > 0, |this| {
                                this.child(pill(
                                    pick(
                                        format!("已覆盖 {total_overrides} 项"),
                                        format!("{total_overrides} override(s)"),
                                    ),
                                    Tone::Info,
                                    false,
                                    theme,
                                ))
                            }),
                    )
                    .child(
                        btn(
                            "set-open-env-editor",
                            pick("打开 Env 编辑器", "Open Env Editor"),
                            Some(IconName::Sliders),
                            ButtonVariant::Primary,
                            true,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_env_editor(if is_server { "api" } else { "judge" }, cx);
                        })),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(text_color(theme.text_2))
                    .child(pick(
                        "按服务精准查看、修改或粘贴导入 .env 覆盖配置（如 RUST_LOG、S3_*、SMTP_*、WEBAUTHN_*、JUDGE_*），并一键重建对应容器使其立即生效。",
                        "Inspect, override, or paste .env snippets per service (RUST_LOG, S3_*, SMTP_*, WEBAUTHN_*, JUDGE_*) and recreate only that container.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.0))
                    .children(services.iter().map(|svc| {
                        let count = self
                            .config
                            .as_ref()
                            .and_then(|c| c.env_overrides.get(*svc))
                            .map(|m| m.len())
                            .unwrap_or(0);
                        let svc_name = svc.to_string();
                        div()
                            .id(format!("set-env-chip-{svc}"))
                            .px(px(11.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(if count > 0 {
                                theme.brand_soft
                            } else {
                                theme.subtle
                            })
                            .border_1()
                            .border_color(if count > 0 {
                                theme.brand.opacity(0.45)
                            } else {
                                theme.border
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_env_editor(svc_name.clone(), cx);
                            }))
                            .child(icon(IconName::for_service(svc), 14.0, theme.brand))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("{} ({svc})", Self::service_label(svc))),
                            )
                            .when(count > 0, |this| {
                                this.child(badge(count.to_string(), Tone::Info, theme))
                            })
                    })),
            )
    }

    fn render_settings_version(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur_plat = self.settings_image_platform.clone();
        let (api_img, judge_img, web_img) = self.resolved_image_preview(cx);
        let ver_text = self.read_input(&self.inputs.version, cx);
        let ver_trimmed = ver_text.trim().to_string();
        let can_switch = !ver_trimmed.is_empty();
        let has_custom = !self
            .read_input(&self.inputs.custom_api, cx)
            .trim()
            .is_empty()
            || !self
                .read_input(&self.inputs.custom_judge, cx)
                .trim()
                .is_empty()
            || !self
                .read_input(&self.inputs.custom_web, cx)
                .trim()
                .is_empty();

        card(theme)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_head(
                        Some(IconName::Download),
                        pick("HGOJ 版本与镜像源", "HGOJ Version & Image Registry"),
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                btn(
                                    "set-ver-browse",
                                    if self.version_picker_open {
                                        pick("收起版本列表", "Hide List")
                                    } else {
                                        pick(
                                            format!("浏览版本 ({})", self.versions.len()),
                                            format!("Browse ({})", self.versions.len()),
                                        )
                                    },
                                    Some(if self.version_picker_open {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    }),
                                    ButtonVariant::Default,
                                    true,
                                    self.versions.is_empty(),
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.versions.is_empty() {
                                        this.version_picker_open = !this.version_picker_open;
                                        cx.notify();
                                    }
                                })),
                            )
                            .child(
                                btn(
                                    "set-ver-refresh",
                                    if self.versions_loading {
                                        pick("刷新中…", "Loading…")
                                    } else {
                                        pick("刷新列表", "Refresh")
                                    },
                                    Some(IconName::Refresh),
                                    ButtonVariant::Default,
                                    true,
                                    self.versions_loading,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.versions_loading {
                                        this.load_versions(true, cx);
                                    }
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
                    .child(self.input_box(&self.inputs.version, None, theme, window, cx))
                    .child(
                        btn(
                            "set-switch-ver",
                            pick("切换并重启", "Switch & Restart"),
                            Some(IconName::Rotate),
                            ButtonVariant::Primary,
                            false,
                            !can_switch,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if can_switch {
                                this.switch_version_flow(ver_trimmed.clone(), window, cx);
                            }
                        })),
                    ),
            )
            .when(self.version_picker_open && !self.versions.is_empty(), |this| {
                this.child(self.render_version_picker_list("set", theme, cx))
            })
            .when(!self.versions_error.is_empty(), |this| {
                this.child(banner_box(
                    IconName::Alert,
                    self.versions_error.clone(),
                    Tone::Warn,
                    theme,
                ))
            })
            .child(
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
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(text_color(theme.text_2))
                                    .child(pick("快捷镜像源：", "Quick presets:")),
                            )
                            .child(
                                btn(
                                    "set-preset-mirror",
                                    "ghcr.hgoj.ac",
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.apply_mirror_preset(Some("ghcr.hgoj.ac/joewt"), cx);
                                })),
                            )
                            .child(
                                btn(
                                    "set-preset-ghcr",
                                    "ghcr.io",
                                    None,
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.apply_mirror_preset(Some("ghcr.io/joewt"), cx);
                                })),
                            )
                            .child(
                                btn(
                                    "set-preset-clear",
                                    pick("清空自定义", "Clear"),
                                    None,
                                    ButtonVariant::Ghost,
                                    true,
                                    !has_custom,
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if has_custom {
                                        this.apply_mirror_preset(None, cx);
                                    }
                                })),
                            ),
                    )
                    .child(
                        seg_container(theme)
                            .child(
                                seg_item(
                                    "set-plat-auto",
                                    pick("平台：自动", "Platform: Auto"),
                                    cur_plat.is_empty(),
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_image_platform.clear();
                                    cx.notify();
                                })),
                            )
                            .child(
                                seg_item(
                                    "set-plat-amd64",
                                    "linux/amd64",
                                    cur_plat == "linux/amd64",
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_image_platform = "linux/amd64".into();
                                    cx.notify();
                                })),
                            )
                            .child(
                                seg_item(
                                    "set-plat-arm64",
                                    "linux/arm64",
                                    cur_plat == "linux/arm64",
                                    theme,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_image_platform = "linux/arm64".into();
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(self.input_box(&self.inputs.custom_api, None, theme, window, cx))
                    .child(self.input_box(&self.inputs.custom_judge, None, theme, window, cx))
                    .child(self.input_box(&self.inputs.custom_web, None, theme, window, cx)),
            )
            .when(has_custom, |this| {
                this.child(banner_box(
                    IconName::Info,
                    pick(
                        "已设置自定义镜像，它们将覆盖默认版本标签对应的 GHCR 镜像；修改后请保存并重启。",
                        "Custom images override default tag references; save and restart to apply.",
                    ),
                    Tone::Info,
                    theme,
                ))
            })
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme.subtle)
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .text_size(px(11.5))
                    .text_color(text_color(theme.text_2))
                    .child(format!("API:   {api_img}"))
                    .child(format!("Judge: {judge_img}"))
                    .child(format!("Web:   {web_img}")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(kv_tile(
                        "HGOJ Deploy",
                        format!("v{} (GPUI)", env!("CARGO_PKG_VERSION")),
                        theme,
                    ))
                    .child(kv_tile(
                        pick("当前运行版本", "Active Tag"),
                        self.config
                            .as_ref()
                            .map(|c| c.image_tag.clone())
                            .unwrap_or_default(),
                        theme,
                    ))
                    .child(kv_tile(
                        pick("版本来源", "Catalog Source"),
                        if self.version_source.is_empty() {
                            "—".into()
                        } else {
                            self.version_source.clone()
                        },
                        theme,
                    )),
            )
    }

    fn render_settings_advanced(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let open = self.advanced_open;
        let tab = self.advanced_tab;
        let config_json = self
            .config
            .as_ref()
            .and_then(|c| serde_json::to_string_pretty(c).ok())
            .unwrap_or_else(|| "{}".into());

        let preview_text = match tab {
            AdvancedTab::ConfigJson => config_json,
            AdvancedTab::ComposeYaml => {
                if self.compose_preview_loading {
                    pick(
                        "正在生成 Docker Compose 预览…",
                        "Generating Docker Compose preview…",
                    )
                } else if !self.compose_preview_error.is_empty() {
                    self.compose_preview_error.clone()
                } else {
                    self.compose_preview.clone().unwrap_or_else(|| {
                        pick(
                            "点击加载 Compose YAML 预览",
                            "Click to load Compose YAML preview",
                        )
                    })
                }
            }
        };
        let copy_preview = preview_text.clone();

        card(theme)
            .child(
                div()
                    .id("set-adv-toggle")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.advanced_open = !this.advanced_open;
                        if this.advanced_open
                            && this.advanced_tab == AdvancedTab::ComposeYaml
                            && this.compose_preview.is_none()
                        {
                            this.load_compose_preview(cx);
                        }
                        cx.notify();
                    }))
                    .child(section_head(
                        Some(IconName::FileCode),
                        pick(
                            "高级（配置预览、Compose YAML、重跑向导与退出）",
                            "Advanced (Config JSON, Compose YAML, Wizard & Quit)",
                        ),
                        theme,
                    ))
                    .child(icon(
                        if open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        },
                        16.0,
                        theme.text_2,
                    )),
            )
            .when(open, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .pt(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    seg_container(theme)
                                        .child(
                                            seg_item(
                                                "adv-tab-json",
                                                "config.json",
                                                tab == AdvancedTab::ConfigJson,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.advanced_tab = AdvancedTab::ConfigJson;
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                        .child(
                                            seg_item(
                                                "adv-tab-compose",
                                                "docker-compose.yml",
                                                tab == AdvancedTab::ComposeYaml,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.advanced_tab = AdvancedTab::ComposeYaml;
                                                    this.load_compose_preview(cx);
                                                }),
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(px(6.0))
                                        .when(tab == AdvancedTab::ComposeYaml, |row| {
                                            row.child(
                                                btn(
                                                    "adv-refresh-yaml",
                                                    pick("刷新", "Refresh"),
                                                    Some(IconName::Refresh),
                                                    ButtonVariant::Default,
                                                    true,
                                                    self.compose_preview_loading,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.load_compose_preview(cx);
                                                })),
                                            )
                                        })
                                        .child(
                                            btn(
                                                "adv-copy-preview",
                                                pick("复制内容", "Copy"),
                                                Some(IconName::Copy),
                                                ButtonVariant::Default,
                                                true,
                                                false,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.copy_text(
                                                        copy_preview.clone(),
                                                        pick("预览内容已复制", "Preview copied"),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("adv-code-preview")
                                .w_full()
                                .max_h(px(260.0))
                                .overflow_y_scroll()
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(theme.term_bg_deep)
                                .border_1()
                                .border_color(theme.term_border)
                                .text_size(px(11.0))
                                .text_color(text_color(theme.term_text))
                                .child(preview_text),
                        )
                        .child(divider(theme))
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
                                        .gap(px(8.0))
                                        .child(
                                            btn(
                                                "adv-rerun-wizard",
                                                pick("重新运行初始化向导", "Re-run Setup Wizard"),
                                                Some(IconName::Sliders),
                                                ButtonVariant::Default,
                                                false,
                                                false,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.reset_wizard_flow(cx);
                                                }),
                                            ),
                                        )
                                        .child(
                                            btn(
                                                "adv-clear-all",
                                                pick("清除全部数据并重置", "Clear All Data"),
                                                Some(IconName::Trash),
                                                ButtonVariant::GhostDanger,
                                                false,
                                                false,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.clear_all_data_flow(cx);
                                                }),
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
                                                "adv-hide-win",
                                                pick("隐藏到后台", "Hide Window"),
                                                Some(IconName::Tray),
                                                ButtonVariant::Default,
                                                false,
                                                false,
                                                theme,
                                            )
                                            .on_click(cx.listener(|_, _, _, cx| cx.hide())),
                                        )
                                        .child(
                                            btn(
                                                "adv-quit",
                                                pick("退出应用", "Quit App"),
                                                Some(IconName::X),
                                                ButtonVariant::Danger,
                                                false,
                                                false,
                                                theme,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.quit_with_confirm(cx);
                                                }),
                                            ),
                                        ),
                                ),
                        ),
                )
            })
    }
}
