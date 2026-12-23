use gpui::{AnyElement, App, ElementId, Window, div, prelude::*};
use gpui_base::MotionReveal;

use super::animate;
use crate::theme::motion::{Curve, UNFOLD};

pub fn unfolding(
    id: impl Into<ElementId>,
    is_open: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if is_open { 1. } else { 0. };
    animate(
        (id.into(), "unfolding"),
        target,
        (UNFOLD, Curve::Soft),
        window,
        cx,
    )
}

pub fn unfold(id: impl Into<ElementId>, shown: f32, content: AnyElement) -> AnyElement {
    let content = div().opacity(shown).child(content).into_any_element();
    MotionReveal::new(id, shown, content).into_any_element()
}
