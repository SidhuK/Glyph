use gpui::{
    App, ElementId, Entity, HitboxBehavior, Hsla, IntoElement, MouseMoveEvent, Styled as _, Window,
    canvas,
};

use super::animate;
use crate::theme::{
    color::mix,
    motion::{Curve, FAST},
};

pub struct Hovering {
    pub shown: f32,
    state: Entity<bool>,
}

pub fn hovering(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Hovering {
    let id = id.into();
    let state = window.use_keyed_state((id.clone(), "hovered"), cx, |_, _| false);
    let target = if *state.read(cx) { 1. } else { 0. };
    let shown = animate((id, "hover"), target, (FAST, Curve::Ease), window, cx);
    Hovering { shown, state }
}

impl Hovering {
    pub fn ink(&self, resting: Hsla, hovered: Hsla) -> Hsla {
        mix(hovered, self.shown * 100., resting)
    }

    pub fn marker(&self) -> impl IntoElement + use<> {
        let state = self.state.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, cx| {
                let follow = move |window: &Window, cx: &mut App| {
                    let is_hovered = hitbox.is_hovered(window) && !cx.has_active_drag();
                    if *state.read(cx) != is_hovered {
                        state.write(cx, is_hovered);
                    }
                };
                follow(window, cx);
                window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() {
                        follow(window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
}
