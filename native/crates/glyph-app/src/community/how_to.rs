use glyph_core::community_invite::CommunityAction;
use gpui::{
    App, Context, Entity, FontWeight, IntoElement, Render, Subscription, Window, canvas, div, fill,
    img, point, prelude::*, px, relative, size, white,
};

use super::{
    Community,
    motion::{Clock, between, progress, when_moving},
    page::{PageColors, browser_bar, page_colors},
};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::hex,
        motion::{Curve, PANE_SLIDE},
        ring,
    },
    ui::{Icon, animate},
};

const HEIGHT: f32 = 104.;
const LOOP_SECONDS: f32 = 4.4;
const STAR_ON: u32 = 0xe3a008;
const CALLOUT_INK: u32 = 0x3b2600;
const BLURPLE: u32 = 0x5865f2;
const DOT_STEP: usize = 12;

const POINTER_OPACITY: [(f32, f32); 5] = [(0., 0.), (0.1, 1.), (0.84, 1.), (0.96, 0.), (1., 0.)];
const POINTER_SIZE: [(f32, f32); 5] = [(0., 1.), (0.4, 1.), (0.46, 0.8), (0.52, 1.), (1., 1.)];
const SHOWN: [(f32, f32); 6] = [
    (0., 0.),
    (0.46, 0.),
    (0.48, 1.),
    (0.88, 1.),
    (0.92, 0.),
    (1., 0.),
];

pub(super) struct HowTo {
    community: Entity<Community>,
    shown: CommunityAction,
    clock: Clock,
    changed: Clock,
    _changed: Subscription,
}

fn pointer(phase: f32, from: (f32, f32)) -> impl IntoElement {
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

fn tag(text: impl IntoElement) -> gpui::Div {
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

fn chip(colors: &PageColors) -> gpui::Div {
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

fn star_label(is_on: bool) -> impl IntoElement {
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

fn dots(color: gpui::Hsla) -> impl IntoElement {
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

impl HowTo {
    pub fn new(
        community: &Entity<Community>,
        shown: CommunityAction,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            community: community.clone(),
            shown,
            clock: Clock::start(),
            changed: Clock::start(),
            _changed: cx.observe(community, |how_to: &mut Self, _, cx| {
                how_to.changed = Clock::start();
                cx.notify();
            }),
        }
    }

    pub fn show(&mut self, shown: CommunityAction, cx: &mut Context<Self>) {
        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }

    fn acts(&self, action: CommunityAction, button: gpui::Div) -> impl IntoElement + use<> {
        let community = self.community.clone();
        button
            .id(match action {
                CommunityAction::Starred => "demo-star",
                CommunityAction::Joined => "demo-accept",
            })
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                community.update(cx, |community, cx| community.act(action, window, cx));
            })
    }

    fn github(&self, phase: f32, since: f32, colors: &PageColors, cx: &App) -> gpui::Div {
        let is_starred = self.community.read(cx).is_done(CommunityAction::Starred);
        let star = chip(colors).relative();
        let star = if is_starred {
            let shown = Curve::SpringBouncy.sample(progress(since, 0.2, 0.42));
            star.shadow(vec![ring(
                3.,
                super::brand(CommunityAction::Starred).opacity(0.4),
            )])
            .child(star_label(true))
            .child(
                tag(t!("community.howTo.thatsYou"))
                    .top(px(1. + 5. * (1. - shown)))
                    .opacity(shown.clamp(0., 1.)),
            )
        } else {
            let starred = between(&SHOWN, phase);
            let callout = if cx.reduce_motion() { 1. } else { starred };
            star.child(
                div()
                    .relative()
                    .child(div().opacity(starred).child(star_label(true)))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .opacity(1. - starred)
                            .child(star_label(false)),
                    ),
            )
            .children(when_moving(cx, || pointer(phase, (-80., 36.))))
            .child(tag(t!("community.howTo.oneClick")).opacity(callout))
        };
        let plain = |icon, label| {
            chip(colors)
                .child(Icon::new(icon).size(px(11.)))
                .child(label)
        };
        let repository = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(11.))
            .text_color(colors.muted)
            .child(Icon::new(IconName::RepositoryIcon).size(px(12.)))
            .child(div().text_color(colors.link).child("SidhuK"))
            .child("/")
            .child(
                div()
                    .text_color(colors.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Glyph"),
            )
            .child(
                div()
                    .ml(px(2.))
                    .px(px(6.))
                    .border_1()
                    .border_color(colors.line)
                    .rounded_full()
                    .text_size(px(8.5))
                    .line_height(px(13.))
                    .child(t!("community.howTo.public")),
            );
        let buttons = div()
            .flex()
            .gap(px(5.))
            .mt(px(8.))
            .child(plain(IconName::EyeIcon, t!("community.howTo.watch")))
            .child(plain(IconName::GitForkIcon, t!("community.howTo.fork")))
            .child(self.acts(CommunityAction::Starred, star));
        div().child(repository).child(buttons)
    }

    fn discord(&self, phase: f32, since: f32, colors: &PageColors, cx: &App) -> gpui::Div {
        let bold = |text: &'static str| {
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(colors.text)
                .child(text)
        };
        if self.community.read(cx).is_done(CommunityAction::Joined) {
            let shown = Curve::SpringBouncy.sample(progress(since, 0.15, 0.42));
            let channel = div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(11.))
                .child(bold("# general"))
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(colors.muted)
                        .child("Glyph For Mac"),
                );
            let message = div()
                .relative()
                .top(px(6. * (1. - shown)))
                .opacity(shown.clamp(0., 1.))
                .flex()
                .items_center()
                .gap(px(7.))
                .mt(px(9.))
                .text_color(colors.muted)
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(0x23a55a))
                        .child("→"),
                )
                .child(t!("community.howTo.welcome"));
            return div().child(channel).child(message);
        }
        let invitation = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(img("images/glyph-app-icon.png").size(px(28.)))
            .child(
                div()
                    .child(
                        div()
                            .text_size(px(8.5))
                            .line_height(px(11.))
                            .text_color(colors.muted)
                            .child(t!("community.howTo.invitedTo")),
                    )
                    .child(bold("Glyph For Mac").text_size(px(11.))),
            );
        let accept = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(20.))
            .mt(px(6.))
            .rounded(px(4.))
            .bg(hex(BLURPLE))
            .text_color(white())
            .text_size(px(9.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(t!("community.howTo.accept"))
            .children(when_moving(cx, || pointer(phase, (60., 30.))));
        div()
            .child(invitation)
            .child(self.acts(CommunityAction::Joined, accept))
    }

    fn pane(
        &self,
        action: CommunityAction,
        times: (f32, f32),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<impl IntoElement + use<>> {
        let is_shown = self.shown == action;
        let (id, address, away) = match action {
            CommunityAction::Starred => ("how-to-star", "github.com/SidhuK/Glyph", -14.),
            CommunityAction::Joined => ("how-to-join", "discord.gg/cNqrBfFx7D", 14.),
        };
        let target = if is_shown { 1. } else { 0. };
        let shown = animate(id, target, (PANE_SLIDE, Curve::OutQuint), window, cx);
        let colors = page_colors(action, cx.theme().is_dark());
        let page = match action {
            CommunityAction::Starred => self.github(times.0, times.1, &colors, cx),
            CommunityAction::Joined => self.discord(times.0, times.1, &colors, cx),
        };
        (shown > 0.).then(|| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(12. + away * (1. - shown)))
                .px(px(14.))
                .flex()
                .justify_center()
                .opacity(shown)
                .child(
                    div()
                        .w_full()
                        .max_w(px(330.))
                        .rounded(px(9.))
                        .bg(colors.background)
                        .shadow(colors.shadows())
                        .text_color(colors.text)
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .child(browser_bar(address, &colors))
                        .child(page.pt(px(8.)).px(px(10.)).pb(px(10.))),
                )
        })
    }
}

impl Render for HowTo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let phase = if cx.reduce_motion() {
            0.
        } else {
            (self.clock.seconds(window, cx) / LOOP_SECONDS).fract()
        };
        let times = (phase, self.changed.seconds(window, cx));
        let starred = self.pane(CommunityAction::Starred, times, window, cx);
        let joined = self.pane(CommunityAction::Joined, times, window, cx);
        let colors = cx.theme().colors;
        div()
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .overflow_hidden()
            .rounded(px(14.))
            .border_1()
            .border_color(colors.border_light)
            .bg(colors.bg_secondary)
            .child(dots(colors.border_light))
            .children(starred)
            .children(joined)
    }
}
