use std::time::Instant;

use gpui::{App, Styled, Window, prelude::*, px};

use crate::theme::motion::Curve;

const RISE_SECONDS: f32 = 0.5;
const RISE_TRAVEL: f32 = 8.;
const SETTLED: f32 = 60.;

pub(super) struct Clock(Instant);

impl Clock {
    pub fn start() -> Self {
        Self(Instant::now())
    }

    pub fn seconds(&self, window: &Window, cx: &App) -> f32 {
        if cx.reduce_motion() {
            return SETTLED;
        }
        window.request_animation_frame();
        self.0.elapsed().as_secs_f32()
    }
}

pub(super) fn progress(now: f32, delay: f32, duration: f32) -> f32 {
    ((now - delay) / duration).clamp(0., 1.)
}

pub(super) fn swing(now: f32, period: f32) -> f32 {
    let turn = (now / period).rem_euclid(2.);
    gpui::ease_in_out(if turn > 1. { 2. - turn } else { turn })
}

pub(super) fn between(stops: &[(f32, f32)], at: f32) -> f32 {
    let Some(next) = stops.iter().position(|(stop, _)| *stop >= at) else {
        return stops.last().map_or(0., |(_, value)| *value);
    };
    let (end, last) = stops[next];
    let Some((start, first)) = next.checked_sub(1).map(|before| stops[before]) else {
        return last;
    };
    first + (last - first) * (at - start) / (end - start).max(f32::EPSILON)
}

pub(super) trait Rises: Styled + Sized {
    fn rises(self, delay: f32, now: f32) -> Self {
        let shown = Curve::Ease.sample(progress(now, delay, RISE_SECONDS));
        self.relative()
            .top(px(RISE_TRAVEL * (1. - shown)))
            .opacity(shown)
    }
}

impl Rises for gpui::Div {}

pub(super) fn when_moving<E: IntoElement>(cx: &App, build: impl FnOnce() -> E) -> Option<E> {
    (!cx.reduce_motion()).then(build)
}
