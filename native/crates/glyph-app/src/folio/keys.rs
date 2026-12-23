use gpui::{Context, KeyDownEvent, Window};

use super::pane::{FolioPane, NextNote};

impl FolioPane {
    pub(super) fn pressed(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if key == "f" && held.platform && !(held.control || held.alt || held.shift) {
            self.focus_filter(window, cx);
            return cx.stop_propagation();
        }
        if !self.focus.is_focused(window) {
            return;
        }
        match key {
            "down" => self.open_adjacent(1, window, cx),
            "up" => self.open_adjacent(-1, window, cx),
            "enter" => {
                if let Some(path) = self.selected_path() {
                    self.open_note(&path, window, cx);
                }
            }
            "backspace" | "delete" if !held.modified() => {
                if let Some(path) = self.selected_path() {
                    self.context.delete_listed(&path, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn selected_path(&self) -> Option<String> {
        let item = self.item(self.selected()?)?;
        Some(item.note_path.clone())
    }

    fn open_adjacent(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.rows.items.items.len();
        let Some(selected) = self.selected() else {
            return match count {
                0 => {}
                _ => self.open_row(0, window, cx),
            };
        };
        if step > 0 && selected + 1 == count && self.rows.items.has_more() {
            let text = self.filter_text(cx);
            self.next = self.open.clone().map(|after| NextNote { after, text });
            return self.list.update(cx, |list, cx| list.read_more(cx));
        }
        let next = (selected as isize + step).rem_euclid(count as isize) as usize;
        self.open_row(next, window, cx);
    }

    fn open_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.item(index).map(|item| item.note_path.clone()) else {
            return;
        };
        self.show_row(index, cx);
        self.open_note(&path, window, cx);
    }

    pub(super) fn open_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.next.is_none() || self.list.read(cx).is_reading_more() {
            return;
        }
        let Some(next) = self.next.take() else {
            return;
        };
        self.sync(window, cx);
        if self.open.as_ref() != Some(&next.after) || self.filter_text(cx) != next.text {
            return;
        }
        if let Some(selected) = self.selected() {
            self.open_row(selected + 1, window, cx);
        }
    }
}
