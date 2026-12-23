use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Styled as _, Window, canvas, px,
};

use crate::theme::motion::Curve;

const STILL: f32 = 0.5;

#[derive(Clone, Default)]
pub struct GlideArea(Rc<Cell<Bounds<Pixels>>>);

impl GlideArea {
    pub fn marker(&self) -> impl IntoElement + use<> {
        let area = self.0.clone();
        canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }
}

#[derive(Clone, Copy)]
struct Course {
    rest: Point<Pixels>,
    room: Pixels,
    from: Point<Pixels>,
    began: Instant,
}

impl Course {
    fn starting_at(rest: Point<Pixels>, room: Pixels, now: Instant) -> Self {
        Self {
            rest,
            room,
            from: Point::default(),
            began: now,
        }
    }

    fn progress(&self, duration: Duration, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.began);
        (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.)
    }

    fn offset(&self, (duration, curve): (Duration, Curve), now: Instant) -> Point<Pixels> {
        let left = 1. - curve.sample(self.progress(duration, now));
        self.from.map(|side| side * left)
    }

    fn follow(
        self,
        rest: Point<Pixels>,
        room: Pixels,
        glides: bool,
        motion: (Duration, Curve),
        now: Instant,
    ) -> Self {
        if (room - self.room).abs() > px(STILL) {
            return Self::starting_at(rest, room, now);
        }
        let moved = self.rest - rest;
        let is_still = moved.x.abs() <= px(STILL) && moved.y.abs() <= px(STILL);
        if is_still || !glides {
            return Self { rest, ..self };
        }
        Self {
            rest,
            room,
            from: self.offset(motion, now) + moved,
            began: now,
        }
    }
}

pub struct Glide {
    id: ElementId,
    area: GlideArea,
    motion: (Duration, Curve),
    glides: bool,
    child: AnyElement,
}

pub fn glide(
    id: impl Into<ElementId>,
    area: &GlideArea,
    motion: (Duration, Curve),
    child: impl IntoElement,
) -> Glide {
    Glide {
        id: id.into(),
        area: area.clone(),
        motion,
        glides: true,
        child: child.into_any_element(),
    }
}

impl Glide {
    pub fn only_when(mut self, glides: bool) -> Self {
        self.glides = glides;
        self
    }
}

impl Element for Glide {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let area = self.area.0.get();
        let rest = bounds.origin - area.origin;
        let room = area.size.width;
        let now = cx.background_executor().now();
        let held = window.use_keyed_state((self.id.clone(), "glide"), cx, |_, _| {
            Course::starting_at(rest, room, now)
        });
        let glides = self.glides && !cx.reduce_motion();
        let course = held.read(cx).follow(rest, room, glides, self.motion, now);
        held.update(cx, |held, _| *held = course);
        let is_moving = course.from != Point::default()
            && course.progress(self.motion.0, now) < 1.
            && !cx.reduce_motion();
        let offset = if is_moving {
            window.request_animation_frame();
            course.offset(self.motion, now)
        } else {
            Point::default()
        };
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::*;

    const MOTION: (Duration, Curve) = (Duration::from_millis(100), Curve::Linear);

    fn at(x: f32) -> Point<Pixels> {
        point(px(x), px(0.))
    }

    #[test]
    fn a_turned_glide_goes_on_from_where_it_is() {
        let start = Instant::now();
        let middle = start + Duration::from_millis(50);
        let course = Course::starting_at(at(0.), px(300.), start).follow(
            at(100.),
            px(300.),
            true,
            MOTION,
            start,
        );
        assert_eq!(course.offset(MOTION, start), at(-100.));
        assert_eq!(course.offset(MOTION, middle), at(-50.));
        let back = course.follow(at(0.), px(300.), true, MOTION, middle);
        assert_eq!(back.offset(MOTION, middle), at(50.));
        let end = middle + Duration::from_millis(100);
        assert_eq!(back.offset(MOTION, end), at(0.));
    }

    #[test]
    fn a_resized_area_moves_its_items_at_once() {
        let now = Instant::now();
        let course = Course::starting_at(at(0.), px(300.), now);
        let wider = course.follow(at(40.), px(400.), true, MOTION, now);
        assert_eq!(wider.offset(MOTION, now), at(0.));
        let quiet = course.follow(at(40.), px(300.), false, MOTION, now);
        assert_eq!(quiet.offset(MOTION, now), at(0.));
    }
}
