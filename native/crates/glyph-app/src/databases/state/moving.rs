use std::sync::Arc;

use glyph_core::{
    api::{DatabaseCellValue, DatabaseColumn, DatabaseRow},
    databases::{
        board_order::{CardMove, CardOrder, move_card, move_lane},
        board_sync::{merge_card_order, merge_lane_order},
    },
};
use gpui::{Context, SharedString};

use super::Collections;

#[derive(Clone, Debug)]
pub struct RowMove {
    pub path: SharedString,
    pub source: SharedString,
    pub target: SharedString,
    pub before: Option<SharedString>,
    pub loaded: Arc<CardOrder>,
    pub leads: bool,
}

impl RowMove {
    fn changes_order(&self) -> bool {
        match &self.before {
            Some(before) => *before != self.path,
            None => {
                let shown = self.loaded.get(self.target.as_ref());
                shown.and_then(|paths| paths.last()).map(String::as_str) != Some(self.path.as_ref())
            }
        }
    }

    fn value(&self, row: &DatabaseRow, column: &DatabaseColumn) -> DatabaseCellValue {
        let mut value = column.value_after_drop(row, &self.target, Some(&self.source));
        let first = self
            .leads
            .then(|| column.value_for_new_card(&self.target))
            .flatten()
            .and_then(|value| value.value_list.into_iter().next());
        if let Some(first) = first {
            value
                .value_list
                .retain(|entry| *entry != first && *entry != self.source.as_ref());
            value.value_list.insert(0, first);
        }
        value
    }
}

impl Collections {
    pub fn move_row(&mut self, request: RowMove, cx: &mut Context<Self>) {
        let Some(column) = self.active.as_ref().and_then(|active| active.group.clone()) else {
            return;
        };
        let Some(row) = self.rows.find(&request.path).cloned() else {
            return;
        };
        if request.source == request.target {
            if request.changes_order() {
                self.order_row(&column, request, cx);
            }
            return;
        }
        let lanes = column.lane_ids(&row);
        if !request.leads && lanes.iter().any(|lane| *lane == request.target.as_ref()) {
            return self.order_row(&column, request, cx);
        }
        let value = request.value(&row, &column);
        let saved = self.save_cell(&row.note_path, column.clone(), value, cx);
        cx.spawn(async move |collections, cx| {
            if saved.await.is_err() {
                return;
            }
            let ordered = collections.update(cx, |collections, cx| {
                collections.order_row(&column, request, cx);
            });
            if let Err(error) = ordered {
                tracing::debug!(%error, "the collection closed before the note was moved");
            }
        })
        .detach();
    }

    fn order_row(&mut self, column: &DatabaseColumn, request: RowMove, cx: &mut Context<Self>) {
        let id = column.id.clone();
        self.change_view(
            move |view| {
                let order = view.board_card_order.entry(id.clone()).or_default();
                let source = [request.source.to_string()];
                *order = move_card(
                    order,
                    &request.loaded,
                    &CardMove {
                        note_path: &request.path,
                        target_lane: &request.target,
                        before_note: request.before.as_deref(),
                        source_lanes: Some(&source),
                    },
                );
            },
            cx,
        );
    }

    pub fn move_lane(
        &mut self,
        lane: SharedString,
        index: usize,
        shown: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(column) = self.active.as_ref().and_then(|active| active.group.clone()) else {
            return;
        };
        self.change_view(
            move |view| {
                let order = view.board_lane_order.entry(column.id.clone()).or_default();
                *order = move_lane(&shown, &lane, index, order);
            },
            cx,
        );
    }

    pub fn remember_board(
        &mut self,
        lanes: &[String],
        cards: &Arc<CardOrder>,
        cx: &mut Context<Self>,
    ) {
        if self.is_loading() {
            return;
        }
        let Some(active) = self.active.clone() else {
            return;
        };
        let Some(column) = active.group.as_ref().map(|column| column.id.clone()) else {
            return;
        };
        let is_complete =
            !active.is_filtered() && !self.rows.has_more() && !self.rows.is_truncated();
        let saved = active.view.board_lane_order.get(&column);
        let saved = saved.map(Vec::as_slice).unwrap_or_default();
        let lane_order = merge_lane_order(saved, lanes);
        let empty = CardOrder::new();
        let held = active.view.board_card_order.get(&column).unwrap_or(&empty);
        let card_order = merge_card_order(held, cards, is_complete);
        if lane_order == saved && card_order == *held {
            return;
        }
        let (lanes, cards) = (lanes.to_vec(), cards.clone());
        self.change_view(
            move |view| {
                let order = view.board_lane_order.entry(column.clone()).or_default();
                *order = merge_lane_order(order, &lanes);
                let order = view.board_card_order.entry(column.clone()).or_default();
                *order = merge_card_order(order, &cards, is_complete);
            },
            cx,
        );
    }
}
