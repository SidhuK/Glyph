use std::rc::Rc;

use gpui::{
    App, Axis, ClickEvent, DragMoveEvent, ElementId, InteractiveElement, IntoElement, Pixels,
    Point, RenderOnce, Size, Window, div, prelude::*, px,
};

use super::button::ClickHandler;
use crate::theme::{ActiveTheme as _, color::fade};

const HIT_AREA: f32 = 8.;
const LINE: f32 = 2.;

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
    on_reset: Option<ClickHandler>,
}

impl ResizeHandle {
    pub fn new(id: impl Into<ElementId>, axis: Axis) -> Self {
        Self {
            id: id.into(),
            axis,
            on_reset: None,
        }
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = fade(cx.theme().colors.interactive_accent, 60.);
        let group = "resize-handle";
        let (area, mark) = match self.axis {
            Axis::Horizontal => (
                div().w(px(HIT_AREA)).h_full().ml(px(-HIT_AREA / 2.)).mr(px(-HIT_AREA / 2.)).cursor_col_resize(),
                div().w(px(LINE)).h_full().mx_auto(),
            ),
            Axis::Vertical => (
                div().h(px(HIT_AREA)).w_full().mt(px(-HIT_AREA / 2.)).mb(px(-HIT_AREA / 2.)).cursor_row_resize(),
                div().h(px(LINE)).w_full().my(px((HIT_AREA - LINE) / 2.)),
            ),
        };
        area.id(self.id.clone())
            .group(group)
            .flex_none()
            .occlude()
            .child(mark.group_hover(group, move |style| style.bg(line)))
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
