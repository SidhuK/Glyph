use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, Bounds, FontWeight, IntoElement, ObjectFit, Pixels,
    SharedString, canvas, div, fill, img, point, prelude::*, px, relative, size,
};

use crate::{
    commands::{Command, RunCommand},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _},
};

const REVEAL: Duration = Duration::from_millis(360);
const REVEAL_FROM: f32 = -10.;
const HEIGHT: f32 = 270.;
const GRID: f32 = 20.;
const GRID_PERCENT: f32 = 4.;
const GRID_FADE: (f32, f32) = (0.28, 0.68);
const PORTRAIT_SHARE: f32 = 0.85 / (0.85 + 1.35);

fn strength(place: f32) -> f32 {
    let (from, to) = GRID_FADE;
    ((place - from) / (to - from)).clamp(0., 1.)
}

fn blueprint(cx: &App) -> impl IntoElement + use<> {
    let ink = cx.theme().colors.text_primary;
    canvas(
        |_, _, _| {},
        move |area: Bounds<Pixels>, (), window, _| {
            let columns = (area.size.width / px(GRID)) as usize;
            let rows = (area.size.height / px(GRID)) as usize;
            for column in 0..=columns {
                let left = px(column as f32 * GRID);
                let color = fade(ink, GRID_PERCENT * strength(left / area.size.width));
                let corner = area.origin + point(left, px(0.));
                let line = Bounds::new(corner, size(px(1.), area.size.height));
                window.paint_quad(fill(line, color));
                for row in 0..=rows {
                    let corner = area.origin + point(left, px(row as f32 * GRID));
                    let width = px(GRID).min(area.size.width - left);
                    let line = Bounds::new(corner, size(width, px(1.)));
                    window.paint_quad(fill(line, color));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn portrait(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .relative()
        .flex_none()
        .w(relative(PORTRAIT_SHARE))
        .min_h(px(HEIGHT))
        .overflow_hidden()
        .border_r_1()
        .border_color(colors.border_light)
        .bg(colors.bg_primary)
        .child(
            img("images/karat-sidhu-blueprint.webp")
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .child(
            div()
                .absolute()
                .top(px(14.))
                .left(px(16.))
                .px(px(6.))
                .py(px(2.))
                .rounded(theme.radius.sm)
                .border_1()
                .border_color(colors.border_default)
                .bg(fade(colors.bg_primary, 86.))
                .text_color(colors.text_secondary)
                .font_family(theme.fonts.mono.clone())
                .text_size(theme.scale.text.xs)
                .font_weight(FontWeight::MEDIUM)
                .child("KS / 01"),
        )
}

fn link(
    id: &'static str,
    label: SharedString,
    command: Command,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .id(id)
        .named_link(label.clone())
        .flex()
        .h(px(28.))
        .px(px(10.))
        .items_center()
        .gap(px(6.))
        .border_1()
        .border_color(colors.border_default)
        .rounded(theme.radius.md)
        .bg(colors.bg_primary)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        .tab_index(0)
        .focus_ring(cx)
        .child(label)
        .child(div().text_color(colors.text_tertiary).child("↗"))
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(RunCommand(command)), cx);
        })
}

fn story(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let text = theme.scale.text;
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .justify_center()
        .px(px(36.))
        .py(px(32.))
        .child(
            div()
                .mb(px(8.))
                .text_size(text.xs)
                .line_height(theme.scale.leading(text.xs, 1.4))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text_tertiary)
                .child(t!("settings.general:about.developer.eyebrow")),
        )
        .child(
            div()
                .text_size(text.xl)
                .line_height(theme.scale.leading(text.xl, 1.15))
                .font_weight(FontWeight::SEMIBOLD)
                .child(super::hero::DEVELOPER),
        )
        .child(
            div()
                .mt(px(12.))
                .text_size(text.sm)
                .line_height(theme.scale.leading(text.sm, 1.65))
                .text_color(colors.text_secondary)
                .child(t!("settings.general:about.developer.bio")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .mt(px(22.))
                .child(link(
                    "developer-github",
                    t!("settings.general:about.developer.github"),
                    Command::OpenGlyphGithub,
                    cx,
                ))
                .child(link(
                    "developer-x",
                    t!("settings.general:about.developer.twitter"),
                    Command::OpenGlyphX,
                    cx,
                )),
        )
}

pub(super) fn developer_card(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let card = div()
        .relative()
        .flex()
        .w_full()
        .min_h(px(HEIGHT))
        .mt(px(16.))
        .mb(px(4.))
        .overflow_hidden()
        .border_1()
        .border_color(colors.border_light)
        .rounded(theme.radius.lg)
        .bg(colors.bg_primary)
        .child(blueprint(cx))
        .child(portrait(cx))
        .child(story(cx));
    card.with_animation(
        "developer-reveal",
        Animation::new(REVEAL).with_easing(gpui::ease_out_quint()),
        |card, progress| {
            card.opacity(progress)
                .top(px(REVEAL_FROM * (1. - progress)))
        },
    )
}
