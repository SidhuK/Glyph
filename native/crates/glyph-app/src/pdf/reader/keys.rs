use gpui::{App, Context, KeyBinding, KeyDownEvent, Window};
use gpui_component::input::{Copy, Redo, SelectAll, Undo};

use super::{Reader, Tool};
use crate::pdf::notes::Notes;

pub const CONTEXT: &str = "PdfReader";
const ARROW: f32 = 40.;
const PAGE_SHARE: f32 = 0.9;
const FAR_NUDGE: f32 = 10.;

pub fn init(cx: &mut App) {
    let keys = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-c", Copy, keys),
        KeyBinding::new("cmd-a", SelectAll, keys),
        KeyBinding::new("cmd-z", Undo, keys),
        KeyBinding::new("cmd-shift-z", Redo, keys),
        KeyBinding::new("cmd-y", Redo, keys),
    ]);
}

impl Reader {
    pub(super) fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        self.copy(cx);
    }

    pub(super) fn on_select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.select_all(cx);
    }

    pub(super) fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(Notes::undo, window, cx);
    }

    pub(super) fn on_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(Notes::redo, window, cx);
    }

    fn scroll_by(&self, x: f32, y: f32) {
        let from = self.scroll.offset();
        self.scroll_to(Some(x - f32::from(from.x)), y - f32::from(from.y));
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_some() || self.comment.is_some() || self.selected.is_some() {
            self.finish_writing(cx);
            self.select(None, window, cx);
            window.focus(&self.focus, cx);
        } else if self.selection.take().is_none() {
            self.set_tool(Tool::Select, cx);
        }
        cx.notify();
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if key == "escape" {
            cx.stop_propagation();
            return self.escape(window, cx);
        }
        let is_plain = !modifiers.platform && !modifiers.control && !modifiers.alt;
        if !self.focus.is_focused(window) || !is_plain {
            return;
        }
        let page = f32::from(self.viewport.height) * PAGE_SHARE;
        let nudge = if modifiers.shift { FAR_NUDGE } else { 1. };
        match key {
            "backspace" | "delete" => self.delete_selected(window, cx),
            "left" if self.nudge([-nudge, 0.], cx) => {}
            "right" if self.nudge([nudge, 0.], cx) => {}
            "up" if self.nudge([0., -nudge], cx) => {}
            "down" if self.nudge([0., nudge], cx) => {}
            "left" => self.scroll_by(-ARROW, 0.),
            "right" => self.scroll_by(ARROW, 0.),
            "up" => self.scroll_by(0., -ARROW),
            "down" => self.scroll_by(0., ARROW),
            "pageup" => self.scroll_by(0., -page),
            "pagedown" => self.scroll_by(0., page),
            "space" => self.scroll_by(0., if modifiers.shift { -page } else { page }),
            "home" => self.scroll_to(None, 0.),
            "end" => self.scroll_to(None, f32::MAX),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
