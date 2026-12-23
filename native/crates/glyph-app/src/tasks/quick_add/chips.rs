use chrono::{Datelike as _, NaiveDate};
use gpui::{
    App, Div, FontWeight, Hsla, IntoElement, SharedString, Stateful, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Icon, Pressable},
};

pub const CHIP_HEIGHT: f32 = 28.;
const REMOVE: f32 = 20.;
const CALENDAR_VIEW: f32 = 16.;

pub fn chip(id: impl Into<gpui::ElementId>, ink: Hsla, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .flex_none()
        .h(px(CHIP_HEIGHT))
        .items_center()
        .overflow_hidden()
        .rounded(theme.radius.md + px(2.))
        .border_1()
        .border_color(theme.colors.border_default)
        .bg(theme.colors.bg_primary)
        .text_color(ink)
        .text_size(theme.scale.text.sm)
        .whitespace_nowrap()
}

pub fn chip_button(id: &'static str, has_remove: bool, cx: &App) -> Pressable {
    let theme = cx.theme();
    Pressable::new(id)
        .h_full()
        .pl(px(9.))
        .pr(px(if has_remove { 4. } else { 9. }))
        .rounded(theme.radius.md)
        .hover_fill(theme.colors.bg_hover)
}

pub fn icon_button(id: &'static str, cx: &App) -> Pressable {
    chip_button(id, false, cx)
        .w(px(CHIP_HEIGHT - 2.))
        .p_0()
        .justify_center()
}

pub fn chip_remove(
    label: &SharedString,
    remove: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Pressable {
    let theme = cx.theme();
    let colors = theme.colors;
    Pressable::new(SharedString::from(format!("remove-{label}")))
        .size(px(REMOVE))
        .mr(px(4.))
        .justify_center()
        .rounded(theme.radius.sm)
        .text_color(colors.text_tertiary)
        .hover_fill(colors.bg_active)
        .hover_ink(colors.text_primary)
        .hint(t!("tasks.quickAdd.removeToken", token = label.clone()))
        .child(Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.xs))
        .on_click(move |_, window, cx| remove(window, cx))
}

pub fn calendar_icon(day: Option<NaiveDate>, ink: Hsla, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let size = theme.scale.icon.md;
    let part = move |units: f32| size * (units / CALENDAR_VIEW);
    let line = part(1.3);
    let bar = move || div().absolute().bg(ink);
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(
            div()
                .absolute()
                .left(part(1.1))
                .top(part(2.1))
                .w(part(13.8))
                .h(part(12.8))
                .rounded(part(3.1))
                .border(line)
                .border_color(ink),
        )
        .child(
            bar()
                .left(part(1.75))
                .top(part(6.25) - line / 2.)
                .w(part(12.5))
                .h(line),
        )
        .map(|icon| match day {
            None => icon.children([5., 11.].map(|x| {
                bar()
                    .left(part(x) - line / 2.)
                    .top(part(0.6))
                    .w(line)
                    .h(part(3.8))
                    .rounded_full()
            })),
            Some(date) => icon.child(
                div()
                    .absolute()
                    .left_0()
                    .top(part(6.3))
                    .w_full()
                    .h(part(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(part(7.))
                    .line_height(part(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(date.day().to_string()),
            ),
        })
}
