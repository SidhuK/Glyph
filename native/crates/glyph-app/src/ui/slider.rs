use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, DragMoveEvent, ElementId, EntityId, IntoElement, KeyDownEvent, MouseButton,
    Pixels, RenderOnce, Role, SharedString, Window, canvas, div, prelude::*, px, relative,
};

use super::FocusRing as _;
use crate::theme::{ActiveTheme as _, color::mix};

const TRACK_HEIGHT: f32 = 4.;
const SLIM_TRACK: f32 = 3.;
const SLIM_THUMB_INK: f32 = 82.;
const THUMB: f32 = 14.;
const THUMB_ROOM: f32 = 2.;

type ChangeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

struct SliderDrag(EntityId);

impl Render for SliderDrag {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderRange {
    pub min: f32,
    pub max: f32,
    pub step: f32,
}

impl SliderRange {
    fn snap(self, value: f32) -> f32 {
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    fn fraction(self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0., 1.)
    }

    fn at(self, fraction: f32) -> f32 {
        self.snap(self.min + (self.max - self.min) * fraction.clamp(0., 1.))
    }
}

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    range: SliderRange,
    is_slim: bool,
    name: SharedString,
    on_change: ChangeHandler,
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        value: f32,
        range: SliderRange,
        on_change: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            range,
            is_slim: false,
            name: SharedString::default(),
            on_change: Rc::new(on_change),
        }
    }

    pub fn named(mut self, name: SharedString) -> Self {
        self.name = name;
        self
    }

    pub fn slim(mut self) -> Self {
        self.is_slim = true;
        self
    }
}

fn fraction_at(position: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let usable = bounds.size.width - px(THUMB);
    (position - bounds.left() - px(THUMB / 2.)) / usable
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ());
        let owner = state.entity_id();
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        let theme = cx.theme();
        let colors = &theme.colors;
        let (value, range) = (self.value, self.range);
        let track = if self.is_slim {
            SLIM_TRACK
        } else {
            TRACK_HEIGHT
        };
        let room = if self.is_slim { 0. } else { THUMB_ROOM };
        let slim_thumb = match theme.is_dark() {
            true => mix(colors.text_primary, SLIM_THUMB_INK, colors.bg_primary),
            false => gpui::white(),
        };
        let slim_shadow = theme.thumb_shadow();
        let fraction = range.fraction(value);
        let change: ChangeHandler = Rc::new(move |next, window, cx| {
            if next != value {
                (self.on_change)(next, window, cx);
            }
        });
        let (pressed, dragged, keyed) = (change.clone(), change.clone(), change);
        div()
            .id(self.id)
            .role(Role::Slider)
            .aria_label(self.name)
            .aria_numeric_value(value.into())
            .aria_min_numeric_value(range.min.into())
            .aria_max_numeric_value(range.max.into())
            .relative()
            .flex()
            .w_full()
            .h(px(THUMB + room * 2.))
            .items_center()
            .tab_index(0)
            .rounded(px(THUMB / 2.))
            .focus_ring(cx)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(track))
                    .rounded(px(track / 2.))
                    .bg(colors.bg_active)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .h_full()
                            .w(relative(fraction))
                            .rounded(px(track / 2.))
                            .bg(colors.interactive_accent),
                    ),
            )
            .child(
                div().absolute().inset_0().pr(px(THUMB)).child(
                    div().relative().size_full().child(
                        div()
                            .absolute()
                            .left(relative(fraction))
                            .top(px(room))
                            .size(px(THUMB))
                            .rounded(px(THUMB / 2.))
                            .map(|thumb| match self.is_slim {
                                true => thumb.bg(slim_thumb).shadow(slim_shadow),
                                false => thumb
                                    .bg(colors.interactive_accent)
                                    .border_2()
                                    .border_color(colors.bg_primary),
                            }),
                    ),
                ),
            )
            .child(
                canvas(move |area, _, _| measured.set(area), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .on_mouse_down(MouseButton::Left, {
                let bounds = bounds.clone();
                move |event, window, cx| {
                    let fraction = fraction_at(event.position.x, bounds.get());
                    pressed(range.at(fraction), window, cx);
                }
            })
            .on_drag(SliderDrag(owner), |drag, _, _, cx| {
                let owner = drag.0;
                cx.new(|_| SliderDrag(owner))
            })
            .on_drag_move(move |event: &DragMoveEvent<SliderDrag>, window, cx| {
                if event.drag(cx).0 == owner {
                    let fraction = fraction_at(event.event.position.x, event.bounds);
                    dragged(range.at(fraction), window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let next = match event.keystroke.key.as_str() {
                    "left" | "down" => value - range.step,
                    "right" | "up" => value + range.step,
                    "home" => range.min,
                    "end" => range.max,
                    _ => return,
                };
                cx.stop_propagation();
                keyed(range.snap(next), window, cx);
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_snap_to_the_step_inside_the_range() {
        let range = SliderRange {
            min: 10.,
            max: 40.,
            step: 5.,
        };
        assert_eq!(range.at(0.5), 25.);
        assert_eq!(range.at(-1.), 10.);
        assert_eq!(range.at(2.), 40.);
        assert_eq!(range.snap(23.), 25.);
        assert_eq!(range.fraction(25.), 0.5);
    }
}
