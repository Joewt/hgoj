use super::super::*;
use crate::i18n::{doctor_detail, doctor_label, error_with_detail, level_text};
use crate::icons::{icon, IconName};
use crate::ui::{
    badge, banner_box, brand_mark, btn, divider, pill, seg_container, seg_item, switch_toggle,
    text_color, ButtonVariant, Theme, Tone,
};

use gpui::{div, prelude::*, px, rgb, AnyElement, Context, Div, FontWeight, Window};
use hgoj_deploy_core::models::CheckLevel;

impl AppRoot {
    pub(super) fn render_wizard(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let step = self.wizard.step;
        let is_server = self.wizard.role == Role::Server;
        let steps = [
            (1u8, pick("环境检查", "Environment")),
            (
                2u8,
                if is_server {
                    pick("基本设置", "Basic Setup")
                } else {
                    pick("连接主控端", "Connect Master")
                },
            ),
            (
                3u8,
                if is_server {
                    pick("准备启动", "Launch Stack")
                } else {
                    pick("加入比赛", "Join Contest")
                },
            ),
        ];

        let (theme_icon, theme_label) = match self.theme_mode {
            ThemeMode::System => (IconName::Monitor, pick("系统", "System")),
            ThemeMode::Dark => (IconName::Moon, pick("深色", "Dark")),
            ThemeMode::Light => (IconName::Sun, pick("浅色", "Light")),
        };
        let lang_label = match lang() {
            Lang::Zh => "EN",
            Lang::En => "中文",
        };
        let hover_bg = theme.hover;

        let rail = div()
            .w(px(210.0))
            .flex_none()
            .h_full()
            .p(px(20.0))
            .bg(theme.subtle)
            .border_r_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap(px(20.0))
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
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("HGOJ Deploy"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_color(theme.text_3))
                                    .child(pick("首次启动初始化", "Initial Setup")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(steps.into_iter().map(|(num, label)| {
                        let done = step > num || (num == 3 && self.wizard.done);
                        let active = step == num && !done;
                        let circle_bg = if done {
                            theme.ok
                        } else if active {
                            theme.brand
                        } else {
                            theme.surface
                        };
                        let circle_fg = if done || active {
                            rgb(0xffffff)
                        } else {
                            theme.text_3
                        };
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(circle_bg)
                                    .border_1()
                                    .border_color(if done || active {
                                        circle_bg
                                    } else {
                                        theme.border_strong
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_color(circle_fg))
                                    .when(done, |this| {
                                        this.child(icon(IconName::Check, 12.0, rgb(0xffffff)))
                                    })
                                    .when(!done, |this| this.child(num.to_string())),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(text_color(if active {
                                        theme.brand
                                    } else if done {
                                        theme.text
                                    } else {
                                        theme.text_2
                                    }))
                                    .child(label),
                            )
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("wiz-theme")
                            .flex_1()
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.0))
                            .text_color(text_color(theme.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_theme_mode(cx)))
                            .child(icon(theme_icon, 13.0, theme.text_2))
                            .child(theme_label),
                    )
                    .child(
                        div()
                            .id("wiz-lang")
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(11.0))
                            .text_color(text_color(theme.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_language(cx)))
                            .child(icon(IconName::Globe, 12.0, theme.text_2))
                            .child(lang_label),
                    ),
            );

        let body = match step {
            1 => self.render_wizard_step1(theme, cx),
            2 => self.render_wizard_step2(theme, window, cx),
            _ => self.render_wizard_step3(theme, cx),
        };
        let footer = self.render_wizard_footer(theme, cx);

        div()
            .size_full()
            .bg(theme.canvas)
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .child(
                div()
                    .w(px(860.0))
                    .h(px(660.0))
                    .max_w_full()
                    .max_h_full()
                    .rounded(px(16.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .child(rail)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("wizard-scroll")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .p(px(24.0))
                                    .child(body),
                            )
                            .child(divider(theme))
                            .child(footer),
                    ),
            )
            .into_any_element()
    }

    fn render_wizard_step1(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let role = self.wizard.role;
        let role_card =
            |id: &'static str, target: Role, ic: IconName, title: String, desc: String| {
                let selected = role == target;
                let border = if selected { theme.brand } else { theme.border };
                let bg = if selected {
                    theme.brand_soft
                } else {
                    theme.surface
                };
                let hover = if selected {
                    theme.brand_soft
                } else {
                    theme.hover
                };
                div()
                    .id(id)
                    .flex_1()
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.wizard.role = target;
                        this.wizard.validation_error.clear();
                        cx.notify();
                    }))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(10.0))
                    .child(div().mt(px(2.0)).child(icon(
                        ic,
                        18.0,
                        if selected { theme.brand } else { theme.text_2 },
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_color(if selected {
                                        theme.brand
                                    } else {
                                        theme.text
                                    }))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(text_color(theme.text_2))
                                    .child(desc),
                            ),
                    )
            };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(pick("环境检查", "Environment Check")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(text_color(theme.text_2))
                            .child(pick(
                                "选择本机角色并确认 Docker 等运行条件",
                                "Choose this machine's role and verify Docker prerequisites",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(role_card(
                        "wiz-role-server",
                        Role::Server,
                        IconName::Server,
                        pick("主控端", "Master Server"),
                        pick(
                            "运行比赛网站、数据库与 API；可同时开启本机判题",
                            "Runs web, database & API; optional local judge worker",
                        ),
                    ))
                    .child(role_card(
                        "wiz-role-judge",
                        Role::Judge,
                        IconName::Judge,
                        pick("判题机", "Judge Worker"),
                        pick(
                            "只运行判题容器，主动出站连接已有主控端，无需开端口",
                            "Runs judge container only; connects outbound to an existing master",
                        ),
                    )),
            )
            .when(!self.wizard.checks_error.is_empty(), |this| {
                this.child(banner_box(
                    IconName::Alert,
                    self.wizard.checks_error.clone(),
                    Tone::Danger,
                    theme,
                ))
            })
            .when(self.wizard.checks_loading, |this| {
                this.child(
                    div()
                        .py(px(16.0))
                        .text_size(px(12.5))
                        .text_color(text_color(theme.text_2))
                        .child(pick(
                            "正在检测 Docker 与系统资源…",
                            "Checking Docker and system resources…",
                        )),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .children(self.wizard.checks.iter().enumerate().map(|(i, check)| {
                        let (tone, ic) = match check.level {
                            CheckLevel::Ok => (Tone::Ok, IconName::Check),
                            CheckLevel::Warn => (Tone::Warn, IconName::Alert),
                            CheckLevel::Error => (Tone::Danger, IconName::X),
                        };
                        let mut row = div()
                            .px(px(14.0))
                            .py(px(11.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .gap(px(10.0))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(div().mt(px(2.0)).child(icon(
                                        ic,
                                        15.0,
                                        theme.tone(tone),
                                    )))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(doctor_label(check)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(text_color(theme.text_2))
                                                    .child(doctor_detail(check)),
                                            ),
                                    ),
                            )
                            .child(badge(level_text(&check.level), tone, theme));
                        if i > 0 {
                            row = row.border_t_1().border_color(theme.border);
                        }
                        row
                    })),
            )
    }

    fn render_wizard_step2(&self, theme: &Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let is_server = self.wizard.role == Role::Server;
        let (api_img, judge_img, web_img) = self.resolved_image_preview(cx);
        let cur_plat = self.wizard.image_platform.clone();

        let mut content = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if is_server {
                                pick("基本设置", "Basic Setup")
                            } else {
                                pick("连接主控端", "Connect to Master")
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(text_color(theme.text_2))
                            .child(if is_server {
                                pick(
                                    "设置访问端口、管理员账号、HGOJ 版本与本机判题",
                                    "Configure port, administrator account, HGOJ version, and local judge",
                                )
                            } else {
                                pick(
                                    "填入主控端地址、判题令牌与并发配置",
                                    "Enter master address, judge token, and concurrency",
                                )
                            }),
                    ),
            );

        if is_server {
            let port_hint = self.wizard.port_check.as_ref().map(|c| {
                (
                    c.available,
                    port_reason_text(&c.reason_code, &c.reason, &c.reason_params),
                )
            });
            let local_conc = self.wizard.local_concurrency;
            let auto_local = self.wizard.auto_local_judge;

            content = content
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
                                                "wiz-check-port",
                                                if self.wizard.port_checking {
                                                    pick("检测中", "…")
                                                } else {
                                                    pick("检测", "Check")
                                                },
                                                None,
                                                ButtonVariant::Default,
                                                false,
                                                self.wizard.port_checking,
                                                theme,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if !this.wizard.port_checking {
                                                    let _ = this.wizard_check_port(cx);
                                                }
                                            })),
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
                            pick("数据目录", "Data Directory"),
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(self.input_box(
                                    &self.inputs.data_dir,
                                    None,
                                    theme,
                                    window,
                                    cx,
                                ))
                                .child(
                                    btn(
                                        "wiz-choose-dir",
                                        pick("更改", "Browse"),
                                        Some(IconName::Folder),
                                        ButtonVariant::Default,
                                        false,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.choose_data_dir(window, cx);
                                    })),
                                ),
                            theme,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(12.0))
                        .child(self.field_col(
                            pick("管理员用户名", "Admin Username"),
                            self.input_box(&self.inputs.admin_username, None, theme, window, cx),
                            theme,
                        ))
                        .child(self.field_col(
                            pick("管理员邮箱", "Admin Email"),
                            self.input_box(&self.inputs.admin_email, None, theme, window, cx),
                            theme,
                        )),
                )
                .child(self.field_col(
                    pick("管理员初始密码（至少 8 位）", "Admin Initial Password (min 8 chars)"),
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(self.password_box(
                            "wiz-pw-eye",
                            &self.inputs.admin_password,
                            None,
                            theme,
                            window,
                            cx,
                        ))
                        .child(
                            btn(
                                "wiz-pw-gen",
                                pick("生成", "Generate"),
                                Some(IconName::Refresh),
                                ButtonVariant::Default,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let pw = Self::generate_password();
                                this.set_input(&this.inputs.admin_password.clone(), pw, cx);
                                this.inputs
                                    .admin_password
                                    .update(cx, |input, cx| input.set_secure(false, cx));
                                cx.notify();
                            })),
                        )
                        .child(
                            btn(
                                "wiz-pw-copy",
                                pick("复制", "Copy"),
                                Some(IconName::Copy),
                                ButtonVariant::Default,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let pw = this.read_input(&this.inputs.admin_password, cx);
                                this.copy_text(
                                    pw,
                                    pick("管理员密码已复制", "Admin password copied"),
                                    cx,
                                );
                            })),
                        ),
                    theme,
                ))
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
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(pick(
                                                    "启动后自动添加 1 台本机判题机",
                                                    "Auto-start 1 local judge worker",
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(text_color(theme.text_2))
                                                .child(pick(
                                                    "使用 bootstrap 令牌自动接入，开箱即可判题",
                                                    "Connects automatically via bootstrap token — ready to judge immediately",
                                                )),
                                        ),
                                )
                                .child(
                                    switch_toggle("wiz-auto-judge", auto_local, theme).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.wizard.auto_local_judge =
                                                !this.wizard.auto_local_judge;
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        )
                        .when(auto_local, |this| {
                            this.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .pt(px(4.0))
                                    .border_t_1()
                                    .border_color(theme.border)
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
                                                    .child(pick("本机并发数", "Local Concurrency")),
                                            )
                                            .child(
                                                btn(
                                                    "wiz-conc-dec",
                                                    "−",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    local_conc <= 1,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.wizard.local_concurrency > 1 {
                                                        this.wizard.local_concurrency -= 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .w(px(26.0))
                                                    .text_center()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(local_conc.to_string()),
                                            )
                                            .child(
                                                btn(
                                                    "wiz-conc-inc",
                                                    "+",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    local_conc >= 8,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.wizard.local_concurrency < 8 {
                                                        this.wizard.local_concurrency += 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            ),
                                    )
                                    .child(pill(
                                        pick(
                                            format!("{local_conc} 判题位 · 约 {} GB", local_conc * 2),
                                            format!("{local_conc} slots · ~{} GB", local_conc * 2),
                                        ),
                                        Tone::Info,
                                        false,
                                        theme,
                                    )),
                            )
                        }),
                );
        } else {
            let judge_conc = self.wizard.judge_concurrency;
            content =
                content
                    .child(self.field_col(
                        pick("主控端 API 地址", "Master Server API URL"),
                        self.input_box(&self.inputs.judge_server_url, None, theme, window, cx),
                        theme,
                    ))
                    .child(self.field_col(
                        pick("判题令牌", "Judge Token"),
                        self.password_box(
                            "wiz-jtok-eye",
                            &self.inputs.judge_token,
                            None,
                            theme,
                            window,
                            cx,
                        ),
                        theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .gap(px(12.0))
                            .child(self.field_col(
                                pick("本机判题名称", "Judge Display Name"),
                                self.input_box(&self.inputs.judge_name, None, theme, window, cx),
                                theme,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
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
                                            .gap(px(6.0))
                                            .child(
                                                btn(
                                                    "wiz-jconc-dec",
                                                    "−",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    judge_conc <= 1,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.wizard.judge_concurrency > 1 {
                                                        this.wizard.judge_concurrency -= 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .w(px(28.0))
                                                    .text_center()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(judge_conc.to_string()),
                                            )
                                            .child(
                                                btn(
                                                    "wiz-jconc-inc",
                                                    "+",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    judge_conc >= 8,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.wizard.judge_concurrency < 8 {
                                                        this.wizard.judge_concurrency += 1;
                                                        cx.notify();
                                                    }
                                                })),
                                            ),
                                    ),
                            ),
                    );
        }

        // Version & Custom Images section (shared)
        content = content.child(
            div()
                .p(px(12.0))
                .rounded(px(10.0))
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
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(pick("HGOJ 版本与镜像", "HGOJ Version & Images")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(
                                    btn(
                                        "wiz-ver-toggle",
                                        if self.version_picker_open {
                                            pick("收起列表", "Hide List")
                                        } else {
                                            pick(
                                                format!("选择版本 ({})", self.versions.len()),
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
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if !this.versions.is_empty() {
                                                this.version_picker_open =
                                                    !this.version_picker_open;
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                                .child(
                                    btn(
                                        "wiz-ver-refresh",
                                        if self.versions_loading {
                                            pick("刷新中…", "Loading…")
                                        } else {
                                            pick("刷新", "Refresh")
                                        },
                                        Some(IconName::Refresh),
                                        ButtonVariant::Default,
                                        true,
                                        self.versions_loading,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if !this.versions_loading {
                                                this.load_versions(true, cx);
                                            }
                                        },
                                    )),
                                ),
                        ),
                )
                .child(self.input_box(&self.inputs.version, None, theme, window, cx))
                .when(
                    self.version_picker_open && !self.versions.is_empty(),
                    |this| this.child(self.render_version_picker_list("wiz", theme, cx)),
                )
                .child(
                    div()
                        .id("wiz-custom-toggle")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.0))
                        .text_color(text_color(theme.brand))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.wizard_custom_open = !this.wizard_custom_open;
                            cx.notify();
                        }))
                        .child(icon(
                            if self.wizard_custom_open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            },
                            14.0,
                            theme.brand,
                        ))
                        .child(pick(
                            "自定义镜像 / 国内镜像站 / 镜像平台（可选）",
                            "Custom images / Mirror / Platform (optional)",
                        )),
                )
                .when(self.wizard_custom_open, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .pt(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(6.0))
                                            .child(
                                                btn(
                                                    "wiz-preset-mirror",
                                                    "ghcr.hgoj.ac",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    false,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.apply_mirror_preset(
                                                        Some("ghcr.hgoj.ac/joewt"),
                                                        cx,
                                                    );
                                                })),
                                            )
                                            .child(
                                                btn(
                                                    "wiz-preset-ghcr",
                                                    "ghcr.io",
                                                    None,
                                                    ButtonVariant::Default,
                                                    true,
                                                    false,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.apply_mirror_preset(
                                                        Some("ghcr.io/joewt"),
                                                        cx,
                                                    );
                                                })),
                                            )
                                            .child(
                                                btn(
                                                    "wiz-preset-clear",
                                                    pick("清空", "Clear"),
                                                    None,
                                                    ButtonVariant::Ghost,
                                                    true,
                                                    false,
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.apply_mirror_preset(None, cx);
                                                })),
                                            ),
                                    )
                                    .child(
                                        seg_container(theme)
                                            .child(
                                                seg_item(
                                                    "wiz-plat-auto",
                                                    pick("自动", "Auto"),
                                                    cur_plat.is_empty(),
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.wizard.image_platform.clear();
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                seg_item(
                                                    "wiz-plat-amd64",
                                                    "amd64",
                                                    cur_plat == "linux/amd64",
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.wizard.image_platform =
                                                        "linux/amd64".into();
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                seg_item(
                                                    "wiz-plat-arm64",
                                                    "arm64",
                                                    cur_plat == "linux/arm64",
                                                    theme,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.wizard.image_platform =
                                                        "linux/arm64".into();
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            )
                            .child(self.input_box(&self.inputs.custom_api, None, theme, window, cx))
                            .child(self.input_box(
                                &self.inputs.custom_judge,
                                None,
                                theme,
                                window,
                                cx,
                            ))
                            .child(self.input_box(
                                &self.inputs.custom_web,
                                None,
                                theme,
                                window,
                                cx,
                            )),
                    )
                })
                .child(
                    div()
                        .p(px(8.0))
                        .rounded(px(7.0))
                        .bg(theme.subtle)
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .text_size(px(11.0))
                        .text_color(text_color(theme.text_2))
                        .child(format!("API:   {api_img}"))
                        .child(format!("Judge: {judge_img}"))
                        .child(format!("Web:   {web_img}")),
                ),
        );

        if !self.wizard.validation_error.is_empty() {
            content = content.child(banner_box(
                IconName::Alert,
                self.wizard.validation_error.clone(),
                Tone::Danger,
                theme,
            ));
        }
        content
    }

    fn render_wizard_step3(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let steps = self.wizard_progress_steps();
        let total = steps.len().max(1);
        let pct = if self.wizard.done {
            100.0
        } else {
            ((self.wizard.progress_index as f32 + 0.5) / total as f32 * 100.0).clamp(8.0, 95.0)
        };
        let err_full = self.wizard.error.as_ref().map(error_with_detail);
        let start = self.creation_logs.len().saturating_sub(240);

        div()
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
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if self.wizard.done {
                                        pick("初始化完成", "Setup Complete")
                                    } else if self.wizard.error.is_some() {
                                        pick("启动失败", "Launch Failed")
                                    } else {
                                        pick(
                                            "正在准备并启动服务…",
                                            "Preparing & Launching Services…",
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(text_color(theme.text_2))
                                    .child(pick(
                                        format!("已用时 {}s", self.wizard.elapsed_secs),
                                        format!("Elapsed {}s", self.wizard.elapsed_secs),
                                    )),
                            ),
                    )
                    .child(pill(
                        if self.wizard.done {
                            pick("已就绪", "Ready")
                        } else if self.wizard.error.is_some() {
                            pick("失败", "Error")
                        } else {
                            pick("执行中", "Running")
                        },
                        if self.wizard.done {
                            Tone::Ok
                        } else if self.wizard.error.is_some() {
                            Tone::Danger
                        } else {
                            Tone::Info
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
                            .bg(if self.wizard.error.is_some() {
                                theme.danger
                            } else if self.wizard.done {
                                theme.ok
                            } else {
                                theme.brand
                            }),
                    ),
            )
            .child(div().flex().flex_col().gap(px(7.0)).children(
                steps.into_iter().enumerate().map(|(idx, label)| {
                    let done = self.wizard.done || idx < self.wizard.progress_index;
                    let err = self.wizard.error.is_some() && idx == self.wizard.progress_index;
                    let active = self.wizard.running && !done && idx == self.wizard.progress_index;
                    let (ic, color) = if err {
                        (IconName::X, theme.danger)
                    } else if done {
                        (IconName::Check, theme.ok)
                    } else if active {
                        (IconName::Clock, theme.brand)
                    } else {
                        (IconName::Clock, theme.text_3)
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
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(text_color(if err {
                                    theme.danger
                                } else if done || active {
                                    theme.text
                                } else {
                                    theme.text_3
                                }))
                                .child(label),
                        )
                }),
            ))
            .child(
                div()
                    .id("wizard-log-box")
                    .track_scroll(&self.wizard_log_scroll)
                    .w_full()
                    .h(px(240.0))
                    .overflow_y_scroll()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme.term_bg_deep)
                    .border_1()
                    .border_color(theme.term_border)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .when(self.creation_logs.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(text_color(theme.term_muted))
                                .child(pick("等待 Docker 输出…", "Waiting for Docker output…")),
                        )
                    })
                    .children(self.creation_logs[start..].iter().map(|entry| {
                        div()
                            .text_size(px(11.0))
                            .text_color(text_color(theme.term_text))
                            .child(entry.display())
                    })),
            )
            .when_some(err_full, |this, err| {
                let copy_val = err.clone();
                this.child(
                    div()
                        .p(px(11.0))
                        .rounded(px(10.0))
                        .bg(theme.danger_soft)
                        .border_1()
                        .border_color(theme.danger.opacity(0.3))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(text_color(theme.danger))
                                .child(err),
                        )
                        .child(
                            div().flex().flex_row().justify_end().child(
                                btn(
                                    "wiz-copy-err",
                                    pick("复制错误信息", "Copy Error"),
                                    Some(IconName::Copy),
                                    ButtonVariant::Default,
                                    true,
                                    false,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.copy_text(
                                            copy_val.clone(),
                                            pick("错误信息已复制", "Error copied"),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                        ),
                )
            })
    }

    fn render_wizard_footer(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let step = self.wizard.step;
        let has_blocking_error = self
            .wizard
            .checks
            .iter()
            .any(|c| c.level == CheckLevel::Error && (c.id == "docker" || c.id == "compose"));

        let mut left = div().flex().flex_row().items_center().gap(px(8.0));
        let mut right = div().flex().flex_row().items_center().gap(px(8.0));

        match step {
            1 => {
                left = left.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(text_color(theme.text_3))
                        .child(pick(
                            "检查在启动时自动执行",
                            "Checks run automatically on startup",
                        )),
                );
                right = right
                    .child(
                        btn(
                            "wiz-recheck",
                            pick("重新检测", "Recheck"),
                            Some(IconName::Refresh),
                            ButtonVariant::Default,
                            false,
                            self.wizard.checks_loading,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.wizard.checks_loading {
                                this.wizard_load_checks(cx);
                            }
                        })),
                    )
                    .child(
                        btn(
                            "wiz-next-1",
                            pick("下一步", "Next"),
                            Some(IconName::Arrow),
                            ButtonVariant::Primary,
                            false,
                            has_blocking_error,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !has_blocking_error {
                                this.wizard.step = 2;
                                if this.wizard.role == Role::Server {
                                    let _ = this.wizard_check_port(cx);
                                }
                                cx.notify();
                            }
                        })),
                    );
            }
            2 => {
                left = left.child(
                    btn(
                        "wiz-back-2",
                        pick("上一步", "Back"),
                        None,
                        ButtonVariant::Default,
                        false,
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.wizard.step = 1;
                        this.version_picker_open = false;
                        cx.notify();
                    })),
                );
                right = right.child(
                    btn(
                        "wiz-launch",
                        if self.wizard.role == Role::Server {
                            pick("开始启动", "Launch Contest Stack")
                        } else {
                            pick("连接并启动", "Connect & Start")
                        },
                        Some(IconName::Play),
                        ButtonVariant::Primary,
                        false,
                        self.wizard.port_checking,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.wizard.port_checking {
                            this.wizard_start(cx);
                        }
                    })),
                );
            }
            _ => {
                if !self.wizard.running && !self.wizard.done {
                    left = left.child(
                        btn(
                            "wiz-back-3",
                            pick("返回修改", "Back to Edit"),
                            None,
                            ButtonVariant::Default,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.wizard.step = 2;
                            this.wizard.error = None;
                            cx.notify();
                        })),
                    );
                }
                if self.wizard.done {
                    right = right.child(
                        btn(
                            "wiz-enter",
                            pick("进入控制台", "Open Console"),
                            Some(IconName::Arrow),
                            ButtonVariant::Primary,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(config) = &mut this.config {
                                config.wizard_completed = true;
                            }
                            this.view = ViewId::Overview;
                            cx.notify();
                        })),
                    );
                } else if !self.wizard.running {
                    right = right.child(
                        btn(
                            "wiz-retry-3",
                            pick("重试", "Retry"),
                            Some(IconName::Refresh),
                            ButtonVariant::Primary,
                            false,
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.wizard_start(cx))),
                    );
                }
            }
        }

        div()
            .px(px(24.0))
            .py(px(14.0))
            .bg(theme.surface)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(left)
            .child(right)
    }
}
