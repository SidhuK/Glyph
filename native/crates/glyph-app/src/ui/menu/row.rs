use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*,
    px,
};

use super::item::MenuItem;
use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{Hinted as _, Icon, Named as _, icon::Glyph},
};

const DISABLED_OPACITY: f32 = 0.45;

pub fn menu_row_frame(highlighted: bool, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .px(px(8.))
        .rounded(theme.radius.md)
        .cursor_default()
        .when(highlighted, |row| row.bg(theme.colors.bg_hover))
}

pub fn menu_trailing(text: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .ml_auto()
        .pl(px(12.))
        .text_color(theme.colors.text_tertiary)
        .text_size(theme.scale.text.xs)
        .child(text)
}

pub(super) fn menu_row(
    index: usize,
    item: &MenuItem,
    highlighted: bool,
    is_quiet: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let colors = &theme.colors;
    let role = match item.checked {
        true => Role::MenuItemCheckBox,
        false => Role::MenuItem,
    };
    let destructive = item.destructive && highlighted;
    let icon_color = if destructive {
        colors.text_error
    } else if is_quiet {
        colors.text_tertiary
    } else {
        colors.text_secondary
    };
    menu_row_frame(highlighted, cx)
        .id(("menu-item", index))
        .named(role, item.label.clone())
        .when(item.checked, |row| row.switched(true))
        .when(item.submenu.is_some(), |row| row.aria_expanded(false))
        .when(highlighted, |row| row.aria_active_descendant())
        .relative()
        .when(item.disabled, |row| row.opacity(DISABLED_OPACITY))
        .when(destructive, |row| row.text_color(colors.text_error))
        .children(item.icon.clone().map(|glyph| {
            match glyph {
                Glyph::Icon(icon) => div()
                    .flex_none()
                    .text_color(icon_color)
                    .child(icon.size(theme.scale.icon.md)),
                emoji => div().flex_none().child(emoji),
            }
        }))
        .child(div().min_w_0().truncate().child(item.label.clone()))
        .children(item.trailing.clone().map(|text| menu_trailing(text, cx)))
        .when(item.checked, |row| {
            row.child(
                div()
                    .ml_auto()
                    .flex_none()
                    .child(Icon::new(IconName::Tick02Icon).color(colors.text_primary)),
            )
        })
        .when_some(item.hint.clone(), |row, hint| row.hinted(hint))
        .aria_label(item.label.clone())
        .when(item.submenu.is_some(), |row| {
            row.child(
                div().ml_auto().flex_none().child(
                    Icon::new(IconName::ArrowRight01Icon)
                        .size(theme.scale.icon.sm)
                        .color(colors.text_tertiary),
                ),
            )
        })
}

pub(super) fn menu_label(label: SharedString, first: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_none()
        .px(px(8.))
        .pt(px(if first { 4. } else { 8. }))
        .pb(px(4.))
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.leading(theme.scale.text.xs, 1.3))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.text_tertiary)
        .child(label)
        .into_any_element()
}

pub fn menu_separator(cx: &App) -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .my(px(4.))
        .mx(px(8.))
        .bg(cx.theme().colors.border_light)
}
