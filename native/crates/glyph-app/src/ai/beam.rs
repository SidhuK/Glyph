use std::{f32::consts::TAU, sync::LazyLock, time::Instant};

use gpui::{
    App, Bounds, Hsla, IntoElement, Pixels, RenderOnce, Window, canvas, fill, hsla,
    linear_color_stop, linear_gradient, point, prelude::*, px, size,
};

use crate::theme::ActiveTheme as _;

const GLOW: f32 = 28.;
const STEP: f32 = 6.;
const BREATH_SECONDS: f32 = 3.4;
const HUE_SECONDS: f32 = 16.;
const STILL: f32 = 0.5;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

#[derive(Clone, Copy)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

struct Glow {
    area: Bounds<Pixels>,
    radius: f32,
    seconds: f32,
    is_dark: bool,
}

#[derive(IntoElement)]
pub struct Beam;

fn corner_inset(at: f32, length: f32, radius: f32) -> f32 {
    let from_corner = at.min(length - at).max(0.);
    let across = (radius - from_corner).max(0.);
    radius - (radius * radius - across * across).max(0.).sqrt()
}

impl Glow {
    fn color(&self, place: f32) -> (Hsla, f32) {
        let hue = (place + self.seconds / HUE_SECONDS).fract();
        let phase = (self.seconds / BREATH_SECONDS + place * 2.) * TAU;
        let breath = 0.775 + 0.225 * phase.sin();
        let lightness = if self.is_dark { 0.55 } else { 0.6 };
        (hsla(hue, 0.85, lightness, 1.), breath)
    }

    fn paint_edge(&self, edge: Edge, window: &mut Window) {
        let (width, height) = (
            f32::from(self.area.size.width),
            f32::from(self.area.size.height),
        );
        let length = match edge {
            Edge::Top | Edge::Bottom => width,
            Edge::Left | Edge::Right => height,
        };
        let (start, angle) = match edge {
            Edge::Top => (0., 180.),
            Edge::Right => (0.25, 270.),
            Edge::Bottom => (0.5, 0.),
            Edge::Left => (0.75, 90.),
        };
        let (line, glow) = if self.is_dark {
            (0.46, 0.13)
        } else {
            (0.2, 0.12)
        };
        let depth = GLOW.min(width / 2.).min(height / 2.);
        let steps = (length / STEP).ceil() as usize;
        for step in 0..steps {
            let from = step as f32 * STEP;
            let wide = STEP.min(length - from);
            let middle = from + wide / 2.;
            let inset = corner_inset(middle, length, self.radius);
            let (color, breath) = self.color(start + middle / length / 4.);
            let strip = |near: f32, far: f32| {
                let (x, y, w, h) = match edge {
                    Edge::Top => (from, near, wide, far - near),
                    Edge::Bottom => (from, height - far, wide, far - near),
                    Edge::Left => (near, from, far - near, wide),
                    Edge::Right => (width - far, from, far - near, wide),
                };
                let origin = self.area.origin + point(px(x), px(y));
                Bounds::new(origin, size(px(w), px(h)))
            };
            let fading = linear_gradient(
                angle,
                linear_color_stop(color.opacity(glow * breath), 0.),
                linear_color_stop(color.opacity(0.), 1.),
            );
            if inset < depth {
                window.paint_quad(fill(strip(inset, depth), fading));
            }
            let bright = color.opacity(line * breath);
            window.paint_quad(fill(strip(inset, inset + 1.), bright));
        }
    }
}

impl RenderOnce for Beam {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (is_dark, radius) = (theme.is_dark(), f32::from(theme.radius.r8));
        let is_still = cx.reduce_motion();
        canvas(
            |_, _, _| {},
            move |area, _, window, _| {
                let seconds = if is_still {
                    STILL
                } else {
                    STARTED.elapsed().as_secs_f32()
                };
                let glow = Glow {
                    area,
                    radius,
                    seconds,
                    is_dark,
                };
                for edge in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
                    glow.paint_edge(edge, window);
                }
                if !is_still {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .inset_0()
    }
}
