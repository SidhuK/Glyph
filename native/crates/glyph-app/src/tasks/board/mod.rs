mod card;
mod follow;
mod lane;

use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};

use glyph_core::{
    api::{TaskRecord, TaskStatusKind},
    tasks::{
        board::{TaskBoardLane, task_board_lanes},
        display::TaskOrderBy,
        identity::TaskKey,
    },
};
use gpui::{AnyElement, Context, DragMoveEvent, IntoElement, Pixels, Window, div, prelude::*, px};

use super::{
    drag::DraggedTask,
    pane::{PaneItem, TasksPane},
    state::Records,
};
use crate::ui::landed;

const GAP: f32 = 12.;
const CARD_ESTIMATE: f32 = 64.;
const CARD_GAP: f32 = 6.;
const LANE_HEADER: f32 = 36.;
const OVERSCAN: f32 = 400.;

#[derive(Default)]
pub struct BoardState {
    records: Records,
    order: Option<TaskOrderBy>,
    lanes: Rc<Vec<TaskBoardLane>>,
    width: Pixels,
    heights: HashMap<TaskKey, Pixels>,
    aim: Option<TaskStatusKind>,
}

struct ShownCards {
    range: Range<usize>,
    above: Pixels,
    below: Pixels,
}

impl BoardState {
    pub fn aim_at(&mut self, lane: Option<TaskStatusKind>) -> bool {
        std::mem::replace(&mut self.aim, lane) != lane
    }

    fn fit(&mut self, records: &Records, order: TaskOrderBy, width: Pixels) {
        if self.width != width {
            self.width = width;
            self.heights.clear();
        }
        if !Rc::ptr_eq(&self.records, records) || self.order != Some(order) {
            self.records = records.clone();
            self.order = Some(order);
            self.lanes = Rc::new(task_board_lanes(records, order));
        }
    }

    fn height_of(&self, record: &TaskRecord) -> Pixels {
        let known = self.heights.get(&record.key()).copied();
        known.unwrap_or(px(CARD_ESTIMATE + CARD_GAP))
    }

    fn shown_cards(&self, records: &[Arc<TaskRecord>], window: Range<Pixels>) -> ShownCards {
        cards_in_view(records.iter().map(|record| self.height_of(record)), window)
    }
}

fn cards_in_view(heights: impl Iterator<Item = Pixels>, window: Range<Pixels>) -> ShownCards {
    let mut top = px(0.);
    let mut shown = ShownCards {
        range: 0..0,
        above: px(0.),
        below: px(0.),
    };
    for (index, height) in heights.enumerate() {
        let bottom = top + height;
        if bottom <= window.start {
            shown.range = index + 1..index + 1;
            shown.above = bottom;
        } else if top < window.end {
            shown.range.end = index + 1;
        } else {
            shown.below += height;
        }
        top = bottom;
    }
    shown
}

impl TasksPane {
    pub fn measured_card(&mut self, key: TaskKey, height: Pixels, cx: &mut Context<Self>) {
        if self.board_mut().heights.insert(key, height) != Some(height) {
            cx.notify();
        }
    }

    fn aim_card(&mut self, event: &DragMoveEvent<DraggedTask>, cx: &mut Context<Self>) {
        let position = event.event.position;
        if !event.bounds.contains(&position) {
            return;
        }
        let share = (position.x - event.bounds.left()) / event.bounds.size.width;
        let lanes = &self.board().lanes;
        let lane = ((share * lanes.len() as f32) as usize).min(lanes.len().saturating_sub(1));
        let lane = lanes.get(lane).map(|lane| lane.status);
        if self.board_mut().aim_at(lane) {
            cx.notify();
        }
    }

    fn drop_card(&mut self, dragged: &DraggedTask, window: &mut Window, cx: &mut Context<Self>) {
        let aim = self.board_mut().aim.take();
        cx.notify();
        if let Some(status) = aim.filter(|aim| *aim != dragged.record.status_kind) {
            landed(cx);
            self.tasks().clone().update(cx, |tasks, cx| {
                tasks.write_status(&dragged.record, status, window, cx);
            });
        }
    }

    pub fn render_board(
        &mut self,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tasks = self.tasks().read(cx);
        let (records, order) = (tasks.records().clone(), tasks.view_state().display.order_by);
        let card_width = (width - px(GAP * 2.)) / 3.;
        self.board_mut().fit(&records, order, card_width);
        let scrolled = self.scrolled_past(PaneItem::Board).max(px(0.));
        let lanes = self.board().lanes.clone();
        let visible = scrolled - px(OVERSCAN)..scrolled + self.viewport().height + px(OVERSCAN);
        let lanes: Vec<_> = lanes
            .iter()
            .map(|lane| self.render_lane(lane, scrolled, visible.clone(), window, cx))
            .collect();
        div()
            .id("tasks-board")
            .flex()
            .items_stretch()
            .gap(px(GAP))
            .on_drag_move(cx.listener(|pane, event, _, cx| pane.aim_card(event, cx)))
            .on_drop(cx.listener(|pane, dragged: &DraggedTask, window, cx| {
                pane.drop_card(dragged, window, cx);
            }))
            .children(lanes)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cards_near_the_view_are_drawn() {
        let heights = || std::iter::repeat_n(px(70.), 100);
        let shown = cards_in_view(heights(), px(700.)..px(1400.));
        assert_eq!(shown.range, 10..20);
        assert_eq!((shown.above, shown.below), (px(700.), px(5600.)));
        let first = cards_in_view(heights(), px(-400.)..px(70.));
        assert_eq!((first.range, first.above), (0..1, px(0.)));
    }
}
