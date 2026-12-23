use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, Select, SelectOption},
};

pub fn text_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (theme, label) = (cx.theme(), label.into());
    let ink = theme.colors.text_primary;
    div()
        .id(id)
        .flex_none()
        .rounded(theme.radius.sm)
        .tab_index(0)
        .inner_focus_ring(cx)
        .text_size(theme.scale.text.xs)
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.text_tertiary)
        .hover(move |style| style.text_color(ink))
        .on_click(on_click)
        .named(Role::Button, label.clone())
        .child(label)
}

pub fn wide_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (theme, label) = (cx.theme(), label.into());
    let colors = theme.colors;
    div()
        .id(id)
        .flex()
        .w_full()
        .min_h(px(28.))
        .items_center()
        .gap(px(6.))
        .px(px(6.))
        .rounded(theme.radius.md)
        .tab_index(0)
        .inner_focus_ring(cx)
        .text_color(colors.text_secondary)
        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        .hover(move |style| style.text_color(colors.text_primary))
        .on_click(on_click)
        .named(Role::Button, label.clone())
        .child(Icon::new(IconName::Add).size(theme.scale.icon.md))
        .child(label)
}

pub fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.leading(theme.scale.text.xs, 1.4))
        .text_color(theme.colors.text_tertiary)
        .child(text.into())
}

pub fn outlined_select<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    value: T,
    options: Vec<SelectOption<T>>,
    cx: &App,
    on_change: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Select<T> {
    let colors = cx.theme().colors;
    Select::new(id, value, options, on_change).outlined(
        colors.border_default,
        colors.border_strong,
        colors.bg_primary,
    )
}

pub fn quiet_select<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    value: T,
    options: Vec<SelectOption<T>>,
    cx: &App,
    on_change: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Select<T> {
    let colors = cx.theme().colors;
    Select::new(id, value, options, on_change).outlined(
        colors.border_light,
        colors.border_default,
        gpui::transparent_black(),
    )
}

pub fn text_box(focused: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let border = match focused {
        true => theme.colors.border_focus,
        false => theme.colors.border_light,
    };
    div()
        .flex()
        .w_full()
        .h(px(26.))
        .items_center()
        .px(px(8.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(border)
}
