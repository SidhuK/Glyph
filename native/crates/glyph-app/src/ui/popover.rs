use std::{any::type_name, cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, ElementId, IntoElement, MouseButton, Pixels, Point,
    RenderOnce, StyleRefinement, Styled, Window, deferred, div, point, prelude::*, px,
};
use gpui_base::{
    POPUP_PRIORITY, Popover as BasePopover, PopoverState, Popup, Positioner, Selectable,
    StyledExt as _, actions::Confirm, layer_priority,
};

use super::{animate, drift::drift, sprung};
use crate::theme::motion::{Curve, MENU_IN, MENU_OUT, POP};

const TRIGGER_GAP: f32 = 4.;
const WINDOW_MARGIN: f32 = 8.;
const POP_TRAVEL: f32 = 10.;
const MENU_TRAVEL: f32 = 6.;
const KEY_CONTEXT: &str = "Popover";

type Trigger = Box<dyn FnOnce(bool) -> AnyElement>;
type Content =
    Box<dyn FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> AnyElement>;
type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
struct Place {
    corner: Point<Pixels>,
    is_above: bool,
}

#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    style: StyleRefinement,
    anchor: Anchor,
    offset: Pixels,
    open: Option<bool>,
    is_menu: bool,
    trigger: Option<Trigger>,
    content: Option<Content>,
    on_open_change: Option<ChangeHandler>,
}

pub fn popover(id: impl Into<ElementId>) -> Popover {
    Popover {
        id: id.into(),
        style: StyleRefinement::default(),
        anchor: Anchor::TopLeft,
        offset: px(TRIGGER_GAP),
        open: None,
        is_menu: false,
        trigger: None,
        content: None,
        on_open_change: None,
    }
}

impl Popover {
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    pub fn offset(mut self, offset: Pixels) -> Self {
        self.offset = offset;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub(super) fn like_menu(mut self) -> Self {
        self.is_menu = true;
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Box::new(handler));
        self
    }

    pub fn trigger(mut self, trigger: impl Selectable + IntoElement + 'static) -> Self {
        self.trigger = Some(Box::new(move |is_open| {
            let open = trigger.is_open() || is_open;
            trigger.open(open).into_any_element()
        }));
        self
    }

    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |state, window, cx| {
            content(state, window, cx).into_any_element()
        }));
        self
    }

    fn shown(&self, is_open: bool, window: &mut Window, cx: &mut App) -> f32 {
        let id = (self.id.clone(), "shown");
        let target = if is_open { 1. } else { 0. };
        match (self.is_menu, is_open) {
            (true, true) => animate(id, target, (MENU_IN, Curve::EaseOut), window, cx),
            (true, false) => animate(id, target, (MENU_OUT, Curve::Linear), window, cx),
            (false, _) => sprung(id, target, POP, window, cx),
        }
    }

    fn shift(&self, shown: f32, is_above: bool) -> Point<Pixels> {
        let travel = if self.is_menu {
            MENU_TRAVEL
        } else {
            POP_TRAVEL
        };
        let away = if is_above { travel } else { -travel };
        point(px(0.), px(away * (1. - shown)))
    }
}

impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = within_base(window, |window| {
            window.use_keyed_state(self.id.clone(), cx, |_, cx| PopoverState::new(false, cx))
        });
        let is_open = self.open.unwrap_or_else(|| state.read(cx).is_open());
        let shown = self.shown(is_open, window, cx);
        let held = window.use_keyed_state((self.id.clone(), "place"), cx, |_, _| {
            Rc::new(Cell::new(Place {
                corner: Point::default(),
                is_above: is_above(self.anchor),
            }))
        });
        let held = held.read(cx).clone();
        let place = held.get();
        let shift = self.shift(shown, place.is_above);
        let trigger = self.trigger.map(|trigger| trigger(is_open));
        let Some(content) = self.content else {
            return div().children(trigger).into_any_element();
        };
        if is_open || shown <= 0. {
            let (anchor, offset) = (self.anchor, self.offset);
            return BasePopover::new(self.id)
                .anchor(anchor)
                .offset(offset)
                .on_position(move |position, trigger| {
                    held.set(Place {
                        corner: corner(anchor, trigger, offset),
                        is_above: position.bounds.top() < trigger.top(),
                    });
                })
                .refine_style(&self.style)
                .when_some(self.open, |popover, open| popover.open(open))
                .when_some(self.on_open_change, |popover, handler| {
                    popover.on_open_change(handler)
                })
                .when_some(trigger, |popover, trigger| {
                    popover.trigger_with(move |_, _, _| trigger)
                })
                .content(move |state, window, cx| drift(content(state, window, cx), shown, shift))
                .into_any_element();
        }
        state.update(cx, |state, cx| state.sync_open(false, window, cx));
        let content = within_base(window, |window| {
            state.update(cx, |state, cx| content(state, window, cx))
        });
        div()
            .id(self.id)
            .key_context(KEY_CONTEXT)
            .children(trigger)
            .on_action({
                let state = state.clone();
                move |_: &Confirm, window, cx| {
                    state.update(cx, |state, cx| state.show(window, cx));
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| state.show(window, cx));
            })
            .child(
                deferred(
                    Positioner::corner(self.anchor, place.corner)
                        .margin(px(WINDOW_MARGIN))
                        .child(
                            drift(div().id("content").child(content), shown, shift).leaving(true),
                        ),
                )
                .with_priority(layer_priority(POPUP_PRIORITY)),
            )
            .refine_style(&self.style)
            .into_any_element()
    }
}

fn within_base<R>(window: &mut Window, run: impl FnOnce(&mut Window) -> R) -> R {
    window.with_id(type_name::<BasePopover>(), run)
}

fn is_above(anchor: Anchor) -> bool {
    matches!(
        anchor,
        Anchor::BottomLeft | Anchor::BottomRight | Anchor::BottomCenter
    )
}

fn corner(anchor: Anchor, trigger: Bounds<Pixels>, offset: Pixels) -> Point<Pixels> {
    let edge = Popup::resolved_corner(anchor, trigger);
    let drop = if is_above(anchor) { -offset } else { offset };
    edge + point(px(0.), trigger.size.height + drop)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Modifiers, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{app::testing::TestApp, ui::Pressable};

    struct Page;

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            popover("choices")
                .trigger(Pressable::new("trigger").size(px(20.)))
                .content(|_, _, _| {
                    div()
                        .debug_selector(|| "choices".into())
                        .size(px(40.))
                        .child("Choices")
                })
        }
    }

    fn is_drawn(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("choices").is_some()
    }

    fn wait(cx: &mut VisualTestContext) {
        for _ in 0..40 {
            cx.executor().advance_clock(Duration::from_millis(25));
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
    }

    fn press_trigger(cx: &mut VisualTestContext) {
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
    }

    #[gpui::test]
    fn a_closing_popover_stays_until_it_has_faded(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        cx.update(|cx| cx.set_reduce_motion(false));
        let (_, cx) = cx.add_window_view(|_, _| Page);
        cx.run_until_parked();
        press_trigger(cx);
        assert!(is_drawn(cx));
        wait(cx);
        cx.simulate_keystrokes("escape");
        assert!(is_drawn(cx));
        press_trigger(cx);
        wait(cx);
        assert!(is_drawn(cx));
        cx.simulate_keystrokes("escape");
        wait(cx);
        assert!(!is_drawn(cx));
    }

    #[gpui::test]
    fn reduced_motion_closes_a_popover_at_once(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        let (_, cx) = cx.add_window_view(|_, _| Page);
        cx.run_until_parked();
        press_trigger(cx);
        assert!(is_drawn(cx));
        cx.simulate_keystrokes("escape");
        assert!(!is_drawn(cx));
    }
}
