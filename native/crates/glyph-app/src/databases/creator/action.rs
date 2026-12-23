use gpui::{App, FontWeight, Role, SharedString, div, prelude::*, px};

use crate::{
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _},
};

const CONTROL_HEIGHT: f32 = 32.;

pub enum ActionKind {
    Primary,
    Secondary,
    Quiet,
}

pub fn action(
    id: &'static str,
    label: SharedString,
    kind: ActionKind,
    disabled: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = theme.colors;
    let (fill, hovered, ink, border) = match kind {
        ActionKind::Primary if disabled => {
            let fill = colors.bg_tertiary;
            (fill, fill, colors.text_tertiary, fill)
        }
        ActionKind::Primary => (
            colors.interactive_accent,
            colors.interactive_accent_hover,
            colors.text_inverse,
            gpui::transparent_black(),
        ),
        ActionKind::Secondary => (
            colors.bg_primary,
            colors.bg_hover,
            colors.text_primary,
            colors.border_default,
        ),
        ActionKind::Quiet => (
            gpui::transparent_black(),
            colors.bg_hover,
            colors.text_secondary,
            gpui::transparent_black(),
        ),
    };
    div()
        .id(id)
        .named(Role::Button, label.clone())
        .flex()
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .px(px(12.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(border)
        .bg(fill)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .when(!disabled, |action| {
            action
                .hover_fill(HoverFill::new(hovered, theme.radius.md))
                .tab_index(0)
                .focus_ring(cx)
        })
        .child(label)
}
