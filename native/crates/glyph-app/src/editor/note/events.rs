use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{AppContext as _, Context, Entity, Window};
use markraft_core::{
    Node, Selection, TransactionSpec,
    projection::{Line, Projection},
};
use markraft_gpui::{EditRejection, EditorEvent, EditorView, Setup};

use super::{NoteEditor, NoteEvent};
use crate::{
    editor::{
        EditorMode,
        present::{GlyphPresenter, Metrics, editor_style},
        session::{NoteSession, SessionEvent},
        settings::ActiveSettings,
        text::{
            markdown::{self, MarkdownKind},
            raw_lines,
        },
        widgets::NoteWidgets,
    },
    t,
    theme::{ActiveTheme as _, Theme},
    ui::report_error,
};

struct Place {
    selection: Range<usize>,
    scroll: gpui::Pixels,
    text: String,
}

fn shifted(old: &str, new: &str, at: usize) -> usize {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    if at <= prefix {
        return at;
    }
    let room = old.len().min(new.len()) - prefix;
    let tail = old.iter().rev().zip(new.iter().rev()).take(room);
    let suffix = tail.take_while(|(a, b)| a == b).count();
    if at + suffix >= old.len() {
        (at + new.len()).saturating_sub(old.len())
    } else {
        prefix
    }
}

fn char_offset(projection: &Projection, position: usize) -> usize {
    let Some(index) = projection.line_at(position) else {
        return 0;
    };
    let line = &projection.lines()[index];
    let before = &projection.plain_text()[..line.byte_range().start];
    before.chars().count() + line.pos_to_offset(position).unwrap_or(0)
}

fn position_of(projection: &Projection, offset: usize) -> usize {
    let mut left = offset;
    for (index, line) in projection.lines().iter().enumerate() {
        let length = projection
            .line_text(index)
            .map_or(0, |text| text.chars().count());
        if left <= length {
            return line.offset_to_pos(left).unwrap_or(line.to());
        }
        left -= length + 1;
    }
    projection.lines().last().map_or(0, Line::to)
}

impl NoteEditor {
    pub(super) fn session_event(
        &mut self,
        _: &Entity<NoteSession>,
        event: &SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionEvent::Opened => self.opened(window, cx),
            SessionEvent::Reloaded => self.reloaded(cx),
            SessionEvent::Saved => cx.emit(NoteEvent::Saved),
            SessionEvent::SaveFailed(error) => {
                report_error(t!("editor:note.saveFailed"), error, window, cx);
            }
            SessionEvent::LinksChanged => self.check_links(true, cx),
            SessionEvent::Conflict(_) | SessionEvent::FrontMatterChanged => {}
        }
        cx.notify();
    }

    fn opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.session.read(cx).mode();
        let rebuilt = self.view.is_none() || self.mode.is_raw() != mode.is_raw();
        self.mode = mode;
        if rebuilt {
            let focused = self.view.as_ref().is_some_and(|view| {
                gpui::Focusable::focus_handle(view.read(cx), cx).contains_focused(window, cx)
            });
            self.build_view(window, cx);
            if focused || std::mem::take(&mut self.focus_on_open) {
                self.focus_text(window, cx);
            }
        }
        self.apply_mode(window, cx);
        if rebuilt {
            self.restore_folded_branches(window, cx);
        }
        self.check_links(rebuilt, cx);
        self.arrived(window, cx);
        cx.emit(NoteEvent::ModeChanged(mode));
    }

    fn build_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.session.read(cx).document().cloned() else {
            return;
        };
        let raw = self.mode.is_raw();
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let presenter = Rc::new(GlyphPresenter::new(theme.clone(), metrics.clone()));
        presenter.set_widgets(Rc::new(NoteWidgets::new(cx.weak_entity())));
        let guard = self.session.downgrade();
        let placeholder = self.options.placeholder.clone();
        let placeholder = placeholder.unwrap_or_else(|| t!("editor:note.placeholder"));
        let view = cx.new(|cx| {
            let setup = if raw {
                Setup::new(raw_lines::schema().clone())
            } else {
                Setup::new(markdown::schema().clone())
                    .types(markdown::types().clone())
                    .kind(Arc::new(MarkdownKind::default()))
                    .extensions(markdown::extensions())
            };
            let buffer = guard
                .read_with(cx, |session, _| session.buffer().cloned())
                .ok()
                .flatten();
            EditorView::new(setup.doc(doc), cx)
                .with_style(editor_style(&theme, &metrics))
                .with_file_paste(true)
                .with_placeholder(placeholder)
                .with_transaction_guard(move |transactions| match &buffer {
                    Some(buffer) => buffer
                        .accept(transactions)
                        .map_err(EditRejection::Protected),
                    None => Ok(()),
                })
        });
        if !raw {
            let pictures = self.picture_loader(cx);
            view.update(cx, |view, cx| {
                view.set_presenter(Some(presenter.clone()), cx);
                view.set_image_loader(Some(pictures), cx);
            });
        }
        self.presenter = (!raw).then_some(presenter);
        self.view_events = Some(cx.subscribe_in(&view, window, Self::view_event));
        self.view = Some(view);
    }

    pub(super) fn metrics(&self, theme: &Theme, window: &Window) -> Metrics {
        Metrics::new(
            theme,
            self.settings,
            self.mode,
            window.viewport_size().width,
            window.text_system(),
        )
    }

    pub(super) fn settings_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = ActiveSettings::get(cx);
        self.apply_look(window, cx);
        cx.notify();
    }

    pub(super) fn apply_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let Some(view) = &self.view else {
            return;
        };
        let height = window.viewport_size().height;
        let mut style = editor_style(&theme, &metrics);
        style.lead_in = self.options.surface.lead_in(height);
        style.lead_out = self.options.surface.lead_out(height);
        if let Some(presenter) = &self.presenter {
            presenter.set_look(theme, metrics);
        }
        view.update(cx, |view, cx| {
            view.set_style(style, cx);
            view.refresh_presentation(cx);
        });
    }

    fn apply_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read_only = self.options.read_only || self.mode == EditorMode::Preview;
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| view.set_read_only(read_only, cx));
        }
        self.apply_look(window, cx);
    }

    fn reloaded(&mut self, cx: &mut Context<Self>) {
        let (Some(view), Some(doc)) =
            (self.view.clone(), self.session.read(cx).document().cloned())
        else {
            return;
        };
        let buffer = self.session.read(cx).buffer().cloned();
        view.update(cx, |view, cx| {
            let place = Self::place(view);
            view.set_transaction_guard(move |transactions| match &buffer {
                Some(buffer) => buffer
                    .accept(transactions)
                    .map_err(EditRejection::Protected),
                None => Ok(()),
            });
            view.replace_doc(doc, cx);
            Self::restore(view, &place, cx);
        });
        self.check_links(true, cx);
    }

    fn place(view: &EditorView) -> Place {
        let projection = view.projection();
        let state = view.state();
        let (selection, doc) = (state.selection(), state.doc());
        Place {
            selection: char_offset(&projection, selection.from(doc))
                ..char_offset(&projection, selection.to(doc)),
            scroll: view.scroll_offset(),
            text: projection.plain_text().to_owned(),
        }
    }

    fn restore(view: &mut EditorView, place: &Place, cx: &mut Context<EditorView>) {
        let projection = view.projection();
        let text = projection.plain_text().to_owned();
        let moved = |offset| position_of(&projection, shifted(&place.text, &text, offset));
        let (from, to) = (moved(place.selection.start), moved(place.selection.end));
        let selection = Selection::text(from, to);
        view.dispatch([TransactionSpec::new().selection(selection)], cx);
        view.set_scroll_offset(place.scroll, cx);
    }

    fn view_event(
        &mut self,
        view: &Entity<EditorView>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let EditorEvent::Changed { .. } = event {
            let doc: Node = view.read(cx).committed_document().clone();
            self.session
                .update(cx, |session, cx| session.edited(doc, cx));
            self.check_links(false, cx);
            self.keep_folded_branches(window, cx);
        }
        let rejected = view.update(cx, |view, _| view.take_edit_error());
        if let Some(rejection) = rejected
            && !matches!(rejection, EditRejection::ReadOnly(_))
        {
            report_error(t!("editor:note.editRefused"), &rejection, window, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::shifted;

    #[test]
    fn offsets_follow_the_text_around_an_outside_edit() {
        assert_eq!(shifted("one two three", "one 2 three", 2), 2);
        assert_eq!(shifted("one two three", "one 2 three", 10), 8);
        assert_eq!(shifted("one two three", "one 2 three", 6), 4);
        assert_eq!(shifted("", "new", 0), 0);
    }
}
