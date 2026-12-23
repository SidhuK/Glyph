use gpui::{App, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px, relative};

use crate::{
    theme::{ActiveTheme as _, color::fade},
    ui::{Hint, Pressable, Selectable as _, WindowDrag as _},
};

pub(super) struct Choice<T> {
    pub value: T,
    pub label: SharedString,
    pub keys: Option<&'static str>,
}

pub(super) fn choices<T, F>(
    id: &'static str,
    current: T,
    choices: [Choice<T>; 2],
    on_choose: F,
    cx: &App,
) -> impl IntoElement + use<T, F>
where
    T: Copy + PartialEq + 'static,
    F: Fn(T, &mut Window, &mut App) + Clone + 'static,
{
    let theme = cx.theme();
    let colors = theme.colors;
    let items = choices.into_iter().map(|choice| {
        let (value, on_choose) = (choice.value, on_choose.clone());
        let is_chosen = value == current;
        Pressable::new(choice.label.clone())
            .selector(format!("{id}-{}", choice.label))
            .h(px(22.))
            .px(px(8.))
            .rounded(theme.radius.sm)
            .text_size(theme.scale.text.xs)
            .line_height(relative(1.4))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .when(is_chosen, |item| {
                item.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .hover_fill(if is_chosen {
                colors.bg_active
            } else {
                colors.bg_hover
            })
            .selected(is_chosen)
            .when_some(choice.keys, |item, keys| item.hint(Hint::from(keys)))
            .child(choice.label)
            .on_click(move |_, window, cx| on_choose(value, window, cx))
    });
    div()
        .id(id)
        .keeps_window_still()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(2.))
        .border_1()
        .border_color(fade(colors.border_default, 72.))
        .rounded(theme.radius.md)
        .children(items)
}
