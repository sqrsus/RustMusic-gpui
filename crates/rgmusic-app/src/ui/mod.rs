//! Reusable P2 widgets: buttons, inputs, dropdown, modal, toast, menus.
//! P6 extends them with theme-style surfaces (skeuo bevel, liquid glass, sheep soft).

pub mod text_input;

use gpui::prelude::*;
use gpui::{
    div, linear_color_stop, linear_gradient, px, Background, Div, ElementId, SharedString, Stateful,
};

use crate::theme::{Theme, ThemeKind, ThemeStyle};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}

fn shade(rgba: gpui::Rgba, factor: f32) -> gpui::Rgba {
    gpui::rgba(
        (((rgba.r * factor).clamp(0.0, 1.0) * 255.0) as u32) << 24
            | (((rgba.g * factor).clamp(0.0, 1.0) * 255.0) as u32) << 16
            | (((rgba.b * factor).clamp(0.0, 1.0) * 255.0) as u32) << 8
            | (rgba.a * 255.0) as u32,
    )
}

fn surface_gradient(base: gpui::Rgba, top: f32, bottom: f32) -> Background {
    linear_gradient(
        90.0,
        linear_color_stop(shade(base, top), 0.0),
        linear_color_stop(shade(base, bottom), 1.0),
    )
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: Theme,
    kind: ButtonKind,
) -> Stateful<Div> {
    let (bg, fg, border) = match kind {
        ButtonKind::Primary => (theme.accent, theme.accent_text, theme.accent),
        ButtonKind::Secondary => (theme.bg_elevated, theme.text, theme.border_strong),
        ButtonKind::Ghost => (theme.bg_elevated, theme.text_secondary, theme.bg_elevated),
    };
    let bg: Background = match theme.style {
        ThemeStyle::Skeuo => surface_gradient(bg, 1.12, 0.88),
        ThemeStyle::Liquid if kind == ButtonKind::Primary => {
            surface_gradient(bg, 1.18, 0.92)
        }
        ThemeStyle::Liquid if kind == ButtonKind::Secondary => {
            linear_gradient(
                135.0,
                linear_color_stop(gpui::rgba(0xffffff2e), 0.0),
                linear_color_stop(gpui::rgba(0xffffff0a), 1.0),
            )
        }
        _ => bg.into(),
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(34.0))
        .px(px(14.0))
        .rounded(if theme.is_liquid() || theme.is_sheep() {
            theme.r_md()
        } else {
            theme.r_sm()
        })
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.0))
        .border_1()
        .border_color(border)
        .when(theme.is_skeuo(), |s| {
            s.border_t_1()
                .border_color(shade(border_or(border, theme), 1.25))
                .shadow_sm()
        })
        .when(theme.is_liquid(), |s| s.shadow_md())
        .cursor_pointer()
        .hover(move |s| s.opacity(0.9))
        .active(move |s| s.opacity(0.78))
        .child(label.into())
}

fn border_or(border: gpui::Rgba, theme: Theme) -> gpui::Rgba {
    if border.a > 0.0 {
        border
    } else {
        theme.border
    }
}

pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    theme: Theme,
    active: bool,
    size: f32,
    font_size: f32,
) -> Stateful<Div> {
    let bg = if active { theme.accent_soft } else { theme.bg_elevated };
    let fg = if active { theme.accent } else { theme.text_secondary };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(if theme.is_liquid() || theme.is_sheep() {
            theme.r_md()
        } else {
            theme.r_sm()
        })
        .bg(if theme.is_skeuo() {
            surface_gradient(bg, 1.1, 0.9)
        } else {
            bg.into()
        })
        .text_color(fg)
        .text_size(px(font_size))
        .border_1()
        .border_color(if theme.is_skeuo() { theme.border_strong } else { theme.border })
        .cursor_pointer()
        .hover(move |s| s.bg(theme.bg_hover))
        .active(move |s| s.opacity(0.7))
        .child(glyph.into())
}

pub fn chip(label: impl Into<SharedString>, theme: Theme, active: bool) -> Div {
    let bg = if active { theme.accent_soft } else { theme.bg_soft };
    div()
        .flex()
        .items_center()
        .h(px(26.0))
        .px(px(10.0))
        .rounded(if theme.is_skeuo() { theme.r_sm() } else { px(999.0) })
        .text_size(px(12.0))
        .bg(if theme.is_skeuo() {
            surface_gradient(bg, 1.12, 0.92)
        } else {
            bg.into()
        })
        .text_color(if active { theme.accent } else { theme.text_secondary })
        .when(theme.is_skeuo(), |s| s.border_1().border_color(theme.border_strong))
        .child(label.into())
}

pub fn card(theme: Theme) -> Div {
    let bg = match theme.style {
        ThemeStyle::Liquid => linear_gradient(
            135.0,
            linear_color_stop(theme.bg_elevated, 0.0),
            linear_color_stop(theme.bg_soft, 1.0),
        ),
        ThemeStyle::Skeuo => surface_gradient(theme.bg_elevated, 1.04, 0.96),
        _ => theme.bg_elevated.into(),
    };
    div()
        .flex()
        .flex_col()
        .bg(bg)
        .border_1()
        .border_color(if theme.is_liquid() {
            theme.border_strong
        } else {
            theme.border
        })
        .rounded(theme.r_lg())
        .shadow_lg()
        .when(theme.is_skeuo(), |s| {
            s.border_t_1()
                .border_color(shade(theme.border_strong, 1.3))
        })
}

pub fn menu_panel(theme: Theme, width: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .p(px(6.0))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border_strong)
        .rounded(theme.r_md())
        .shadow_lg()
}

pub fn menu_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: Theme,
    danger: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(32.0))
        .px(px(10.0))
        .rounded(theme.r_sm())
        .text_size(px(13.0))
        .text_color(if danger { theme.danger } else { theme.text })
        .cursor_pointer()
        .hover(move |s| s.bg(theme.bg_hover))
        .active(move |s| s.bg(theme.bg_active))
        .child(label.into())
}

pub fn toast(theme: Theme, message: SharedString) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px(px(14.0))
        .py(px(10.0))
        .rounded(theme.r_md())
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border)
        .shadow_lg()
        .text_size(px(13.0))
        .text_color(theme.text)
        .child(
            div()
                .size(px(8.0))
                .rounded_full()
                .bg(theme.success),
        )
        .child(message)
}

pub fn modal_card(theme: Theme, width: f32, title: SharedString) -> Div {
    card(theme)
        .w(px(width))
        .p(px(20.0))
        .gap_4()
        .child(
            div()
                .text_size(px(17.0))
                .text_color(theme.text)
                .child(title),
        )
}

pub fn divider(theme: Theme) -> Div {
    div().h(px(1.0)).w_full().bg(theme.border)
}

/// Warm accent wash shared by sheep-style surfaces.
pub fn sheep_tint(theme: Theme) -> gpui::Rgba {
    if theme.kind == ThemeKind::Light {
        gpui::rgba(0xfce8ec55)
    } else {
        gpui::rgba(0xf0b6c218)
    }
}
