use std::time::Duration;

use gpui::{App, ElementId, Window};
use gpui_base::{Interpolate, Spring, Transition, TransitionId};

use crate::theme::motion::Curve;

pub fn animate<T: Interpolate + PartialEq + 'static>(
    id: impl Into<TransitionId>,
    target: T,
    (duration, curve): (Duration, Curve),
    window: &mut Window,
    cx: &mut App,
) -> T {
    let policy = Transition::new(duration).ease(move |progress| curve.sample(progress));
    gpui_base::transition(id, target, policy, window, cx)
}

pub fn animate_late<T: Interpolate + PartialEq + 'static>(
    id: impl Into<TransitionId>,
    target: T,
    (duration, curve): (Duration, Curve),
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let policy = Transition::new(duration)
        .ease(move |progress| curve.sample(progress))
        .delay(delay);
    gpui_base::transition(id, target, policy, window, cx)
}

pub fn sprung(
    id: impl Into<TransitionId>,
    target: f32,
    spring: Spring,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    gpui_base::spring(id, target, spring, window, cx)
}

pub fn presence(
    id: impl Into<ElementId>,
    is_present: bool,
    entry: (Duration, Curve),
    exit: (Duration, Curve),
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let id = id.into();
    let was_drawn = window.use_keyed_state((id.clone(), "drawn"), cx, |_, _| false);
    let is_first = !*was_drawn.read(cx) && !cx.reduce_motion();
    if is_first {
        was_drawn.write(cx, true);
        window.request_animation_frame();
    }
    let is_shown = is_present && !is_first;
    animate(
        (id, "present"),
        if is_shown { 1. } else { 0. },
        if is_present { entry } else { exit },
        window,
        cx,
    )
}

pub fn arrival(
    id: impl Into<ElementId>,
    spring: Spring,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let id = id.into();
    let now = cx.background_executor().now();
    let began = window.use_keyed_state((id.clone(), "began"), cx, |_, _| now);
    let elapsed = now.saturating_duration_since(*began.read(cx));
    let has_begun = cx.reduce_motion() || (!elapsed.is_zero() && elapsed >= delay);
    if !has_begun {
        window.request_animation_frame();
    }
    let target = if has_begun { 1. } else { 0. };
    sprung((id, "arrival"), target, spring, window, cx)
}
