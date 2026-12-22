use std::sync::Arc;

use chrono::NaiveDate;
use glyph_core::api::{TaskRecord, TaskView};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, MouseButton, MouseDownEvent,
    MouseUpEvent, SharedString, Styled as _, Window, canvas,
};

use super::{OpenEditor, TasksPane};
use crate::tasks::{
    quick_add::QuickAdd,
    row::{Cancelled, TitleEditor},
};

impl TasksPane {
    pub fn row_focus(&self) -> &FocusHandle {
        &self.row_focus
    }

    pub fn returns_focus_to(&self, id: &str) -> bool {
        self.returns_to.as_deref() == Some(id)
    }

    pub fn can_drag(&self, cx: &Context<Self>) -> bool {
        self.tasks.read(cx).view() == TaskView::Upcoming
    }

    pub fn expand(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_editor(window, cx);
        self.returns_to = None;
        self.tasks
            .update(cx, |tasks, cx| tasks.toggle_expanded(id, cx));
        cx.notify();
    }

    fn close_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.editor.take() {
            open.editor
                .update(cx, |editor, cx| editor.commit(window, cx));
        }
    }

    pub fn title_editor(
        &mut self,
        id: &str,
        record: &Arc<TaskRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<TitleEditor>> {
        if !self.tasks.read(cx).is_expanded(id) {
            return None;
        }
        let known = self
            .editor
            .as_ref()
            .filter(|open| **open.editor.read(cx).id() == *id);
        if let Some(open) = known {
            let editor = open.editor.clone();
            editor.update(cx, |editor, cx| editor.follow(record, window, cx));
            return Some(editor);
        }
        let id = SharedString::from(id.to_owned());
        let editor =
            cx.new(|cx| TitleEditor::new(&self.tasks, id.clone(), record.clone(), window, cx));
        let cancel = cx.subscribe_in(
            &editor,
            window,
            move |pane, _, _: &Cancelled, window, cx| {
                pane.returns_to = Some(id.clone());
                pane.editor = None;
                pane.tasks.update(cx, |tasks, cx| tasks.collapse(cx));
                pane.row_focus.focus(window, cx);
                cx.notify();
            },
        );
        self.editor = Some(OpenEditor {
            editor: editor.clone(),
            _cancel: cancel,
        });
        Some(editor)
    }

    pub fn quick_add_at(
        &mut self,
        anchor: &SharedString,
        due: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<QuickAdd> {
        match &self.quick_add {
            Some((shown, form)) if shown == anchor => form.clone(),
            _ => {
                let tasks = self.tasks.clone();
                let form = cx.new(|cx| QuickAdd::new(&tasks, &self.paths, due, window, cx));
                self.quick_add = Some((anchor.clone(), form.clone()));
                form
            }
        }
    }

    pub(super) fn drop_closed_forms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tasks = self.tasks.read(cx);
        let (has_expanded, place) = (tasks.has_expanded(), tasks.quick_add().cloned());
        if !has_expanded {
            self.close_editor(window, cx);
        }
        let is_shown = place.is_some_and(|place| {
            self.quick_add
                .as_ref()
                .is_some_and(|(anchor, _)| *anchor == place.anchor)
        });
        if !is_shown {
            self.quick_add = None;
        }
    }

    pub fn track_expanded(&self, _: &Context<Self>) -> impl IntoElement + use<> {
        let expanded_at = self.expanded_at.clone();
        canvas(move |bounds, _, _| expanded_at.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }

    pub(super) fn press(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.is_pressed_outside = event.button == MouseButton::Left
            && self.tasks.read(cx).has_expanded()
            && !self.expanded_at.get().contains(&event.position);
    }

    pub(super) fn release(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_outside = std::mem::take(&mut self.is_pressed_outside)
            && !self.expanded_at.get().contains(&event.position);
        if is_outside {
            self.close_editor(window, cx);
            self.tasks.update(cx, |tasks, cx| tasks.collapse(cx));
            cx.notify();
        }
    }
}
