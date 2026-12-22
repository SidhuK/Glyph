use gpui::{AppContext as _, Context, Entity, KeyDownEvent, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};

use super::{
    links::LinkMenu,
    panel::{PropertiesEvent, PropertiesPanel},
};

pub const PANEL_CONTEXT: &str = "NoteProperties";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Key,
    Text,
    Tag,
}

pub struct Editing {
    pub row: usize,
    pub part: Part,
    pub state: Entity<InputState>,
    before: String,
    pub links: Option<LinkMenu>,
    _events: Subscription,
}

impl PropertiesPanel {
    pub(super) fn editing(&self, row: usize, part: Part) -> Option<&Editing> {
        self.editing
            .as_ref()
            .filter(|editing| editing.row == row && editing.part == part)
    }

    fn edit(
        &mut self,
        row: usize,
        part: Part,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish(true, window, cx);
        let state = cx.new(|cx| InputState::new(window, cx).default_value(value.clone()));
        let events = cx.subscribe_in(&state, window, |panel, _, event, window, cx| match event {
            InputEvent::Change => panel.typed(window, cx),
            InputEvent::PressEnter { .. } => panel.entered(window, cx),
            InputEvent::Blur => panel.finish(true, window, cx),
            InputEvent::Focus => {}
        });
        state.update(cx, |state, cx| {
            let end = value.len();
            state.set_selected_range(end..end, cx);
            state.focus(window, cx);
        });
        self.editing = Some(Editing {
            row,
            part,
            state,
            before: value,
            links: None,
            _events: events,
        });
        cx.notify();
    }

    pub(super) fn edit_key(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.row(id) {
            let key = row.property.key.clone();
            self.edit(id, Part::Key, key, window, cx);
        }
    }

    pub(super) fn edit_text(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.row(id) {
            let text = row.property.value_text.clone().unwrap_or_default();
            self.edit(id, Part::Text, text, window, cx);
        }
    }

    pub(super) fn edit_tag(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing(id, Part::Tag).is_none() {
            self.edit(id, Part::Tag, String::new(), window, cx);
        }
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        match editing.part {
            Part::Tag if editing.state.read(cx).value().contains(',') => {
                self.take_tag(window, cx);
            }
            Part::Text => {
                let (row, value) = (editing.row, editing.state.read(cx).value().to_string());
                self.set_text(row, value, window, cx);
                self.suggest_links(window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let part = self.editing.as_ref().map(|editing| editing.part);
        match part {
            Some(Part::Tag) => self.take_tag(window, cx),
            Some(Part::Text) if self.accept_link(false, window, cx) => {}
            Some(_) => self.finish(true, window, cx),
            None => {}
        }
    }

    pub(super) fn finish(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        cx.notify();
        let value = editing.state.read(cx).value().to_string();
        match editing.part {
            _ if !keep => {
                let nameless = |row: &super::panel::Row| row.property.key.is_empty();
                if editing.part == Part::Key && self.row(editing.row).is_some_and(nameless) {
                    self.remove(editing.row, window, cx);
                }
                if editing.part == Part::Text {
                    self.set_text(editing.row, editing.before, window, cx);
                }
            }
            Part::Key => self.rename(editing.row, &value, window, cx),
            Part::Tag => self.add_tag(editing.row, &value, window, cx),
            Part::Text => self.set_text(editing.row, value, window, cx),
        }
        cx.emit(PropertiesEvent::Settled);
    }

    fn set_text(&mut self, row: usize, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.row(row).map(|row| &row.property);
        let held = held.and_then(|property| property.value_text.as_deref());
        if held.unwrap_or_default() != value {
            self.change(
                row,
                |property| property.value_text = Some(value),
                window,
                cx,
            );
        }
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &self.editing else {
            return;
        };
        let (row, part) = (editing.row, editing.part);
        let handled = match event.keystroke.key.as_str() {
            "escape" if self.close_links(cx) => true,
            "escape" => {
                self.finish(false, window, cx);
                true
            }
            "up" => self.step_link(false, cx),
            "down" => self.step_link(true, cx),
            "tab" if self.accept_link(true, window, cx) => true,
            "tab" => {
                self.edit_next(row, part, event.keystroke.modifiers.shift, window, cx);
                true
            }
            "backspace" if part == Part::Tag => self.remove_last_tag(row, window, cx),
            _ => false,
        };
        if handled {
            cx.stop_propagation();
            window.prevent_default();
        }
    }

    fn edit_next(
        &mut self,
        row: usize,
        part: Part,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish(true, window, cx);
        let Some(place) = self.rows.iter().position(|held| held.id == row) else {
            return;
        };
        let next = match (part, back) {
            (Part::Key, false) => Some(place),
            (_, false) => Some(place + 1),
            (_, true) => place.checked_sub(1),
        };
        let Some(row) = next.and_then(|next| self.rows.get(next)) else {
            return;
        };
        let id = row.id;
        match row.property.kind.as_str() {
            "tags" => self.edit_tag(id, window, cx),
            "text" | "url" => self.edit_text(id, window, cx),
            _ => {}
        }
    }
}
