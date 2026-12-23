use std::{cell::Cell, rc::Rc};

use gpui::{
    App, BorderStyle, Bounds, BoxShadow, Corners, Edges, Hsla, IntoElement, Pixels, Styled as _,
    Window, canvas, point, px, quad, size, transparent_black,
};
use gpui_base::Spring;

use super::sprung;

const SETTLED: f32 = 0.1;

#[derive(Clone)]
pub struct Pill {
    pub fill: Hsla,
    pub radius: Pixels,
    pub shadow: Vec<BoxShadow>,
    pub spring: Spring,
}

impl Pill {
    pub fn new(fill: Hsla, radius: Pixels, spring: Spring) -> Self {
        Self {
            fill,
            radius,
            shadow: Vec::new(),
            spring,
        }
    }

    pub fn shadow(mut self, shadow: Vec<BoxShadow>) -> Self {
        self.shadow = shadow;
        self
    }

    fn paint(self, place: Bounds<Pixels>, window: &mut Window) {
        let corners = Corners::all(self.radius);
        window.paint_drop_shadows(place, corners, &self.shadow);
        window.paint_quad(quad(
            place,
            corners,
            self.fill,
            Edges::default(),
            transparent_black(),
            BorderStyle::default(),
        ));
    }
}

#[derive(Default)]
pub struct PillTrack(Rc<Cell<Option<Bounds<Pixels>>>>);

impl PillTrack {
    pub fn mark(&self) -> impl IntoElement + use<> {
        let chosen = self.0.clone();
        canvas(
            move |bounds, _, _| chosen.set(Some(bounds)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub fn pill(&self, pill: Pill) -> impl IntoElement + use<> {
        let chosen = self.0.clone();
        canvas(
            |_, _, _| {},
            move |area, _, window, cx| {
                if let Some(chosen) = chosen.get() {
                    let place = glided(area, chosen, pill.spring, window, cx);
                    pill.paint(place, window);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

fn glided(
    area: Bounds<Pixels>,
    chosen: Bounds<Pixels>,
    spring: Spring,
    window: &mut Window,
    cx: &mut App,
) -> Bounds<Pixels> {
    let spring = spring.with_epsilon(SETTLED);
    let mut follow =
        |id: &'static str, target: Pixels| px(sprung(id, target.as_f32(), spring, window, cx));
    let origin = point(
        follow("pill-left", chosen.left() - area.left()),
        follow("pill-top", chosen.top() - area.top()),
    );
    let size = size(
        follow("pill-width", chosen.size.width),
        follow("pill-height", chosen.size.height),
    );
    Bounds::new(area.origin + origin, size)
}
