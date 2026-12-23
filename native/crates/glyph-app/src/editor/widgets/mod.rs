mod button;
mod callouts;
mod code;
mod contents;
mod details;
mod disclosures;
mod embeds;
mod excerpts;
mod fresh;
mod images;
mod live;
mod previews;
mod tables;
mod tasks;

use gpui::{App, Bounds, Entity, Pixels, WeakEntity, Window};
use markraft_core::TransactionSpec;
use markraft_gpui::{EditorView, PlacedLine, Widget};

use super::{
    note::NoteEditor,
    present::{BlockKind, Facts, WidgetSource},
    rollover::move_buttons,
};

pub use button::OverlayButton;
use excerpts::Excerpts;
use previews::Previews;
pub use tasks::status_mark;

pub struct NoteWidgets {
    note: WeakEntity<NoteEditor>,
    excerpts: Excerpts,
    previews: Previews,
}

pub struct Frame<'a> {
    pub facts: &'a Facts,
    pub lines: &'a [PlacedLine],
    pub column: Bounds<Pixels>,
    pub view: &'a Entity<EditorView>,
    pub note: &'a Entity<NoteEditor>,
}

impl NoteWidgets {
    pub fn new(note: WeakEntity<NoteEditor>) -> Self {
        Self {
            note,
            excerpts: Excerpts::default(),
            previews: Previews::default(),
        }
    }
}

impl WidgetSource for NoteWidgets {
    fn replaced_height(&self, facts: &Facts, index: usize) -> Option<Pixels> {
        match facts.flow(index)?.own().kind {
            BlockKind::Toc => Some(contents::height(facts)),
            BlockKind::Embed => embeds::height(facts, index, &self.excerpts),
            BlockKind::WholeDetails => details::height(facts, index, &self.excerpts),
            BlockKind::Code => previews::height(facts, index, &self.previews, &self.excerpts),
            _ => None,
        }
    }

    fn widgets(
        &self,
        facts: &Facts,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        view: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Widget> {
        let Some(note) = self.note.upgrade() else {
            return Vec::new();
        };
        let frame = Frame {
            facts,
            lines,
            column,
            view,
            note: &note,
        };
        let mut widgets = tasks::checkboxes(&frame, window, cx);
        widgets.extend(callouts::icons(&frame));
        widgets.extend(disclosures::toggles(&frame, window, cx));
        widgets.extend(contents::cards(&frame));
        widgets.extend(embeds::cards(&frame, &self.excerpts, window, cx));
        widgets.extend(details::bodies(&frame, &self.excerpts, window, cx));
        widgets.extend(code::controls(&frame));
        widgets.extend(tables::controls(&frame, cx));
        widgets.extend(move_buttons(&frame, cx));
        widgets.extend(images::handles(&frame, window, cx));
        widgets.extend(previews::cards(
            &frame,
            &self.previews,
            &self.excerpts,
            window,
            cx,
        ));
        let covers = fresh::covers(&frame, note.read(cx).fresh);
        if !covers.is_empty() {
            window.request_animation_frame();
        }
        widgets.extend(covers);
        widgets
    }
}

pub fn apply(
    view: &Entity<EditorView>,
    cx: &mut App,
    edit: impl FnOnce(&EditorView) -> Option<TransactionSpec>,
) -> bool {
    view.update(cx, |view, cx| {
        edit(view).is_some_and(|spec| view.dispatch([spec], cx))
    })
}
