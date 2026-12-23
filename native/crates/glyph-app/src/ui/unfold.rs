use gpui::{AnyElement, App, ElementId, Window, div, prelude::*};
use gpui_base::MotionReveal;

use super::sprung;
use crate::theme::motion::UNFOLD;

pub fn unfolding(
    id: impl Into<ElementId>,
    is_open: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if is_open { 1. } else { 0. };
    sprung((id.into(), "unfolding"), target, UNFOLD, window, cx).clamp(0., 1.)
}

pub fn unfold(id: impl Into<ElementId>, shown: f32, content: AnyElement) -> AnyElement {
    let content = div().opacity(shown).child(content).into_any_element();
    MotionReveal::new(id, shown, content).into_any_element()
}
