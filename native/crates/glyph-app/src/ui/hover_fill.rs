use gpui::{
    App, Hitbox, HitboxBehavior, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Styled as _, Window, canvas, fill, transparent_black,
};

use super::animate;
use crate::theme::{
    color::mix,
    motion::{Curve, FAST},
};

#[derive(Clone, Copy)]
pub struct HoverFill {
    resting: Hsla,
    hovered: Hsla,
    pressed: Hsla,
    radius: Pixels,
}

impl HoverFill {
    pub fn new(hovered: Hsla, radius: Pixels) -> Self {
        Self {
            resting: transparent_black(),
            hovered,
            pressed: hovered,
            radius,
        }
    }

    pub fn resting(mut self, resting: Option<Hsla>) -> Self {
        self.resting = resting.unwrap_or(self.resting);
        self
    }

    pub fn pressed(mut self, pressed: Hsla) -> Self {
        self.pressed = pressed;
        self
    }

    fn paint(self, hitbox: &Hitbox, window: &mut Window, cx: &mut App) {
        let is_hovered = hitbox.is_hovered(window) && !cx.has_active_drag();
        let is_pressed = window.use_keyed_state("hover-fill-pressed", cx, |_, _| false);
        let target = if is_hovered { 1. } else { 0. };
        let shown = animate("hover-fill", target, (FAST, Curve::Ease), window, cx);
        if shown > 0. || self.resting.a > 0. {
            let color = if is_hovered && *is_pressed.read(cx) {
                self.pressed
            } else {
                self.hovered
            };
            let color = mix(color, shown * 100., self.resting);
            let quad = fill(hitbox.bounds, color).corner_radii(self.radius);
            window.paint_quad(quad);
        }
        let view = window.current_view();
        window.on_mouse_event({
            let hitbox = hitbox.clone();
            move |_: &MouseMoveEvent, phase, window, cx| {
                if phase.bubble() && hitbox.is_hovered(window) != is_hovered {
                    cx.notify(view);
                }
            }
        });
        window.on_mouse_event({
            let (hitbox, is_pressed) = (hitbox.clone(), is_pressed.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase.capture() && event.button == MouseButton::Left && hitbox.is_hovered(window)
                {
                    is_pressed.write(cx, true);
                }
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.capture() && *is_pressed.read(cx) {
                is_pressed.write(cx, false);
            }
        });
    }
}

pub trait HoverFilled: ParentElement + Sized {
    fn hover_fill(self, fill: HoverFill) -> Self {
        self.child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, cx| fill.paint(&hitbox, window, cx),
            )
            .absolute()
            .inset_0(),
        )
    }
}

impl<T: ParentElement> HoverFilled for T {}
