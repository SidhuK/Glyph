use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{AppContext as _, Context, Entity, Window, px};
use markraft_core::{
    Node, Selection, TransactionSpec,
    projection::{Line, Projection},
};
use markraft_gpui::{EditRejection, EditorEvent, EditorView, Setup};

use super::{NoteEditor, NoteEvent, raw::RawView};
use crate::{
    editor::{
        EditorMode,
        messages::editor_messages,
        present::{GlyphPresenter, Metrics, editor_style},
        ribbon,
        session::{NoteSession, SessionEvent},
        settings::ActiveSettings,
        text::{
            Buffer,
            markdown::{self, MarkdownKind},
            raw_lines,
        },
        widgets::NoteWidgets,
    },
    t,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::report_error,
};

const CURRENT_MATCH_STRENGTH: f32 = 34.;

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

pub(super) fn position_of(projection: &Projection, offset: usize) -> usize {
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

fn guard(
    buffer: Option<Buffer>,
) -> impl Fn(&[markraft_core::Transaction]) -> Result<(), EditRejection> + 'static {
    move |transactions| match &buffer {
        Some(buffer) => buffer
            .accept(transactions)
            .map_err(EditRejection::Protected),
        None => Ok(()),
    }
}

const MEASURED: gpui::Pixels = px(20_000.);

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
            SessionEvent::Reloaded => {
                self.reloaded(cx);
                self.show_front_matter(window, cx);
            }
            SessionEvent::Saved => {
                self.check_rollover(cx);
                cx.emit(NoteEvent::Saved);
            }
            SessionEvent::SaveFailed(_) if self.options.surface.shows_own_errors() => {}
            SessionEvent::SaveFailed(error) => {
                report_error(t!("editor:note.saveFailed"), error, window, cx);
            }
            SessionEvent::LinksChanged => self.check_links(true, cx),
            SessionEvent::Conflict(found) => self.ask_about_conflict(found.clone(), window, cx),
            SessionEvent::FrontMatterChanged => self.show_front_matter(window, cx),
        }
        cx.notify();
    }

    pub(super) fn text_is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.view.as_ref().is_some_and(|view| {
            gpui::Focusable::focus_handle(view.read(cx), cx).contains_focused(window, cx)
        })
    }

    fn opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.session.read(cx).mode();
        let rebuilt = self.view.is_none() || self.mode.is_raw() != mode.is_raw();
        self.mode = mode;
        if rebuilt {
            let focused = self.text_is_focused(window, cx);
            self.build_view(window, cx);
            if focused || std::mem::take(&mut self.focus_on_open) {
                self.focus_text(window, cx);
            }
        }
        self.show_front_matter(window, cx);
        self.apply_mode(window, cx);
        if rebuilt {
            self.restore_folded_branches(window, cx);
        }
        self.check_links(rebuilt, cx);
        self.arrived(window, cx);
        self.search(cx);
        self.check_rollover(cx);
        cx.emit(NoteEvent::ModeChanged(mode));
    }

    fn build_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.session.read(cx).document().cloned() else {
            return;
        };
        let raw = self.mode.is_raw();
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let placeholder = self.options.placeholder.clone();
        let placeholder = placeholder.unwrap_or_else(|| t!("editor:note.placeholder"));
        let buffer = self.session.read(cx).buffer().cloned();
        let view = cx.new(|cx| {
            let setup = if raw {
                Setup::new(raw_lines::schema().clone()).types(raw_lines::types().clone())
            } else {
                Setup::new(markdown::schema().clone())
                    .types(markdown::types().clone())
                    .kind(Arc::new(MarkdownKind))
                    .extensions(markdown::extensions())
            };
            EditorView::new(setup.doc(doc), cx)
                .with_style(editor_style(&theme, &metrics))
                .with_messages(editor_messages())
                .with_file_paste(true)
                .with_placeholder(placeholder)
                .with_transaction_guard(guard(buffer))
        });
        self.menu = None;
        self.popup = None;
        self.entered = false;
        let text_focus = gpui::Focusable::focus_handle(view.read(cx), cx);
        self.view_events = vec![
            cx.on_focus_in(&text_focus, window, |note, _, cx| {
                note.entered = true;
                cx.notify();
            }),
            cx.subscribe_in(&view, window, Self::view_event),
            cx.observe_in(&view, window, |note, _, window, cx| {
                if note.menu.is_some() || note.dismissed.is_some() {
                    note.suggest(false, window, cx);
                }
                note.watch_spelling(cx);
                cx.notify();
            }),
        ];
        if self.options.surface.fits_content() {
            view.update(cx, |view, cx| view.set_exact_height(Some(MEASURED), cx));
        }
        self.view = Some(view.clone());
        self.seen = Some(view.read(cx).committed_document().clone());
        if raw {
            self.presenter = None;
            self.raw = Some(RawView::new(&view, theme, metrics, cx));
            return;
        }
        let presenter = Rc::new(GlyphPresenter::new(theme, metrics));
        presenter.set_widgets(Rc::new(NoteWidgets::new(cx.weak_entity())));
        let pictures = self.picture_loader(cx);
        view.update(cx, |view, cx| {
            view.set_presenter(Some(presenter.clone()), cx);
            view.set_image_loader(Some(pictures), cx);
        });
        self.raw = None;
        self.presenter = Some(presenter);
    }

    pub(super) fn metrics(&self, theme: &Theme, window: &Window) -> Metrics {
        let metrics = Metrics::new(
            theme,
            self.settings,
            self.mode,
            window.viewport_size().width,
            window.text_system(),
        );
        self.options.surface.fit(metrics, theme)
    }

    pub(super) fn settings_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = ActiveSettings::get(cx);
        self.recheck_spelling(cx);
        self.show_front_matter(window, cx);
        self.apply_look(window, cx);
        cx.notify();
    }

    pub(super) fn language_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| view.set_messages(editor_messages(), cx));
        }
    }

    pub(in crate::editor) fn apply_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = cx.theme().clone();
        let metrics = self.metrics(&theme, window);
        let Some(view) = &self.view else {
            return;
        };
        let height = window.viewport_size().height;
        let mut style = editor_style(&theme, &metrics);
        if self.shows_ribbon(cx) {
            style.bottom_overlay = px(ribbon::CLEARANCE);
        }
        style.trailing = self.options.surface.trailing();
        style.top_overlay = self.find_room();
        if self.find.is_some() {
            style.selection_inactive =
                fade(theme.colors.interactive_accent, CURRENT_MATCH_STRENGTH);
        }
        style.lead_in = self.options.surface.lead_in(height) + self.front_room();
        style.lead_out = self.options.surface.lead_out(height);
        if let Some(raw) = &mut self.raw {
            raw.set_look(view, theme, metrics, &self.vim.state, cx);
        } else if let Some(presenter) = &self.presenter {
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
            view.set_transaction_guard(guard(buffer));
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
        if let EditorEvent::Changed { text_input, .. } = event {
            let doc: Node = view.read(cx).committed_document().clone();
            let caret = view.read(cx).state().selection().from(&doc);
            self.follow_new_blocks(&doc, caret, cx);
            self.session
                .update(cx, |session, cx| session.edited(doc, cx));
            self.check_links(false, cx);
            self.keep_folded_branches(window, cx);
            self.suggest(*text_input, window, cx);
        }
        if let EditorEvent::ContextMenuRequested(request) = event {
            self.show_menu(request, window, cx);
        }
        self.vim_event(event);
        if let EditorEvent::FilesPasted(item) = event {
            self.paste_files(item, window, cx);
        }
        self.report_refusal(window, cx);
        cx.notify();
    }

    pub(in crate::editor) fn report_refusal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.view else {
            return;
        };
        let rejected = view.update(cx, |view, _| view.take_edit_error());
        if let Some(rejection) = rejected
            && !matches!(rejection, EditRejection::ReadOnly(_))
        {
            report_error(t!("editor:note.editRefused"), &rejection, window, cx);
        }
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
