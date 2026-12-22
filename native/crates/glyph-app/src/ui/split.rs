use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ElementId, IntoElement, RenderOnce, Window, div, prelude::*, px,
    relative,
};

use super::{ResizeHandle, ResizesPanes as _};
use crate::theme::ActiveTheme as _;

const DEFAULT_RATIO: f32 = 0.5;
const MIN_RATIO: f32 = 0.2;
const MAX_RATIO: f32 = 0.8;

type RatioHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    axis: Axis,
    ratio: f32,
    first: AnyElement,
    second: AnyElement,
    on_resize: RatioHandler,
}

impl Split {
    pub fn new(
        id: impl Into<ElementId>,
        ratio: f32,
        first: impl IntoElement,
        second: impl IntoElement,
        on_resize: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            ratio: ratio.clamp(MIN_RATIO, MAX_RATIO),
            first: first.into_any_element(),
            second: second.into_any_element(),
            on_resize: Rc::new(on_resize),
        }
    }

    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }
}

impl RenderOnce for Split {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let axis = self.axis;
        let handle: ElementId = (self.id.clone(), "handle").into();
        let line = cx.theme().colors.border_default;
        let (resize, reset) = (self.on_resize.clone(), self.on_resize);
        let first = div()
            .flex_none()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.first);
        let divider = div().flex_none().bg(line);
        let (first, divider, column) = match axis {
            Axis::Horizontal => (
                first.w(relative(self.ratio)).h_full(),
                divider.w(px(1.)),
                false,
            ),
            Axis::Vertical => (
                first.h(relative(self.ratio)).w_full(),
                divider.h(px(1.)),
                true,
            ),
        };
        div()
            .id(self.id)
            .flex()
            .when(column, |split| split.flex_col())
            .size_full()
            .on_pane_resize(handle.clone(), move |position, size, window, cx| {
                let ratio = match axis {
                    Axis::Horizontal => position.x / size.width,
                    Axis::Vertical => position.y / size.height,
                };
                resize(ratio.clamp(MIN_RATIO, MAX_RATIO), window, cx);
            })
            .child(first)
            .child(divider)
            .child(
                ResizeHandle::new(handle, axis)
                    .on_reset(move |_, window, cx| reset(DEFAULT_RATIO, window, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.second),
            )
    }
}
