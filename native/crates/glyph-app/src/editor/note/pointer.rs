use gpui::{Context, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Window, px};
use markraft_core::{Selection, TransactionSpec};

use super::{
    NoteEditor, NoteEvent,
    opening::is_web,
    target::{Target, target_at},
};
use crate::editor::EditorMode;

const SLOP: Pixels = px(4.);

pub(super) struct Press {
    target: Target,
    at: gpui::Point<Pixels>,
}

impl NoteEditor {
    pub(super) fn pressed(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.press = None;
        let plain = event.button == MouseButton::Left
            && event.click_count == 1
            && !event.modifiers.shift
            && !event.modifiers.control
            && !event.modifiers.alt;
        if !plain || window.default_prevented() {
            return;
        }
        let (Some(presenter), Some(view)) = (&self.presenter, &self.view) else {
            return;
        };
        let target = {
            let view = view.read(cx);
            target_at(&presenter.facts(), view, event.position)
        };
        let Some(target) = target else {
            return;
        };
        self.press = Some(Press {
            target,
            at: event.position,
        });
        window.prevent_default();
        cx.stop_propagation();
    }

    pub(super) fn released(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(press) = self.press.take() else {
            return;
        };
        let moved = event.position - press.at;
        if moved.x.abs() > SLOP || moved.y.abs() > SLOP {
            return;
        }
        cx.stop_propagation();
        self.follow(press.target, window, cx);
    }

    fn follow(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        match target {
            Target::Token(query) => cx.emit(NoteEvent::Search(query.into())),
            Target::Footnote(position) => self.scroll_to_position(position, window, cx),
            Target::WikiLink(target) => self.open_wiki_link(target, window, cx),
            Target::Link { href, address } => {
                if self.expands_link(&href, &address, cx) {
                    self.select(address, window, cx);
                } else {
                    self.open_link(href, window, cx);
                }
            }
        }
    }

    fn expands_link(
        &self,
        href: &str,
        address: &std::ops::Range<usize>,
        cx: &Context<Self>,
    ) -> bool {
        if self.mode == EditorMode::Preview || self.options.read_only || href.starts_with('#') {
            return false;
        }
        if href.to_ascii_lowercase().starts_with("glyph:") {
            return false;
        }
        let Some(view) = &self.view else {
            return false;
        };
        let state = view.read(cx).state();
        let (doc, selection) = (state.doc(), state.selection());
        let (from, to) = (selection.from(doc), selection.to(doc));
        let expanded = from <= address.end && to >= address.start;
        let bare = doc.text_between(state.schema(), address.start, address.end, None, None) == href
            && !self.follows_bracket(address.start, cx);
        !(bare || expanded && is_web(href))
    }

    fn follows_bracket(&self, start: usize, cx: &Context<Self>) -> bool {
        let Some(view) = &self.view else {
            return false;
        };
        let state = view.read(cx).state();
        start >= 2
            && state
                .doc()
                .text_between(state.schema(), start - 2, start, None, None)
                .ends_with(['(', '<'])
    }

    pub(super) fn select(
        &mut self,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.view.clone() else {
            return;
        };
        view.update(cx, |view, cx| {
            let selection = Selection::text(range.start, range.end);
            let spec = TransactionSpec::new()
                .selection(selection)
                .scroll_into_view();
            view.dispatch([spec], cx);
        });
        self.focus_text(window, cx);
    }
}
