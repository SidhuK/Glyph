use std::time::Duration;

use gpui::{App, SharedString, Window};
use gpui_base::{Interpolate, Transition};

use crate::theme::motion::Curve;

pub fn animate<T: Interpolate + PartialEq + 'static>(
    id: impl Into<SharedString>,
    target: T,
    (duration, curve): (Duration, Curve),
    window: &mut Window,
    cx: &mut App,
) -> T {
    let policy = Transition::new(duration).ease(move |progress| curve.sample(progress));
    gpui_base::transition(id.into(), target, policy, window, cx)
}
