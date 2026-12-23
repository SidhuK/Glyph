mod orbits;
mod ribbon;
mod rubik;
mod shapes;
mod sphere;

use std::{sync::LazyLock, time::Instant};

use gpui::{
    App, IntoElement, Pixels, RenderOnce, Window, canvas, fill, point, prelude::*, px, size,
};

use self::sphere::Dot;
use crate::theme::ActiveTheme as _;

pub const ORB_SIZE: f32 = 20.;
const RADIUS: f32 = ORB_SIZE / 2.;
const STILL_AT: f32 = 0.6;
const FAINTEST: f32 = 0.02;
const LOOP_SECONDS: f32 = 3600.;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbState {
    Working,
    Solving,
    Composing,
    Shaping,
}

impl OrbState {
    fn speed(self) -> f32 {
        match self {
            Self::Working => 3.9,
            Self::Solving => 1.95,
            Self::Composing => 3.12,
            Self::Shaping => 2.08,
        }
    }

    fn smallest(self) -> f32 {
        match self {
            Self::Shaping => 0.25,
            Self::Working | Self::Solving | Self::Composing => 0.3,
        }
    }

    fn dots(self, time: f32) -> Vec<Dot> {
        let mut dots = match self {
            Self::Working => orbits::dots(time),
            Self::Solving => rubik::dots(time),
            Self::Composing => ribbon::dots(time),
            Self::Shaping => shapes::dots(time),
        };
        dots.sort_by(|a, b| a.z.total_cmp(&b.z));
        dots
    }
}

#[derive(IntoElement)]
pub struct Orb(pub OrbState);

impl RenderOnce for Orb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.0;
        let (is_dark, is_still) = (cx.theme().is_dark(), cx.reduce_motion());
        canvas(
            |_, _, _| {},
            move |area, _, window, _| {
                let seconds = STARTED.elapsed().as_secs_f32() % LOOP_SECONDS;
                let time = if is_still {
                    STILL_AT
                } else {
                    seconds * state.speed()
                };
                for dot in state.dots(time) {
                    if dot.alpha < FAINTEST {
                        continue;
                    }
                    let white = dot.white.clamp(0., 1.);
                    let shade = if is_dark { 1. - white } else { white };
                    let radius = px(dot.radius.max(state.smallest()));
                    let corner = area.origin + point(px(dot.x) - radius, px(dot.y) - radius);
                    let bounds = gpui::Bounds::new(corner, size(radius * 2., radius * 2.));
                    let color = gpui::hsla(0., 0., shade, dot.alpha);
                    window.paint_quad(fill(bounds, color).corner_radii(radius));
                }
                if !is_still {
                    window.request_animation_frame();
                }
            },
        )
        .flex_none()
        .size(Pixels::from(ORB_SIZE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_orb_stays_inside_its_square() {
        for state in [
            OrbState::Working,
            OrbState::Solving,
            OrbState::Composing,
            OrbState::Shaping,
        ] {
            for step in 0..200 {
                let dots = state.dots(step as f32 * 0.37);
                assert!(!dots.is_empty());
                for dot in dots {
                    let (left, right) = (dot.x - dot.radius, dot.x + dot.radius);
                    let (top, bottom) = (dot.y - dot.radius, dot.y + dot.radius);
                    let inside = left.min(top) > -1. && right.max(bottom) < ORB_SIZE + 1.;
                    assert!(inside, "{state:?} {dot:?}");
                }
            }
        }
    }
}
