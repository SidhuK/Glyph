use glyph_core::rel_path::{is_previewable_note_path, normalize_rel_path};
use gpui::{Bounds, Context, MouseMoveEvent, Pixels, Point, SharedString, Window};

use super::{NoteEditor, NoteEvent};

#[derive(Clone, Debug, PartialEq)]
pub struct HoveredLink {
    pub target: SharedString,
    pub bounds: Bounds<Pixels>,
}

impl NoteEditor {
    fn link_under(&self, point: Point<Pixels>, cx: &Context<Self>) -> Option<HoveredLink> {
        let view = self.view.as_ref()?.read(cx);
        let at = view.wiki_link_under(point)?;
        let node = view.wiki_link_at(at)?;
        let attr = |name: &str| node.attrs().get(name);
        if attr("embed").and_then(|embed| embed.as_bool()) == Some(true) {
            return None;
        }
        let target = attr("target")?.as_str()?;
        let is_missing = self
            .presenter
            .as_ref()
            .is_some_and(|presenter| presenter.is_unresolved(target));
        let note = normalize_rel_path(target.split('#').next().unwrap_or(target));
        if is_missing || !is_previewable_note_path(&note) {
            return None;
        }
        Some(HoveredLink {
            target: note.into(),
            bounds: view.bounds_of(at..at + 1)?,
        })
    }

    fn hover_link(&mut self, link: Option<HoveredLink>, cx: &mut Context<Self>) {
        if self.hovered_link != link {
            self.hovered_link.clone_from(&link);
            cx.emit(NoteEvent::LinkHovered(link));
        }
    }

    pub(super) fn pointed(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dragged(event, cx);
        let link = event
            .pressed_button
            .is_none()
            .then(|| self.link_under(event.position, cx))
            .flatten();
        self.hover_link(link, cx);
    }

    pub(super) fn pointer_crossed(
        &mut self,
        inside: &bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !inside {
            self.hover_link(None, cx);
        }
    }
}
