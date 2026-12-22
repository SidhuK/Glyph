use std::f32::consts::TAU;

use glyph_core::community_invite::CommunityAction;
use gpui::{
    AnyElement, App, BoxShadow, Context, Entity, Hsla, IntoElement, PathBuilder, Pixels, Render,
    Subscription, Window, canvas, div, img, linear_color_stop, linear_gradient, point, prelude::*,
    px, relative, white,
};

use super::{
    Community, brand,
    motion::{Clock, between, progress, swing},
};
use crate::{
    assets::IconName,
    theme::{
        ActiveTheme as _,
        color::{fade, hex, mix},
        motion::Curve,
    },
    ui::Icon,
};

const HEIGHT: f32 = 136.;
const SCALE: f32 = 0.8;
const SQUASH: f32 = 0.34;
const TILT: f32 = -12.;
const RING_POINTS: usize = 120;
const TWINKLE_SECONDS: f32 = 3.6;

const STEADY_STARS: [(f32, f32, f32); 8] = [
    (8., 22., 1.2),
    (17., 64., 1.),
    (27., 14., 1.4),
    (36., 48., 1.),
    (63., 18., 1.2),
    (72., 58., 1.),
    (84., 26., 1.5),
    (93., 70., 1.),
];
const TWINKLING_STARS: [(f32, f32, f32); 6] = [
    (12., 42., 1.3),
    (22., 82., 1.),
    (44., 10., 1.1),
    (56., 34., 1.3),
    (78., 8., 1.),
    (88., 50., 1.2),
];

const DEPTH_SIZES: [(f32, f32); 5] = [(0., 1.), (0.25, 1.18), (0.5, 1.), (0.75, 0.78), (1., 1.)];
const DEPTH_OPACITIES: [(f32, f32); 5] = [(0., 1.), (0.25, 1.), (0.5, 0.9), (0.75, 0.6), (1., 1.)];

struct Orbit {
    radius: f32,
    seconds: f32,
    head_start: f32,
}

const STAR_ORBIT: Orbit = Orbit {
    radius: 145.,
    seconds: 16.,
    head_start: 2.,
};
const DISCORD_ORBIT: Orbit = Orbit {
    radius: 98.,
    seconds: 11.,
    head_start: 7.,
};
const MOTE_ORBIT: Orbit = Orbit {
    radius: 145.,
    seconds: 16.,
    head_start: 10.,
};

fn on_ring(radius: f32, turn: f32) -> (f32, f32) {
    let (y, x) = (turn * TAU).sin_cos();
    let (x, y) = (x * radius, y * radius * SQUASH);
    let (sin, cos) = TILT.to_radians().sin_cos();
    (SCALE * (x * cos - y * sin), SCALE * (x * sin + y * cos))
}

fn ring(radius: f32, color: Hsla, is_dashed: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let at = |step: usize| {
                let (x, y) = on_ring(radius, step as f32 / RING_POINTS as f32);
                center + point(px(x), px(y))
            };
            let mut path = PathBuilder::stroke(px(1.));
            if is_dashed {
                path = path.dash_array(&[px(5.), px(4.)]);
            }
            path.move_to(at(0));
            for step in 1..=RING_POINTS {
                path.line_to(at(step));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .inset_0()
}

fn stars(stars: &'static [(f32, f32, f32)], opacity: f32) -> impl IntoElement {
    let stars = stars.iter().map(|(left, top, radius)| {
        div()
            .absolute()
            .left(relative(left / 100.))
            .top(relative(top / 100.))
            .size(px(radius * 1.5))
            .rounded_full()
            .bg(white())
    });
    div().absolute().inset_0().opacity(opacity).children(stars)
}

fn glow(color: Hsla, sigma: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(sigma),
        spread_radius: px(spread),
        inset: false,
    }
}

pub(super) struct Hero {
    community: Entity<Community>,
    clock: Clock,
    _changed: Subscription,
}

impl Hero {
    pub fn new(community: &Entity<Community>, cx: &mut Context<Self>) -> Self {
        Self {
            community: community.clone(),
            clock: Clock::start(),
            _changed: cx.observe(community, |_, _, cx| cx.notify()),
        }
    }

    fn aurora(&self, action: CommunityAction, now: f32, cx: &App) -> gpui::Div {
        let is_done = self.community.read(cx).is_done(action);
        let color = fade(brand(action), if is_done { 60. } else { 32. });
        let phase = match action {
            CommunityAction::Starred => swing(now, 11.),
            CommunityAction::Joined => 1. - swing(now + 4., 13.),
        };
        div()
            .absolute()
            .ml(px(40. * phase))
            .mt(px(14. * phase))
            .w(px(260. * (1. + 0.15 * phase)))
            .h(px(160. * (1. + 0.15 * phase)))
            .rounded_full()
            .shadow(vec![glow(color, 44., -20.)])
    }

    fn satellite(&self, orbit: &Orbit, now: f32, cx: &App) -> (bool, AnyElement) {
        let turn = ((now + orbit.head_start) / orbit.seconds).fract();
        let (x, y) = on_ring(orbit.radius, turn);
        let scale = SCALE * between(&DEPTH_SIZES, turn);
        let action = if orbit.radius == DISCORD_ORBIT.radius {
            CommunityAction::Joined
        } else {
            CommunityAction::Starred
        };
        let is_mote = orbit.head_start == MOTE_ORBIT.head_start;
        let size = scale * if is_mote { 8. } else { 34. };
        let dot = div()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .ml(px(x - size / 2.))
            .mt(px(y - size / 2.))
            .size(px(size))
            .rounded_full()
            .opacity(between(&DEPTH_OPACITIES, turn));
        let dot = if is_mote {
            dot.bg(white())
                .shadow(vec![glow(fade(white(), 70.), 5. * SCALE, 2. * SCALE)])
        } else {
            self.badge(dot, action, scale, cx)
        };
        (turn < 0.5, dot.into_any_element())
    }

    fn badge(&self, dot: gpui::Div, action: CommunityAction, scale: f32, cx: &App) -> gpui::Div {
        let color = brand(action);
        let is_done = self.community.read(cx).is_done(action);
        let (icon, ink, light) = match action {
            CommunityAction::Starred if is_done => {
                (IconName::StarFilledIcon, hex(0x4a2f00), hex(0xffe3a3))
            }
            CommunityAction::Starred => (IconName::StarIcon, hex(0x4a2f00), hex(0xffe3a3)),
            CommunityAction::Joined => (IconName::DiscordIcon, white(), hex(0x8d97ff)),
        };
        let shadows = if is_done {
            vec![
                glow(fade(color, 27.), 0., 4. * SCALE),
                glow(fade(color, 78.), 15. * SCALE, 6. * SCALE),
            ]
        } else {
            vec![glow(fade(color, 48.), 7. * SCALE, 0.)]
        };
        dot.flex()
            .items_center()
            .justify_center()
            .bg(linear_gradient(
                145.,
                linear_color_stop(mix(light, 80., color), 0.),
                linear_color_stop(color, 0.75),
            ))
            .shadow(shadows)
            .child(Icon::new(icon).size(px(17. * scale)).stroke(2.).color(ink))
    }

    fn core(&self, now: f32) -> impl IntoElement + use<> {
        let shown = progress(now, 0., 0.7);
        let size = 68. * SCALE * (0.6 + 0.4 * Curve::SpringBouncy.sample(shown));
        let centered = |size: f32| {
            div()
                .absolute()
                .left(relative(0.5))
                .top(relative(0.5))
                .ml(px(-size / 2.))
                .mt(px(-size / 2.))
                .size(px(size))
        };
        div()
            .absolute()
            .inset_0()
            .opacity(shown)
            .child(
                centered(size * 0.7)
                    .mt(px(8. - size * 0.35))
                    .rounded_full()
                    .shadow(vec![glow(
                        fade(brand(CommunityAction::Joined), 55.),
                        13. * SCALE,
                        0.,
                    )]),
            )
            .child(centered(size).child(img("images/glyph-app-icon.png").size_full()))
    }
}

fn center_band(width: Pixels, top: f32, color: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(top))
        .flex()
        .justify_center()
        .child(
            div()
                .w(width)
                .h(px(120.))
                .rounded_full()
                .shadow(vec![glow(color, 34., -26.)]),
        )
}

impl Render for Hero {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.clock.seconds(window, cx);
        let orbits = [STAR_ORBIT, DISCORD_ORBIT, MOTE_ORBIT];
        let satellites = orbits.iter().map(|orbit| self.satellite(orbit, now, cx));
        let (front, back): (Vec<_>, Vec<_>) = satellites.partition(|(is_front, _)| *is_front);
        let elements = |list: Vec<(bool, AnyElement)>| list.into_iter().map(|(_, dot)| dot);
        let twinkle = 0.7 * (0.15 + 0.7 * swing(now, TWINKLE_SECONDS));
        let surface = cx.theme().colors.bg_primary;
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(HEIGHT))
            .overflow_hidden()
            .rounded_t(px(20.))
            .bg(linear_gradient(
                180.,
                linear_color_stop(hex(0x080c22), 0.),
                linear_color_stop(hex(0x141a3f), 1.),
            ))
            .child(center_band(px(420.), 110., hex(0x3a3f9e)))
            .child(stars(&STEADY_STARS, 0.7))
            .child(stars(&TWINKLING_STARS, twinkle))
            .child(
                self.aurora(CommunityAction::Starred, now, cx)
                    .top(px(18.))
                    .left(relative(0.06)),
            )
            .child(
                self.aurora(CommunityAction::Joined, now, cx)
                    .top(px(40.))
                    .right(relative(0.04)),
            )
            .child(ring(145., fade(white(), 18.), true))
            .child(ring(98., fade(white(), 12.), false))
            .children(elements(back))
            .child(self.core(now))
            .children(elements(front))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(relative(0.28))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(surface.opacity(0.), 0.),
                        linear_color_stop(surface, 1.),
                    )),
            )
    }
}
