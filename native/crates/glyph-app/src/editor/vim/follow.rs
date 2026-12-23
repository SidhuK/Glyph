use markraft_core::{Selection, TrackMode, Transaction, TransactionSpec};
use markraft_gpui::EditorCx;

use super::{
    command::Mode,
    extension::VimState,
    outcome::Effect,
    sheet::{Sheet, Spot},
};
use crate::editor::raw::{Page, spot_at};

impl VimState {
    pub(super) fn change_history(&self, effect: &Effect, cx: &mut EditorCx<'_>) {
        let (undoes, times) = match effect {
            Effect::Undo(times) => (true, *times),
            Effect::Redo(times) => (false, *times),
            _ => return,
        };
        for _ in 0..times {
            let changed = if undoes { cx.undo() } else { cx.redo() };
            let Some(changed) = changed else {
                break;
            };
            self.follow(&changed);
        }
        let page = Page::of(cx.state(), cx.projection());
        let sheet = Sheet::new((0..page.len()).map(|line| page.line(line)), page.head);
        let (from, _) = page.selected();
        let cursor = sheet.resting(from);
        drop(sheet);
        self.0.borrow_mut().cursor = cursor;
        let position = page.position(cursor);
        cx.dispatch([TransactionSpec::new()
            .selection(Selection::cursor(position))
            .scroll_into_view()]);
        self.restore(cx);
    }

    pub(super) fn follow(&self, transaction: &Transaction) {
        let changes = transaction.changes();
        let moved = |position: usize, bias| {
            let moved = changes.map_pos(position, bias, TrackMode::Simple);
            moved.unwrap_or(position)
        };
        let mut held = self.0.borrow_mut();
        for position in &mut held.positions {
            *position = moved(*position, 1);
        }
        held.typing_from = held.typing_from.map(|position| moved(position, -1));
    }

    pub(super) fn remember(&self, cx: &EditorCx<'_>) {
        let page = Page::of(cx.state(), cx.projection());
        let mut held = self.0.borrow_mut();
        let positions = held.engine.spots_mut().map(|spot| page.position(*spot));
        held.positions = positions.collect();
        held.typing_from = held.engine.typing_from().map(|spot| page.position(*spot));
    }

    pub(super) fn restore(&self, cx: &EditorCx<'_>) {
        let projection = cx.projection();
        let mut held = self.0.borrow_mut();
        let held = &mut *held;
        for (spot, position) in held.engine.spots_mut().zip(&held.positions) {
            *spot = spot_at(&projection, *position);
        }
        if let (Some(spot), Some(position)) = (held.engine.typing_from(), held.typing_from) {
            *spot = spot_at(&projection, position);
        }
    }

    pub(super) fn after_pointer(&self, cx: &mut EditorCx<'_>) {
        let page = Page::of(cx.state(), cx.projection());
        let mut held = self.0.borrow_mut();
        held.engine.forget_keys();
        if held.engine.mode.types() {
            return;
        }
        if page.is_caret() {
            held.engine.mode = Mode::Normal;
            let sheet = Sheet::new((0..page.len()).map(|line| page.line(line)), page.head);
            let resting = sheet.resting(page.head);
            drop(sheet);
            held.cursor = resting;
            drop(held);
            if resting != page.head {
                let caret = Selection::cursor(page.position(resting));
                cx.select(caret, true);
            }
            return;
        }
        let (from, to) = page.selected();
        let last = match to.column {
            0 => Spot::new(to.line.max(1) - 1, usize::MAX),
            column => Spot::new(to.line, column - 1),
        };
        let forward = page.head >= page.anchor;
        held.engine.mode = Mode::Visual;
        held.engine.anchor = if forward { from } else { last };
        held.cursor = if forward { last } else { from };
    }

    pub(super) fn overtype(&self, cx: &mut EditorCx<'_>) {
        let page = Page::of(cx.state(), cx.projection());
        let line = page.line(page.head.line).to_owned();
        let mut letters: Vec<char> = line.chars().collect();
        if page.head.column < letters.len() {
            letters.remove(page.head.column);
            let text = vec![letters.into_iter().collect()];
            let edit = page.rewrite(page.head.line, text, page.head);
            if let Some(spec) = edit.spec(cx.state(), &page) {
                cx.dispatch([spec]);
            }
        }
    }
}
