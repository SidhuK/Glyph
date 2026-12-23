use glyph_core::tasks::identity::TaskKey;
use gpui::{Context, FocusHandle, SharedString, Window, px};

use super::{CARD_GAP, LANE_HEADER, PaneItem, TasksPane};
use crate::ui::followed_focus;

const CARD_ROOM: f32 = 32.;

impl TasksPane {
    fn show_card(&self, key: &TaskKey, cx: &mut Context<Self>) {
        let board = self.board();
        let records = board.lanes.iter().map(|lane| &lane.records);
        let place = records.into_iter().find_map(|records| {
            let index = records.iter().position(|record| record.key() == *key)?;
            let heights = records.iter().map(|record| board.height_of(record));
            let above = heights
                .clone()
                .take(index)
                .fold(px(0.), |sum, one| sum + one);
            Some((above, heights.clone().nth(index)?))
        });
        let item = self.position_of(PaneItem::Board);
        let bounds = item.and_then(|item| self.list().bounds_for_item(item));
        let (Some((above, height)), Some(bounds)) = (place, bounds) else {
            return;
        };
        let view = self.list().viewport_bounds();
        let top = bounds.top() - view.top() + px(LANE_HEADER) + above;
        let bottom = top + height - px(CARD_GAP);
        let first = px(LANE_HEADER + CARD_GAP);
        let last = view.size.height - px(CARD_ROOM);
        if top < first {
            self.list().scroll_by(top - first);
        } else if bottom > last {
            self.list().scroll_by((bottom - last).min(top - first));
        }
        cx.notify();
    }

    pub(super) fn card_focus(
        &self,
        key: TaskKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        let id = SharedString::from(format!("task-focus-{key:?}"));
        followed_focus(id, window, cx, move |pane, _, cx| pane.show_card(&key, cx))
    }
}
