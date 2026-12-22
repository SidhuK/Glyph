use std::time::Duration;

use gpui::{Animation, AnimationExt as _, AnyElement, App, IntoElement, div, prelude::*, px};

use crate::theme::{ActiveTheme as _, color::fade};

const PULSE: Duration = Duration::from_millis(1800);
const STAGGER: f32 = 90. / 1800.;
const FAINTEST: f32 = 0.62;
const TRAVEL: f32 = 3.;
const STAR_SIZE: f32 = 34.;

fn swing(progress: f32) -> f32 {
    let there_and_back = 1. - (progress * 2. - 1.).abs();
    gpui::ease_in_out(there_and_back)
}

pub(super) fn reveal(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let still = cx.reduce_motion();
    let stars = [
        colors.text_color_orange,
        colors.text_color_blue,
        colors.text_color_purple,
    ];
    let stars = stars.into_iter().enumerate().map(|(index, color)| {
        let star = div().relative().text_color(color).child("✱");
        if still {
            return star.into_any_element();
        }
        star.with_animation(
            ("secret-star", index),
            Animation::new(PULSE).repeat(),
            move |star, progress| {
                let progress = (progress + 1. - index as f32 * STAGGER).fract();
                let swung = swing(progress);
                star.top(px(TRAVEL - 2. * TRAVEL * swung))
                    .text_size(px(STAR_SIZE * (0.92 + 0.16 * swung)))
                    .opacity(FAINTEST + (1. - FAINTEST) * swung)
            },
        )
        .into_any_element()
    });
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(124.))
        .pt(px(12.))
        .px(px(16.))
        .pb(px(20.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .w(px(260.))
                .h(px(92.))
                .rounded(px(16.))
                .border_1()
                .border_color(fade(colors.border_light, 82.))
                .bg(fade(colors.bg_secondary, 62.))
                .text_size(px(STAR_SIZE))
                .line_height(px(STAR_SIZE * 1.1))
                .children(stars),
        )
        .into_any_element()
}
