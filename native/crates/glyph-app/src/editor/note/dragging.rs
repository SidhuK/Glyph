use std::time::Duration;

use gpui::{
    AnyElement, Context, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, SharedString, Task, Window, anchored, deferred, div, point, prelude::*, px,
};
use markraft_gpui::EditorView;

use super::{NoteEditor, pointer::SLOP};
use crate::{
    editor::{EditorMode, edits::drop_text},
    theme::ActiveTheme as _,
    ui::edge_step,
};

const SCROLL_EVERY: Duration = Duration::from_millis(16);
const LABEL_LENGTH: usize = 60;

pub(super) struct TextDrag {
    at: Point<Pixels>,
    pointer: Point<Pixels>,
    label: SharedString,
    place: Option<usize>,
    _scrolling: Option<Task<()>>,
}

fn is_on_selection(view: &EditorView, pointer: Point<Pixels>) -> bool {
    let (doc, selection) = (view.doc(), view.state().selection());
    let (from, to) = (selection.from(doc), selection.to(doc));
    let near = view.position_at(pointer);
    if from == to || !(from..=to).contains(&near) {
        return false;
    }
    let lines = view.placed_text();
    let Some(line) = lines.iter().find(|line| line.bounds.contains(&pointer)) else {
        return false;
    };
    let (from, to) = (from.max(line.from), to.min(line.to));
    from < to
        && if line.text.size.height <= line.line_height {
            view.bounds_of(from..to)
                .is_some_and(|chosen| (chosen.left()..chosen.right()).contains(&pointer.x))
        } else {
            line.text.contains(&pointer)
        }
}

impl NoteEditor {
    pub(super) fn drag_begins(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        self.drag = None;
        let has_vim = self.mode == EditorMode::Raw && self.settings.vim;
        let Some(view) = self.view.as_ref().filter(|_| self.can_edit() && !has_vim) else {
            return false;
        };
        let view = view.read(cx);
        if view.is_composing() || !is_on_selection(view, event.position) {
            return false;
        }
        let (doc, selection) = (view.doc(), view.state().selection());
        let (from, to) = (selection.from(doc), selection.to(doc));
        let text = doc.text_between(view.schema(), from, to, Some(" "), None);
        let label: String = text.chars().take(LABEL_LENGTH).collect();
        self.drag = Some(TextDrag {
            at: event.position,
            pointer: event.position,
            label: label.into(),
            place: None,
            _scrolling: None,
        });
        true
    }

    pub(super) fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let (Some(drag), Some(view)) = (&mut self.drag, &self.view) else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            cx.notify();
            return;
        }
        let moved = event.position - drag.at;
        if drag.place.is_none() && moved.x.abs() <= SLOP && moved.y.abs() <= SLOP {
            return;
        }
        drag.pointer = event.position;
        drag.place = Some(view.read(cx).position_at(event.position));
        if drag._scrolling.is_none() {
            drag._scrolling = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(SCROLL_EVERY).await;
                    let goes_on = this.update(cx, |note, cx| note.scroll_while_dragging(cx));
                    if !goes_on.unwrap_or_default() {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    fn scroll_while_dragging(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(drag), Some(view)) = (&mut self.drag, &self.view) else {
            return false;
        };
        let pointer = drag.pointer;
        let step = edge_step(pointer, view.read(cx).viewport()).y;
        if step != px(0.) {
            drag.place = Some(view.read(cx).position_at(pointer));
            view.update(cx, |view, cx| {
                let offset = view.scroll_offset() - step;
                view.set_scroll_offset(offset, cx);
            });
            cx.notify();
        }
        true
    }

    pub(super) fn drag_ends(
        &mut self,
        is_copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        cx.notify();
        let Some(place) = drag.place else {
            if self.press.is_none()
                && let Some(view) = &self.view
            {
                let place = view.read(cx).position_at(drag.at);
                self.select(place..place, window, cx);
            }
            return false;
        };
        self.press = None;
        let slice = self
            .view
            .as_ref()
            .map(|view| view.read(cx).selection_slice());
        if let Some(slice) = slice {
            self.apply(cx, |state| drop_text(state, slice, place, is_copy));
        }
        self.focus_text(window, cx);
        true
    }

    pub(super) fn drag_cancelled(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.press = None;
            cx.notify();
        }
    }

    pub(super) fn drag_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.drag.is_some() && event.keystroke.key == "escape" {
            self.drag_cancelled(cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn drag_marks(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let drag = self.drag.as_ref()?;
        let view = self.view.as_ref()?.read(cx);
        let caret = view.bounds_of(drag.place?..drag.place?);
        let theme = cx.theme();
        let caret = caret.map(|caret| {
            let line = div()
                .w(px(1.))
                .h(caret.size.height)
                .bg(theme.colors.text_primary);
            anchored().position(caret.origin).child(line)
        });
        let label = div()
            .max_w(px(320.))
            .px(px(4.))
            .rounded(theme.radius.sm)
            .bg(theme.colors.bg_secondary)
            .text_color(theme.colors.text_secondary)
            .text_size(theme.scale.text.sm)
            .truncate()
            .child(drag.label.clone());
        let beside = drag.pointer + point(px(8.), px(8.));
        let marks = div()
            .children(caret)
            .child(anchored().position(beside).child(label));
        Some(deferred(marks).into_any_element())
    }
}
