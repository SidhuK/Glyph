use gpui::{Context, Focusable as _, Subscription, Window};

use super::super::NoteEditor;

impl NoteEditor {
    pub(super) fn menu_keys(&self, window: &Window, cx: &mut Context<Self>) -> Subscription {
        let note = cx.weak_entity();
        let here = window.window_handle();
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != here || event.keystroke.modifiers.modified() {
                return;
            }
            let key = event.keystroke.key.clone();
            let handled = note.update(cx, |note, cx| {
                note.focus_handle(cx).contains_focused(window, cx)
                    && note.menu_key(&key, window, cx)
            });
            if handled.unwrap_or_default() {
                cx.stop_propagation();
            }
        })
    }

    fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let handled = self.submenu_key(key, window, cx) || self.choice_key(key, window, cx);
        if handled {
            cx.notify();
        }
        handled
    }

    fn submenu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        let Some(submenu) = &mut menu.submenu else {
            return false;
        };
        let Some(selected) = submenu.selected else {
            return false;
        };
        let items = menu.choices[submenu.of].children();
        match key {
            "up" | "down" => submenu.step(items.len(), key == "down"),
            "enter" | "tab" => {
                if let Some(item) = items.get(selected).cloned() {
                    self.run_slash(&item.action, window, cx);
                }
            }
            "left" | "escape" => menu.submenu = None,
            _ => return false,
        }
        true
    }

    fn choice_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        menu.hovered = None;
        if key == "escape" {
            if menu.submenu.take().is_none() {
                self.dismiss_menu(cx);
            }
            return true;
        }
        if !menu.is_shown() {
            return key == "enter" && self.accept_typed(window, cx);
        }
        let selected = menu.selected;
        match key {
            "up" | "down" => menu.step(key == "down"),
            "right" => return self.open_submenu(selected, true),
            "enter" | "tab" => {
                if !self.open_submenu(selected, true) {
                    self.accept(selected, key == "tab", window, cx);
                }
            }
            _ => return false,
        }
        true
    }
}
