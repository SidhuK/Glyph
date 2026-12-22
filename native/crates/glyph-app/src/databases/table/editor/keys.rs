use gpui::{Context, Focusable as _, Keystroke, Subscription, Window};

use super::{CellEditor, links::LinkMenu};

fn is_composing(key: &Keystroke) -> bool {
    key.is_ime_in_progress() && !matches!(key.key.as_str(), "enter" | "tab")
}

impl CellEditor {
    pub(super) fn listen_for_keys(window: &Window, cx: &mut Context<Self>) -> Subscription {
        let editor = cx.entity().downgrade();
        let handle = window.window_handle();
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle || is_composing(&event.keystroke) {
                return;
            }
            let handled = editor.update(cx, |editor, cx| {
                let is_here = editor.input.focus_handle(cx).is_focused(window);
                is_here && editor.pressed(&event.keystroke, window, cx)
            });
            if handled.unwrap_or(false) {
                window.prevent_default();
                cx.stop_propagation();
            }
        })
    }

    fn pressed(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let modifiers = key.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
            return false;
        }
        self.pressed_in_links(key, window, cx)
            || match self.mode.holds_tokens() {
                true => self.pressed_in_tokens(key, window, cx),
                false => self.pressed_in_text(key, window, cx),
            }
    }

    fn pressed_in_links(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let count = self.links.options.len();
        if count == 0 {
            return false;
        }
        let active = self.links.active;
        match key.key.as_str() {
            "down" => self.links.active = (active + 1) % count,
            "up" => self.links.active = (active + count - 1) % count,
            "enter" | "tab" => self.choose_link(active, key.key == "tab", window, cx),
            "escape" => self.links = LinkMenu::default(),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn pressed_in_tokens(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key.key.as_str() {
            "enter" | "," => self.add_draft(window, cx),
            "escape" => self.close(cx),
            "backspace" if self.input.read(cx).value().is_empty() => self.remove_last(cx),
            _ => return false,
        }
        true
    }

    fn pressed_in_text(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key.key.as_str() {
            "enter" => self.commit(window, cx),
            "escape" => self.close(cx),
            _ => return false,
        }
        true
    }
}
