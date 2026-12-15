use super::super::*;
use crate::i18n::short_path;
use crate::icons::{icon, IconName};
use crate::ui::{banner_box, btn, card, section_head, text_color, ButtonVariant, Theme, Tone};

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight};

impl AppRoot {
    pub(super) fn render_backups(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let hover_bg = theme.hover;
        let backup_dir = self
            .config
            .as_ref()
            .map(|c| format!("{}/backups", c.data_dir))
            .unwrap_or_default();

        let mut page = div().flex().flex_col().gap(px(16.0)).w_full();

        // Top action bar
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
                                "共 {} 份数据库快照 · 存放于 {}",
                                self.backups.len(),
                                short_path(&backup_dir)
                            ),
                            format!(
                                "{} database snapshots · stored in {}",
                                self.backups.len(),
                                short_path(&backup_dir)
                            ),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(
                            btn(
                                "bk-create",
                                pick("创建备份", "Create Backup"),
                                Some(IconName::Save),
                                ButtonVariant::Primary,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.backup_now_flow(cx))),
                        )
                        .child(
                            btn(
                                "bk-restore-file",
                                pick("从文件恢复…", "Restore File…"),
                                Some(IconName::Restore),
                                ButtonVariant::Default,
                                false,
                                false,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.choose_backup_file(window, cx);
                                },
                            )),
                        )
                        .child(
                            btn(
                                "bk-open-dir",
                                pick("打开目录", "Open Folder"),
                                Some(IconName::Folder),
                                ButtonVariant::Default,
                                false,
                                backup_dir.is_empty(),
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !backup_dir.is_empty() {
                                        this.open_path(backup_dir.clone(), cx);
                                    }
                                },
                            )),
                        )
                        .child(
                            btn(
                                "bk-refresh",
                                pick("刷新", "Refresh"),
                                Some(IconName::Refresh),
                                ButtonVariant::Default,
                                false,
                                self.backups_loading,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.backups_loading {
                                    this.refresh_backups(cx);
                                }
                            })),
                        ),
                ),
        );

        if !self.backups_error.is_empty() {
            page = page.child(banner_box(
                IconName::Alert,
                self.backups_error.clone(),
                Tone::Danger,
                theme,
            ));
        }

        // Backups list card
        let mut bk_card = card(theme).child(section_head(
            Some(IconName::Archive),
            pick("备份列表", "Backup Snapshots"),
            theme,
        ));

        if self.backups.is_empty() {
            bk_card = bk_card.child(
                div()
                    .py(px(28.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .child(icon(IconName::Archive, 28.0, theme.text_3))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(text_color(theme.text_2))
                            .child(pick("暂无备份文件", "No backups yet")),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_color(theme.text_3))
                            .child(pick(
                                "建议在赛前导入题目完成后、升级版本前各创建一次快照。",
                                "Create a backup after importing contest problems and before upgrading HGOJ.",
                            )),
                    ),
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
                        .gap(px(12.0))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(text_color(theme.text_3))
                        .child(div().w(px(130.0)).child(pick("时间", "Created")))
                        .child(div().flex_1().child(pick("文件名", "Filename")))
                        .child(div().w(px(84.0)).child(pick("大小", "Size")))
                        .child(
                            div()
                                .w(px(210.0))
                                .text_right()
                                .child(pick("操作", "Actions")),
                        ),
                );
            for (idx, bk) in self.backups.iter().cloned().enumerate() {
                let bk_restore = bk.clone();
                let bk_delete = bk.clone();
                let bk_reveal = bk.path.clone();
                tbl = tbl.child(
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
                                .w(px(130.0))
                                .text_size(px(12.0))
                                .text_color(text_color(theme.text_2))
                                .child(bk.created_at.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(bk.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(text_color(theme.text_3))
                                        .truncate()
                                        .child(short_path(&bk.path)),
                                ),
                        )
                        .child(
                            div()
                                .w(px(84.0))
                                .text_size(px(12.0))
                                .text_color(text_color(theme.text_2))
                                .child(format_bytes(bk.size)),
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
                                        ("bk-reveal", idx),
                                        pick("定位", "Show"),
                                        Some(IconName::Folder),
                                        ButtonVariant::Default,
                                        true,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.reveal_path(bk_reveal.clone(), cx);
                                        },
                                    )),
                                )
                                .child(
                                    btn(
                                        ("bk-restore", idx),
                                        pick("恢复", "Restore"),
                                        Some(IconName::Restore),
                                        ButtonVariant::Default,
                                        true,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.restore_backup_flow(
                                                bk_restore.clone(),
                                                window,
                                                cx,
                                            );
                                        },
                                    )),
                                )
                                .child(
                                    btn(
                                        ("bk-delete", idx),
                                        pick("删除", "Delete"),
                                        Some(IconName::Trash),
                                        ButtonVariant::GhostDanger,
                                        true,
                                        false,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.delete_backup_flow(bk_delete.clone(), cx);
                                        },
                                    )),
                                ),
                        ),
                );
            }
            bk_card = bk_card.child(tbl);
        }

        page = page.child(bk_card);

        // Danger / Restore Notes
        page = page.child(
            div()
                .p(px(16.0))
                .rounded(px(14.0))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.danger.opacity(0.3))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_color(theme.danger))
                        .child(icon(IconName::Alert, 15.0, theme.danger))
                        .child(pick("恢复注意事项", "Restore Notes")),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(text_color(theme.text_2))
                        .child(pick(
                            "• 恢复会覆盖当前 PostgreSQL 数据库中的全部比赛、用户与提交记录，请先确认目标备份无误。\n• 恢复过程中请勿关闭应用或强制停止 Docker 容器。\n• 数据库备份不包含测试数据卷（problem_data），如需迁移整机请同时打包数据卷。",
                            "• Restoring overwrites all contests, users, and submissions in PostgreSQL.\n• Do not close the app or stop Docker while a restore is in progress.\n• SQL backups do not include the problem_data volume.",
                        )),
                ),
        );

        page.into_any_element()
    }
}
