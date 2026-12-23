use std::ops::Range;

use gpui::{Axis, Context, FocusHandle, Pixels, SharedString, Window, px};

use super::{
    Board, Lane,
    geometry::{ADD_HEIGHT, BOARD_TOP, HEADER_HEIGHT, LANE_PITCH, TRAILING, lane_left},
};
use crate::ui::{followed_focus, show_span};

const CARD_ROOM: f32 = 56.;

impl Board {
    fn show_height(&self, span: Range<Pixels>, cx: &mut Context<Self>) {
        let top = px(BOARD_TOP);
        let start = span.start + top - px(HEADER_HEIGHT);
        let end = span.end + top + px(CARD_ROOM);
        show_span(&self.scroll, Axis::Vertical, start..end);
        cx.notify();
    }

    fn lane_named(&self, id: &str) -> Option<(usize, &Lane)> {
        let mut lanes = self.lanes.iter().enumerate();
        let (index, lane) = lanes.find(|(_, lane)| *lane.id == *id)?;
        Some((index, lane))
    }

    pub(super) fn lane_focus(
        &self,
        lane: &Lane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        let lane = lane.id.to_string();
        let id = SharedString::from(format!("lane-focus-{lane}"));
        followed_focus(id, window, cx, move |board, _, cx| {
            if let Some((index, _)) = board.lane_named(&lane) {
                let left = lane_left(index);
                let span = left..left + px(LANE_PITCH + TRAILING);
                show_span(&board.scroll, Axis::Horizontal, span);
                cx.notify();
            }
        })
    }

    pub(super) fn card_focus(
        &self,
        lane: &Lane,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        let (lane, path) = (lane.id.to_string(), path.to_owned());
        let id = SharedString::from(format!("card-focus-{lane}-{path}"));
        followed_focus(id, window, cx, move |board, _, cx| {
            let span = board.lane_named(&lane).and_then(|(_, lane)| {
                let index = lane.faces.iter().position(|face| *face.path == *path)?;
                let top = lane.stack.top(index);
                Some(top..top + lane.faces[index].height)
            });
            if let Some(span) = span {
                board.show_height(span, cx);
            }
        })
    }

    pub(super) fn add_focus(
        &self,
        lane: &Lane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        let lane = lane.id.to_string();
        let id = SharedString::from(format!("add-focus-{lane}"));
        followed_focus(id, window, cx, move |board, _, cx| {
            if let Some((_, lane)) = board.lane_named(&lane) {
                let end = lane.stack.end();
                board.show_height(end..end + px(ADD_HEIGHT), cx);
            }
        })
    }
}
