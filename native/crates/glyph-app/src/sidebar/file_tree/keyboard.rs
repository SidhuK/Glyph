use gpui::{App, Context, FocusHandle, KeyDownEvent, ScrollStrategy, SharedString, Window};

use super::FileTree;

impl FileTree {
    pub(super) fn handle_for(&mut self, path: &str, cx: &App) -> FocusHandle {
        self.handles
            .entry(path.to_owned().into())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    fn step(&self, from: &str, forward: bool) -> Option<usize> {
        let current = self.rows.iter().position(|row| row.path() == from)?;
        let is_file = |index: &usize| !self.rows[*index].is_dir();
        if forward {
            (current + 1..self.rows.len()).find(is_file)
        } else {
            (0..current).rev().find(is_file)
        }
    }

    pub(super) fn on_row_key(
        &mut self,
        path: &SharedString,
        is_dir: bool,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let held = keystroke.modifiers;
        if held.platform || held.control || held.alt {
            return;
        }
        match keystroke.key.as_str() {
            "delete" | "backspace" => {
                cx.stop_propagation();
                self.context.delete_path(path, is_dir, window, cx);
            }
            key @ ("up" | "down") if !is_dir => {
                cx.stop_propagation();
                let Some(index) = self.step(path, key == "down") else {
                    return;
                };
                let next = SharedString::from(self.rows[index].path().to_owned());
                self.scroll
                    .scroll_to_item(index + self.header_rows(), ScrollStrategy::Nearest);
                let handle = self.handle_for(&next, cx);
                window.focus(&handle, cx);
                self.context.open_file(next, cx);
            }
            _ => {}
        }
    }
}
