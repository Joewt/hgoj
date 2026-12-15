use gpui::{
    div, prelude::*, px, rgb, rgba, Div, FontWeight, Global, Hsla, Rgba, SharedString, Stateful,
    Window, WindowAppearance,
};
use hgoj_deploy_core::models::ThemeMode;

use crate::icons::{icon, IconName};

#[derive(Clone, Copy, Default)]
pub struct UiThemeGlobal {
    pub mode: ThemeMode,
}

impl Global for UiThemeGlobal {}

pub fn is_dark(mode: ThemeMode, window: &Window) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    }
}

#[derive(Clone)]
pub struct Theme {
    pub dark: bool,
    pub canvas: Rgba,
    pub surface: Rgba,
    pub subtle: Rgba,
    pub hover: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub text_2: Rgba,
    pub text_3: Rgba,
    pub brand: Rgba,
    pub brand_hover: Rgba,
    pub brand_soft: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    pub warn: Rgba,
    pub warn_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub overlay: Rgba,
    pub term_bg: Rgba,
    pub term_bg_deep: Rgba,
    pub term_border: Rgba,
    pub term_text: Rgba,
    pub term_muted: Rgba,
}

impl Theme {
    pub fn resolve(mode: ThemeMode, window: &Window) -> Self {
        let dark = is_dark(mode, window);
        if dark {
            Self {
                dark: true,
                canvas: rgb(0x0b0f19),
                surface: rgb(0x111827),
                subtle: rgb(0x1e293b),
                hover: rgb(0x1a2333),
                border: rgb(0x273244),
                border_strong: rgb(0x334155),
                text: rgb(0xf1f5f9),
                text_2: rgb(0x94a3b8),
                text_3: rgb(0x64748b),
                brand: rgb(0x3b82f6),
                brand_hover: rgb(0x60a5fa),
                brand_soft: rgba(0x3b82f624),
                ok: rgb(0x4ade80),
                ok_soft: rgba(0x4ade8024),
                warn: rgb(0xfbbf24),
                warn_soft: rgba(0xfbbf2424),
                danger: rgb(0xf87171),
                danger_soft: rgba(0xf8717124),
                overlay: rgba(0x020617a6),
                term_bg: rgb(0x0b1019),
                term_bg_deep: rgb(0x070b12),
                term_border: rgb(0x1e293b),
                term_text: rgb(0xcbd5e1),
                term_muted: rgb(0x64748b),
            }
        } else {
            Self {
                dark: false,
                canvas: rgb(0xf8fafc),
                surface: rgb(0xffffff),
                subtle: rgb(0xf1f5f9),
                hover: rgb(0xf1f5f9),
                border: rgb(0xe2e8f0),
                border_strong: rgb(0xcbd5e1),
                text: rgb(0x0f172a),
                text_2: rgb(0x64748b),
                text_3: rgb(0x94a3b8),
                brand: rgb(0x2563eb),
                brand_hover: rgb(0x1d4ed8),
                brand_soft: rgba(0x2563eb1a),
                ok: rgb(0x16a34a),
                ok_soft: rgba(0x16a34a1a),
                warn: rgb(0xd97706),
                warn_soft: rgba(0xd977061a),
                danger: rgb(0xdc2626),
                danger_soft: rgba(0xdc26261a),
                overlay: rgba(0x0f172a73),
                term_bg: rgb(0x0f172a),
                term_bg_deep: rgb(0x0b1019),
                term_border: rgb(0x1e293b),
                term_text: rgb(0xcbd5e1),
                term_muted: rgb(0x64748b),
            }
        }
    }

    pub fn tone(&self, tone: Tone) -> Rgba {
        match tone {
            Tone::Neutral => self.text_2,
            Tone::Ok => self.ok,
            Tone::Warn => self.warn,
            Tone::Danger => self.danger,
            Tone::Info => self.brand,
        }
    }

    pub fn tone_soft(&self, tone: Tone) -> Rgba {
        match tone {
            Tone::Neutral => self.subtle,
            Tone::Ok => self.ok_soft,
            Tone::Warn => self.warn_soft,
            Tone::Danger => self.danger_soft,
            Tone::Info => self.brand_soft,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Ok,
    Warn,
    Danger,
    Info,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Default,
    Primary,
    Danger,
    Ghost,
    GhostDanger,
}

pub fn text_color(color: Rgba) -> Hsla {
    color.into()
}

pub fn brand_mark(size_px: f32) -> Div {
    let font_size = (size_px * 0.52).round();
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded(px(10.0))
        .bg(rgb(0x2563eb))
        .flex()
        .items_center()
        .justify_center()
        .text_color(text_color(rgb(0xffffff)))
        .text_size(px(font_size))
        .font_weight(FontWeight::BOLD)
        .shadow_sm()
        .child("H")
}

pub fn status_dot(tone: Tone, large: bool, theme: &Theme) -> Div {
    let color = theme.tone(tone);
    let halo = theme.tone_soft(tone);
    let outer = if large { 16.0 } else { 14.0 };
    let inner = if large { 9.0 } else { 7.5 };
    div()
        .w(px(outer))
        .h(px(outer))
        .flex_none()
        .rounded_full()
        .bg(halo)
        .flex()
        .items_center()
        .justify_center()
        .child(div().w(px(inner)).h(px(inner)).rounded_full().bg(color))
}

pub fn plain_dot(color: Rgba, size_px: f32) -> Div {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded_full()
        .bg(color)
}

pub fn pill(label: impl Into<SharedString>, tone: Tone, with_dot: bool, theme: &Theme) -> Div {
    let fg = theme.tone(tone);
    let bg = theme.tone_soft(tone);
    let mut el = div()
        .h(px(24.0))
        .px(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .rounded_full()
        .bg(bg)
        .text_color(text_color(fg))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap();
    if with_dot {
        el = el.child(plain_dot(fg, 6.5));
    }
    el.child(label.into())
}

pub fn badge(label: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    let fg = theme.tone(tone);
    let bg = theme.tone_soft(tone);
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded_full()
        .bg(bg)
        .text_color(text_color(fg))
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(label.into())
}

pub fn role_chip(label: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .h(px(20.0))
        .px(px(8.0))
        .rounded_full()
        .bg(theme.brand_soft)
        .text_color(text_color(theme.brand))
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .whitespace_nowrap()
        .child(label.into())
}

pub fn btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
    variant: ButtonVariant,
    sm: bool,
    disabled: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let (bg, hover_bg, fg, border) = match variant {
        ButtonVariant::Primary => (theme.brand, theme.brand_hover, rgb(0xffffff), theme.brand),
        ButtonVariant::Danger => (
            theme.danger,
            theme.danger.opacity(0.9),
            rgb(0xffffff),
            theme.danger,
        ),
        ButtonVariant::Ghost => (
            rgba(0x00000000),
            theme.hover,
            theme.text_2,
            rgba(0x00000000),
        ),
        ButtonVariant::GhostDanger => (
            rgba(0x00000000),
            theme.danger_soft,
            theme.danger,
            theme.danger_soft,
        ),
        ButtonVariant::Default => (theme.surface, theme.hover, theme.text, theme.border),
    };
    let mut el = div()
        .id(id)
        .h(px(if sm { 26.0 } else { 32.0 }))
        .px(px(if sm { 9.0 } else { 12.0 }))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(if sm { 5.0 } else { 6.0 }))
        .rounded(px(if sm { 6.0 } else { 8.0 }))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(text_color(fg))
        .text_size(px(if sm { 11.5 } else { 12.5 }))
        .font_weight(if matches!(variant, ButtonVariant::Primary) {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .whitespace_nowrap();

    if disabled {
        el = el.opacity(0.45).cursor_default();
    } else {
        el = el.cursor_pointer().hover(move |style| style.bg(hover_bg));
    }

    if let Some(name) = icon_name {
        el = el.child(icon(name, if sm { 13.0 } else { 14.0 }, fg));
    }
    el.child(label.into())
}

pub fn icon_btn(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    active: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let bg = if active {
        theme.subtle
    } else {
        rgba(0x00000000)
    };
    let fg = if active { theme.text } else { theme.text_2 };
    let hover_bg = theme.hover;
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .flex_none()
        .rounded(px(6.0))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(icon(name, 15.0, fg))
}

pub fn switch_toggle(
    id: impl Into<gpui::ElementId>,
    checked: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let track = if checked {
        theme.brand
    } else {
        theme.border_strong
    };
    div()
        .id(id)
        .w(px(36.0))
        .h(px(20.0))
        .p(px(2.0))
        .flex_none()
        .rounded_full()
        .bg(track)
        .flex()
        .flex_row()
        .items_center()
        .justify_start()
        .cursor_pointer()
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .ml(px(if checked { 16.0 } else { 0.0 }))
                .rounded_full()
                .bg(rgb(0xffffff))
                .shadow_sm(),
        )
}

pub fn seg_container(theme: &Theme) -> Div {
    div()
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(theme.subtle)
        .border_1()
        .border_color(theme.border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
}

pub fn seg_item(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let bg = if selected {
        theme.surface
    } else {
        rgba(0x00000000)
    };
    let fg = if selected { theme.text } else { theme.text_2 };
    let hover = if selected { theme.surface } else { theme.hover };
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(bg)
        .text_color(text_color(fg))
        .text_size(px(12.0))
        .font_weight(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into());
    if selected {
        el = el.shadow_sm();
    }
    el
}

pub fn card(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .p(px(16.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.0))
}

pub fn banner_box(
    icon_name: IconName,
    text: impl Into<SharedString>,
    tone: Tone,
    theme: &Theme,
) -> Div {
    let fg = theme.tone(tone);
    let bg = theme.tone_soft(tone);
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(9.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(fg.opacity(0.28))
        .bg(bg)
        .text_color(text_color(theme.text))
        .text_size(px(12.0))
        .child(icon(icon_name, 15.0, fg))
        .child(div().flex_1().min_w(px(0.0)).child(text.into()))
}

pub fn stat_card_icon(
    icon_name: IconName,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    unit: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(15.0))
        .min_w(px(160.0))
        .flex_1()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .text_color(text_color(theme.text_2))
                .text_size(px(12.0))
                .child(icon(icon_name, 14.0, theme.text_3))
                .child(title.into()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(4.0))
                .child(
                    div()
                        .text_color(text_color(theme.text))
                        .text_size(px(24.0))
                        .line_height(px(28.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value.into()),
                )
                .child(
                    div()
                        .text_color(text_color(theme.text_2))
                        .text_size(px(12.0))
                        .pb(px(3.0))
                        .child(unit.into()),
                ),
        )
        .child(
            div()
                .text_color(text_color(theme.text_3))
                .text_size(px(11.0))
                .truncate()
                .child(subtitle.into()),
        )
}

pub fn kv_tile(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .p(px(10.0))
        .flex_1()
        .min_w(px(160.0))
        .rounded(px(8.0))
        .bg(theme.subtle)
        .child(
            div()
                .text_size(px(11.0))
                .text_color(text_color(theme.text_3))
                .child(label.into()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_color(theme.text))
                .truncate()
                .child(value.into()),
        )
}

pub fn divider(theme: &Theme) -> Div {
    div().w_full().h(px(1.0)).bg(theme.border)
}

pub fn section_head(
    icon_name: Option<IconName>,
    title: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(7.0))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(text_color(theme.text));
    if let Some(name) = icon_name {
        row = row.child(icon(name, 15.0, theme.text_2));
    }
    row.child(title.into())
}
