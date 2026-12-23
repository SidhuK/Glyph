use gpui::{
    Axis, Context, FocusHandle, KeyDownEvent, Pixels, ScrollStrategy, SharedString, Window,
};

use super::FileTree;
use crate::ui::show_span;

impl FileTree {
    fn show_entry(&self, path: &str, window: &Window, cx: &mut Context<Self>) {
        let Some(index) = self.rows.iter().position(|row| row.path() == path) else {
            return;
        };
        let (index, sizes) = (index + self.header_rows(), self.sizes(window));
        let row = sizes[index].height;
        let top: Pixels = sizes[..index].iter().map(|size| size.height).sum();
        let span = top - row..top + row * 2.;
        show_span(self.scroll.base_handle(), Axis::Vertical, span);
        cx.notify();
    }

    pub(super) fn handle_for(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        if let Some((handle, _)) = self.handles.get(path) {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_stop(true);
        let path = SharedString::from(path.to_owned());
        let shown = path.clone();
        let follow = cx.on_focus_in(&handle, window, move |_, window, cx| {
            if window.last_input_was_keyboard() {
                let shown = shown.clone();
                cx.defer_in(window, move |tree, window, cx| {
                    tree.show_entry(&shown, window, cx);
                });
            }
        });
        self.handles.insert(path, (handle.clone(), follow));
        handle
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
                let handle = self.handle_for(&next, window, cx);
                window.focus(&handle, cx);
                self.context.open_file(next, cx);
            }
            _ => {}
        }
    }
}
