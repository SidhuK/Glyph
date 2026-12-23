use glyph_core::palette::{PaletteResultKind, PaletteTarget};
use gpui::{Context, Focusable as _, Keystroke, Window};

use super::{
    quick::PaletteDismissed,
    state::{Palette, Step, is_choice},
};

fn is_composing(key: &Keystroke) -> bool {
    key.is_ime_in_progress() && !matches!(key.key.as_str(), "enter" | "tab" | "space")
}

impl Palette {
    pub(super) fn listen_for_keys(&mut self, cx: &mut Context<Self>) {
        let palette = cx.entity().downgrade();
        let handle = self.window;
        self.keys = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle || is_composing(&event.keystroke) {
                return;
            }
            let handled = palette
                .update(cx, |palette, cx| {
                    palette.pressed(&event.keystroke, window, cx)
                })
                .unwrap_or(false);
            if handled {
                window.prevent_default();
                cx.stop_propagation();
            }
        }));
    }

    fn pressed(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_closed {
            return false;
        }
        match &self.step {
            Some(Step::Setting(_)) => self.pressed_in_setting(key, window, cx),
            Some(Step::Template(_)) => self.pressed_in_template(key, window, cx),
            None if self.input.focus_handle(cx).is_focused(window) => {
                self.pressed_in_search(key, window, cx)
            }
            None => false,
        }
    }

    fn action(&self, is_wanted: impl Fn(&PaletteTarget) -> bool) -> Option<usize> {
        self.results.iter().position(|result| {
            result.kind == PaletteResultKind::Action && is_wanted(&result.target)
        })
    }

    fn pressed_in_search(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let modifiers = key.modifiers;
        if modifiers.alt || modifiers.control {
            return false;
        }
        if modifiers.platform {
            let create = self.action(|target| matches!(target, PaletteTarget::CreateNote(_)));
            if let ("enter", Some(index)) = (key.key.as_str(), create) {
                self.select(index, window, cx);
                return true;
            }
            return false;
        }
        if self.is_secret(cx) && key.key != "escape" {
            return matches!(key.key.as_str(), "enter" | "up" | "down" | "tab");
        }
        let index = self.selected_index();
        let result = self.results.get(index);
        let steps_choice = result.is_some_and(is_choice);
        match key.key.as_str() {
            "tab" => {
                let ask = self.action(|target| matches!(target, PaletteTarget::AskAi(_)));
                if let (false, Some(ask)) = (modifiers.shift, ask) {
                    self.select(ask, window, cx);
                }
                true
            }
            "up" | "down" if !modifiers.shift => {
                self.step_selection(key.key == "down", cx);
                true
            }
            "enter" => {
                self.select(index, window, cx);
                true
            }
            "backspace" => {
                let at_start = self.input.read(cx).selected_range() == (0..0);
                if self.prefix.is_empty() || !at_start {
                    return false;
                }
                self.remove_scope(window, cx);
                true
            }
            "space" => {
                let flips = result.is_some_and(|result| result.is_checked.is_some());
                if !flips || !self.query(cx).is_empty() {
                    return false;
                }
                self.select(index, window, cx);
                true
            }
            "left" | "right" if steps_choice && !modifiers.shift => {
                self.adjust(index, key.key == "right", cx);
                true
            }
            "escape" => {
                self.escape(window, cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn remove_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefix.clear();
        let rest = self.typed_text(cx);
        self.set_query(&rest, window, cx);
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_quick() {
            return cx.emit(PaletteDismissed);
        }
        if self.query(cx).is_empty() {
            return self.close(window, cx);
        }
        let kept = if self.typed_text(cx).trim().is_empty() {
            String::new()
        } else {
            self.prefix.clone()
        };
        self.set_query(&kept, window, cx);
    }

    fn pressed_in_setting(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(Step::Setting(editor)) = &mut self.step else {
            return false;
        };
        let modifiers = key.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
            return false;
        }
        let input = editor.input.as_ref().map(|input| input.read(cx));
        let at_start = input.is_none_or(|input| input.selected_range() == (0..0));
        let is_empty = input.is_none_or(|input| input.value().is_empty());
        let picks = editor.picks_from_list();
        match key.key.as_str() {
            "up" | "down" if picks => {
                let count = editor
                    .options(&self.sources.settings, &self.sources.folders, cx)
                    .len()
                    .max(1);
                let step = if key.key == "down" { 1 } else { count - 1 };
                editor.highlighted = (editor.highlighted + step) % count;
                cx.notify();
                true
            }
            "enter" if picks => {
                let index = editor.highlighted;
                self.apply_option(index, cx);
                true
            }
            "enter" if editor.input.is_some() => {
                self.apply_typed(cx);
                true
            }
            "escape" | "enter" => {
                self.leave_step(window, cx);
                true
            }
            "left" if at_start => {
                self.leave_step(window, cx);
                true
            }
            "backspace" if is_empty => {
                self.leave_step(window, cx);
                true
            }
            _ => false,
        }
    }

    fn pressed_in_template(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key.key.as_str() {
            "escape" | "left" => self.leave_step(window, cx),
            "enter" => self.use_template(window, cx),
            _ => return false,
        }
        true
    }

    pub(super) fn use_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Step::Template(template)) = self.step.take() {
            self.close_then(window, cx, move |context, window, cx| {
                if let Some(context) = context {
                    context.use_template(template, "", window, cx);
                }
            });
        }
    }
}
