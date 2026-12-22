use glyph_core::community_invite::CommunityAction;
use gpui::{
    FontWeight, IntoElement, canvas, div, fill, img, point, prelude::*, px, relative, size,
};

use super::{motion::between, page::PageColors};
use crate::{
    assets::IconName,
    t,
    theme::{color::hex, motion::Curve},
    ui::Icon,
};

const STAR_ON: u32 = 0xe3a008;
const CALLOUT_INK: u32 = 0x3b2600;
const DOT_STEP: usize = 12;

const POINTER_OPACITY: [(f32, f32); 5] = [(0., 0.), (0.1, 1.), (0.84, 1.), (0.96, 0.), (1., 0.)];
const POINTER_SIZE: [(f32, f32); 5] = [(0., 1.), (0.4, 1.), (0.46, 0.8), (0.52, 1.), (1., 1.)];
pub(super) fn pointer(phase: f32, from: (f32, f32)) -> impl IntoElement {
    let glide = Curve::InOutStrong.sample((phase / 0.4).min(1.));
    let away = 1. - glide;
    div()
        .absolute()
        .top(relative(0.55))
        .left(relative(0.55))
        .ml(px(from.0 * away))
        .mt(px(from.1 * away))
        .opacity(between(&POINTER_OPACITY, phase))
        .child(img("images/demo-pointer.svg").size(px(16. * between(&POINTER_SIZE, phase))))
}

pub(super) fn tag(text: impl IntoElement) -> gpui::Div {
    div()
        .absolute()
        .left(relative(1.))
        .ml(px(8.))
        .top(px(1.))
        .px(px(8.))
        .rounded_full()
        .bg(super::brand(CommunityAction::Starred))
        .text_color(hex(CALLOUT_INK))
        .text_size(px(9.5))
        .line_height(px(17.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(text)
}

pub(super) fn chip(colors: &PageColors) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .h(px(20.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(colors.line)
        .bg(colors.subtle)
        .text_color(colors.text)
        .text_size(px(9.5))
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
}

pub(super) fn star_label(is_on: bool) -> impl IntoElement {
    let (icon, label) = if is_on {
        let icon = Icon::new(IconName::StarFilledIcon).color(hex(STAR_ON));
        (icon, t!("community.howTo.starred"))
    } else {
        let icon = Icon::new(IconName::StarIcon).stroke(2.);
        (icon, t!("community.howTo.star"))
    };
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(icon.size(px(11.)))
        .child(label)
}

pub(super) fn dots(color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let count = |length: gpui::Pixels| (f32::from(length) as usize).div_ceil(DOT_STEP);
            for row in 0..count(bounds.size.height) {
                for column in 0..count(bounds.size.width) {
                    let at = |step: usize| px((step * DOT_STEP + DOT_STEP / 2) as f32 - 1.);
                    let origin = bounds.origin + point(at(column), at(row));
                    let dot = gpui::Bounds::new(origin, size(px(2.), px(2.)));
                    window.paint_quad(fill(dot, color).corner_radii(px(1.)));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}
