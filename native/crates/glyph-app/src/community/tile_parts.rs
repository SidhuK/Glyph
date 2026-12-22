use std::f32::consts::TAU;

use glyph_core::community_invite::CommunityAction;
use gpui::{
    AnyElement, App, Hsla, IntoElement, SharedString, Window, div, prelude::*, px, relative, white,
};

use super::{brand, motion::progress};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{hex, mix},
        motion::{Curve, SPRING_SNAPPY},
    },
    ui::{Icon, animate},
};

const SPARKS: usize = 10;
pub(super) const SPARK_SECONDS: f32 = 0.7;

pub(super) struct TileText {
    pub title: SharedString,
    pub description: SharedString,
    pub call: SharedString,
}

pub(super) fn text_of(action: CommunityAction, is_done: bool) -> TileText {
    match (action, is_done) {
        (CommunityAction::Starred, false) => TileText {
            title: t!("community.github.title"),
            description: t!("community.github.description"),
            call: t!("community.github.cta"),
        },
        (CommunityAction::Starred, true) => TileText {
            title: t!("community.github.doneTitle"),
            description: t!("community.github.doneDescription"),
            call: t!("community.github.doneCta"),
        },
        (CommunityAction::Joined, false) => TileText {
            title: t!("community.discord.title"),
            description: t!("community.discord.description"),
            call: t!("community.discord.cta"),
        },
        (CommunityAction::Joined, true) => TileText {
            title: t!("community.discord.doneTitle"),
            description: t!("community.discord.doneDescription"),
            call: t!("community.discord.doneCta"),
        },
    }
}

pub(super) fn ink(action: CommunityAction, is_dark: bool) -> Hsla {
    hex(match (action, is_dark) {
        (CommunityAction::Starred, false) => 0x8a5a00,
        (CommunityAction::Starred, true) => 0xf5b84a,
        (CommunityAction::Joined, false) => 0x4752e0,
        (CommunityAction::Joined, true) => 0x9aa3ff,
    })
}

pub(super) fn sparks(color: Hsla, now: f32) -> impl Iterator<Item = AnyElement> {
    let flown = Curve::OutQuint.sample(progress(now, 0., SPARK_SECONDS));
    (0..SPARKS).map(move |index| {
        let is_even = index % 2 == 1;
        let (y, x) = (TAU * index as f32 / SPARKS as f32).sin_cos();
        let distance = flown * if is_even { 22. } else { 32. };
        let size = 6. * (1. - 0.8 * flown);
        div()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .ml(px(y * distance - size / 2.))
            .mt(px(-x * distance - size / 2.))
            .size(px(size))
            .rounded(px(if is_even { 1. } else { 3. }))
            .bg(if is_even { white() } else { color })
            .opacity(1. - flown)
            .into_any_element()
    })
}

pub(super) fn switch(
    action: CommunityAction,
    is_done: bool,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let id = match action {
        CommunityAction::Starred => "community-switch-star",
        CommunityAction::Joined => "community-switch-join",
    };
    let target = if is_done { 1. } else { 0. };
    let on = animate(id, target, (SPRING_SNAPPY, Curve::SpringSnappy), window, cx);
    let theme = cx.theme();
    let ink = ink(action, theme.is_dark());
    let track = mix(
        brand(action),
        100. * on.clamp(0., 1.),
        theme.colors.bg_tertiary,
    );
    div()
        .relative()
        .flex_none()
        .w(px(32.))
        .h(px(18.))
        .rounded_full()
        .bg(track)
        .when(!is_done, |track| {
            track.border_1().border_color(theme.colors.border_light)
        })
        .child(
            div()
                .absolute()
                .top(px(if is_done { 2. } else { 1. }))
                .left(px(if is_done { 2. } else { 1. } + 14. * on))
                .flex()
                .items_center()
                .justify_center()
                .size(px(14.))
                .rounded_full()
                .bg(white())
                .shadow_xs()
                .child(
                    div().opacity(on.clamp(0., 1.)).child(
                        Icon::new(IconName::Tick02Icon)
                            .size(px(10.))
                            .stroke(3.)
                            .color(ink),
                    ),
                ),
        )
}
