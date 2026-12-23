use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, AppContext as _, AvailableSpace, DispatchPhase,
    ElementId, Entity, Global, IntoElement, MouseUpEvent, ParentElement, Pixels, Point, Render,
    Styled, Window, canvas,
};

use crate::theme::motion::Curve;

const HOMING: Duration = Duration::from_millis(250);

#[derive(Clone)]
struct Flight {
    from: Point<Pixels>,
    began: Instant,
}

#[derive(Clone)]
struct Homing {
    key: ElementId,
    ghost: AnyView,
    grip: Point<Pixels>,
    home: Rc<Cell<Point<Pixels>>>,
    window: AnyWindowHandle,
    flight: Option<Flight>,
}

#[derive(Default)]
struct Carried(Option<Homing>);

impl Global for Carried {}

fn carried(cx: &App) -> Option<&Homing> {
    cx.try_global::<Carried>()?.0.as_ref()
}

pub fn carry<W: Render>(
    key: ElementId,
    ghost: W,
    grip: Point<Pixels>,
    window: &Window,
    cx: &mut App,
) -> Entity<W> {
    let ghost = cx.new(|_| ghost);
    let homing = Homing {
        key,
        ghost: ghost.clone().into(),
        grip,
        home: Rc::new(Cell::new(window.mouse_position() - grip)),
        window: window.window_handle(),
        flight: None,
    };
    cx.set_global(Carried(Some(homing)));
    ghost
}

pub fn landed(cx: &mut App) {
    cx.set_global(Carried(None));
}

fn let_go(window: &mut Window, cx: &mut App) {
    let Some(mut homing) = carried(cx).cloned() else {
        return;
    };
    if homing.flight.is_some() || cx.reduce_motion() {
        return landed(cx);
    }
    homing.flight = Some(Flight {
        from: window.mouse_position() - homing.grip,
        began: cx.background_executor().now(),
    });
    cx.set_global(Carried(Some(homing)));
    window.refresh();
}

pub trait Homes: Styled + ParentElement + Sized {
    fn homes(self, key: &ElementId, is_dragged: bool, opacity: f32, cx: &App) -> Self {
        let own = carried(cx).filter(|homing| homing.key == *key);
        let is_away = is_dragged || own.is_some_and(|homing| homing.flight.is_some());
        let away = if is_away { self.opacity(opacity) } else { self };
        away.children(own.map(|homing| {
            let home = homing.home.clone();
            canvas(
                move |bounds, _, _| home.set(bounds.origin),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0()
        }))
    }
}

impl<T: Styled + ParentElement> Homes for T {}

fn fly(window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let homing = carried(cx)?.clone();
    let flight = homing.flight?;
    if homing.window != window.window_handle() {
        return None;
    }
    let elapsed = cx
        .background_executor()
        .now()
        .saturating_duration_since(flight.began);
    let share = elapsed.as_secs_f32() / HOMING.as_secs_f32();
    if share >= 1. {
        landed(cx);
        window.on_next_frame(|window, _| window.refresh());
    }
    let left = 1. - Curve::Ease.sample(share.min(1.));
    let home = homing.home.get();
    let place = home + (flight.from - home).map(|side| side * left);
    window.request_animation_frame();
    let mut ghost = homing.ghost.into_any_element();
    ghost.prepaint_as_root(place, AvailableSpace::min_size(), window, cx);
    Some(ghost)
}

pub(super) fn homing_layer() -> impl IntoElement {
    canvas(
        |_, window, cx| fly(window, cx),
        |_, ghost, window, cx| {
            window.on_mouse_event(|_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && cx.has_active_drag() {
                    window.defer(cx, let_go);
                }
            });
            if let Some(mut ghost) = ghost {
                ghost.paint(window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, Modifiers, MouseButton, TestAppContext, VisualTestContext, div, point, prelude::*,
        px,
    };

    use super::*;
    use crate::app::testing::TestApp;

    #[derive(Clone)]
    struct Parcel;

    impl Render for Parcel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size(px(20.)).debug_selector(|| "parcel".into())
        }
    }

    struct Page;

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let key = ElementId::from("source");
            let source = div()
                .id(key.clone())
                .absolute()
                .size(px(20.))
                .homes(&key, false, 0.5, cx)
                .on_drag(Parcel, move |parcel, grip, window, cx| {
                    carry(key.clone(), parcel.clone(), grip, window, cx)
                });
            let target = div()
                .id("target")
                .absolute()
                .left(px(200.))
                .size(px(50.))
                .on_drop(|_: &Parcel, _, cx| landed(cx));
            div()
                .size_full()
                .child(source)
                .child(target)
                .child(homing_layer())
        }
    }

    fn drag_to(x: f32, cx: &mut VisualTestContext) {
        let (start, end) = (point(px(10.), px(10.)), point(px(x), px(10.)));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        let begun = point(px(14.), px(10.));
        cx.simulate_mouse_move(begun, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
    }

    fn is_flying(cx: &mut VisualTestContext) -> bool {
        cx.update(|_, cx| carried(cx).is_some_and(|homing| homing.flight.is_some()))
    }

    #[gpui::test]
    fn an_item_nobody_takes_flies_home(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        cx.update(|cx| cx.set_reduce_motion(false));
        let (page, cx) = cx.add_window_view(|_, _| Page);
        cx.run_until_parked();
        drag_to(120., cx);
        assert!(is_flying(cx));
        let shown = cx.debug_bounds("parcel").map(|bounds| bounds.left());
        assert!(shown.is_some_and(|left| left > px(50.)), "{shown:?}");
        cx.executor().advance_clock(HOMING);
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(!is_flying(cx));
    }

    #[gpui::test]
    fn an_item_that_is_taken_stays_there(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        cx.update(|cx| cx.set_reduce_motion(false));
        let (_, cx) = cx.add_window_view(|_, _| Page);
        cx.run_until_parked();
        drag_to(220., cx);
        assert!(!is_flying(cx));
    }

    #[gpui::test]
    fn reduced_motion_never_flies(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        let (_, cx) = cx.add_window_view(|_, _| Page);
        cx.run_until_parked();
        drag_to(120., cx);
        assert!(!is_flying(cx));
    }
}
