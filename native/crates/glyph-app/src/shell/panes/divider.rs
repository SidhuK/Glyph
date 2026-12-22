use std::rc::Rc;

use glyph_core::workspace::split_layout::{
    DEFAULT_SPLIT_RATIO, MAX_SPLIT_RATIO, MIN_SPLIT_RATIO, SplitDirection,
};
use gpui::{
    App, Axis, ElementId, IntoElement, KeyDownEvent, RenderOnce, SharedString, Window, div,
    prelude::*, px, relative,
};

use crate::{
    theme::{ActiveTheme as _, color::fade},
    ui::ResizeHandle,
};

const HIT_AREA: f32 = 11.;
const GRIP: (f32, f32) = (5., 44.);
const STEP: f64 = 0.02;
const LARGE_STEP: f64 = 0.05;

pub(super) type Resize = Rc<dyn Fn(f64, &mut App)>;

#[derive(IntoElement)]
pub(super) struct PaneDivider {
    id: SharedString,
    direction: SplitDirection,
    ratio: f64,
    resize: Resize,
}

fn stepped(key: &str, large: bool, direction: SplitDirection, ratio: f64) -> Option<f64> {
    let step = if large { LARGE_STEP } else { STEP };
    match (direction, key) {
        (SplitDirection::Horizontal, "left") | (SplitDirection::Vertical, "up") => {
            Some(ratio - step)
        }
        (SplitDirection::Horizontal, "right") | (SplitDirection::Vertical, "down") => {
            Some(ratio + step)
        }
        (_, "home") => Some(MIN_SPLIT_RATIO),
        (_, "end") => Some(MAX_SPLIT_RATIO),
        _ => None,
    }
}

impl PaneDivider {
    pub fn new(id: SharedString, direction: SplitDirection, ratio: f64, resize: Resize) -> Self {
        Self {
            id,
            direction,
            ratio,
            resize,
        }
    }

    pub fn handle(&self) -> ElementId {
        (ElementId::from(self.id.clone()), "divider").into()
    }
}

impl RenderOnce for PaneDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let handle = self.handle();
        let is_row = self.direction == SplitDirection::Horizontal;
        let axis = if is_row {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };
        let quiet = fade(colors.border_light, 72.);
        let group = SharedString::from(format!("{}-divider", self.id));
        let (reset, step) = (self.resize.clone(), self.resize);
        let (direction, ratio) = (self.direction, self.ratio);
        let grip = div()
            .flex_none()
            .rounded_full()
            .bg(quiet)
            .opacity(0.46)
            .group_hover(group.clone(), move |style| {
                style.bg(colors.interactive_accent).opacity(1.)
            });
        let centred = |child: gpui::Div| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(child)
        };
        let (line, grip) = if is_row {
            (
                div().w(px(1.)).h(relative(1.)),
                grip.w(px(GRIP.0)).h(px(GRIP.1)),
            )
        } else {
            (
                div().h(px(1.)).w(relative(1.)),
                grip.h(px(GRIP.0)).w(px(GRIP.1)),
            )
        };
        div()
            .id((handle.clone(), "area"))
            .group(group)
            .relative()
            .flex()
            .flex_none()
            .tab_index(0)
            .map(|divider| {
                if is_row {
                    divider.w(px(HIT_AREA)).h_full().mx(px(-HIT_AREA / 2.))
                } else {
                    divider.h(px(HIT_AREA)).w_full().my(px(-HIT_AREA / 2.))
                }
            })
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let keystroke = &event.keystroke;
                let next = stepped(&keystroke.key, keystroke.modifiers.shift, direction, ratio);
                if let Some(next) = next {
                    cx.stop_propagation();
                    step(next, cx);
                }
            })
            .child(centred(line.bg(quiet)))
            .child(centred(grip))
            .child(
                ResizeHandle::new(handle, axis)
                    .hit_area(px(HIT_AREA))
                    .on_reset(move |_, _, cx| reset(DEFAULT_SPLIT_RATIO, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_the_divider_along_its_axis() {
        let row = SplitDirection::Horizontal;
        assert_eq!(stepped("right", false, row, 0.5), Some(0.52));
        assert_eq!(stepped("left", true, row, 0.5), Some(0.45));
        assert_eq!(stepped("up", false, row, 0.5), None);
        assert_eq!(
            stepped("up", false, SplitDirection::Vertical, 0.5),
            Some(0.48)
        );
        assert_eq!(stepped("end", false, row, 0.5), Some(MAX_SPLIT_RATIO));
    }
}
