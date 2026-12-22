use std::rc::Rc;

use gpui::{
    App, Axis, ClickEvent, DragMoveEvent, ElementId, InteractiveElement, IntoElement, Pixels,
    Point, RenderOnce, Size, Window, div, prelude::*, px,
};

use super::button::ClickHandler;

const HIT_AREA: f32 = 8.;

#[derive(Clone)]
struct PaneDrag(ElementId);

impl Render for PaneDrag {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

#[derive(IntoElement)]
pub struct ResizeHandle {
    id: ElementId,
    axis: Axis,
    hit_area: Pixels,
    on_reset: Option<ClickHandler>,
}

impl ResizeHandle {
    pub fn new(id: impl Into<ElementId>, axis: Axis) -> Self {
        Self {
            id: id.into(),
            axis,
            hit_area: px(HIT_AREA),
            on_reset: None,
        }
    }

    pub fn hit_area(mut self, hit_area: Pixels) -> Self {
        self.hit_area = hit_area;
        self
    }

    pub fn on_reset(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ResizeHandle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (width, overlap) = (self.hit_area, -self.hit_area / 2.);
        let area = match self.axis {
            Axis::Horizontal => div().w(width).h_full().mx(overlap).cursor_col_resize(),
            Axis::Vertical => div().h(width).w_full().my(overlap).cursor_row_resize(),
        };
        area.id(self.id.clone())
            .flex_none()
            .occlude()
            .on_drag(PaneDrag(self.id), |drag, _, _, cx| {
                let drag = drag.clone();
                cx.new(|_| drag)
            })
            .when_some(self.on_reset, |area, reset| {
                area.on_click(move |event, window, cx| {
                    if event.click_count() == 2 {
                        reset(event, window, cx);
                    }
                })
            })
    }
}

pub trait ResizesPanes: InteractiveElement + Sized {
    fn on_pane_resize(
        self,
        handle: impl Into<ElementId>,
        resize: impl Fn(Point<Pixels>, Size<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        let handle = handle.into();
        self.on_drag_move(move |event: &DragMoveEvent<PaneDrag>, window, cx| {
            if event.drag(cx).0 == handle {
                let position = event.event.position - event.bounds.origin;
                resize(position, event.bounds.size, window, cx);
            }
        })
    }
}

impl<T: InteractiveElement> ResizesPanes for T {}
