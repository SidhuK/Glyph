use gpui::{Context, InteractiveElement, Window};
use markraft_gpui::{Enter, Outdent};

use super::NoteEditor;
use crate::editor::edits;

impl NoteEditor {
    pub(super) fn edit_keys<T: InteractiveElement>(&self, element: T, cx: &mut Context<Self>) -> T {
        element
            .capture_action(cx.listener(Self::entered_line))
            .capture_action(cx.listener(Self::outdented))
    }

    fn entered_line(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        if self.can_format(cx) && self.apply(cx, edits::enter) {
            cx.stop_propagation();
        }
    }

    fn outdented(&mut self, _: &Outdent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.view.as_ref().filter(|_| self.can_format(cx)) else {
            return;
        };
        if edits::holds_item(view.read(cx).state()) {
            cx.stop_propagation();
        }
    }
}
