use glyph_core::{api::TaskView, tasks::display::TaskLayout};
use gpui::{Context, ListOffset, SharedString, px};

use super::TasksPane;
use crate::tasks::state::NEW_TASK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneItem {
    Header,
    NewTask,
    Toolbar,
    WeekStrip,
    Status,
    Board,
    Row(usize),
    End,
}

impl TasksPane {
    pub(super) fn wanted_items(&self, cx: &Context<Self>) -> Vec<PaneItem> {
        let tasks = self.tasks.read(cx);
        let view = tasks.view();
        let adds_on_top = tasks
            .quick_add()
            .is_some_and(|place| place.anchor == NEW_TASK);
        let is_ready = tasks.is_ready();
        let is_board =
            view == TaskView::All && tasks.view_state().display.layout == TaskLayout::Board;
        let mut items = vec![PaneItem::Header];
        if adds_on_top {
            items.push(PaneItem::NewTask);
        }
        if view == TaskView::All {
            items.push(PaneItem::Toolbar);
        }
        match (is_ready, is_board) {
            (false, _) => items.push(PaneItem::Status),
            (true, true) => items.push(PaneItem::Board),
            (true, false) => {
                if view == TaskView::Upcoming {
                    items.push(PaneItem::WeekStrip);
                }
                items.extend((0..tasks.rows().len()).map(PaneItem::Row));
            }
        }
        items.push(PaneItem::End);
        items
    }

    fn key_of(&self, item: PaneItem, cx: &Context<Self>) -> SharedString {
        match item {
            PaneItem::Header => "header".into(),
            PaneItem::NewTask => NEW_TASK.into(),
            PaneItem::Toolbar => "toolbar".into(),
            PaneItem::WeekStrip => "week".into(),
            PaneItem::Status => "status".into(),
            PaneItem::Board => "board".into(),
            PaneItem::Row(index) => self.tasks.read(cx).rows()[index].id().into(),
            PaneItem::End => "end".into(),
        }
    }

    pub fn sync_items(&mut self, cx: &Context<Self>) {
        let items = self.wanted_items(cx);
        let keys: Vec<_> = items.iter().map(|item| self.key_of(*item, cx)).collect();
        if keys != self.keys {
            let shared = keys
                .iter()
                .zip(&self.keys)
                .take_while(|(next, shown)| next == shown)
                .count();
            let rest = keys.len().min(self.keys.len()) - shared;
            let trailing = keys
                .iter()
                .rev()
                .zip(self.keys.iter().rev())
                .take(rest)
                .take_while(|(next, shown)| next == shown)
                .count();
            let replaced = shared..self.keys.len() - trailing;
            self.list.splice(replaced, keys.len() - trailing - shared);
            self.keys = keys;
        }
        self.items = items;
    }

    pub(super) fn scroll_to_top(&self) {
        self.list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.),
        });
    }

    pub fn position_of(&self, wanted: PaneItem) -> Option<usize> {
        self.items.iter().position(|item| *item == wanted)
    }

    pub fn scrolled_past(&self, wanted: PaneItem) -> gpui::Pixels {
        let top = self.scrolled;
        match self.position_of(wanted) {
            Some(index) if index == top.item_ix => top.offset_in_item,
            Some(index) if index < top.item_ix => gpui::Pixels::MAX,
            _ => px(0.),
        }
    }
}
