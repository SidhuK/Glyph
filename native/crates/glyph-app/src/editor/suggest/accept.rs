use glyph_core::note_text::wiki_link::{WikiLinkQuery, split_wiki_link_query};
use gpui::{Context, Window};
use markraft_core::{Selection, TransactionSpec, commands as core_commands};
use markraft_gpui::EditorView;

use super::{
    super::{
        NoteEditor,
        edits::{Blocks, retype},
    },
    choices::{Choice, linked_name},
    slash::SlashAction,
    trigger::TriggerKind,
};
use crate::{
    commands::Command,
    editor::{present::TOC_MARKER, space::encoded_address},
};

const CLOSING: &str = "]]";

fn follows(view: &EditorView, at: usize, text: &str) -> bool {
    let doc = view.state().doc();
    let end = at + text.chars().count();
    doc.resolve(at)
        .is_ok_and(|here| here.end(here.depth()) >= end)
        && doc.text_between(view.state().schema(), at, end, None, None) == text
}

impl NoteEditor {
    fn take_range(&mut self, cx: &mut Context<Self>) -> Option<(usize, usize)> {
        let menu = self.menu.take()?;
        cx.notify();
        Some((menu.from, menu.to))
    }

    fn replace_typed(&mut self, closing: &str, text: &str, linked: bool, cx: &mut Context<Self>) {
        let Some((from, to)) = self.take_range(cx) else {
            return;
        };
        self.edit_view(cx, |view, cx| {
            let closed = !closing.is_empty() && follows(view, to, closing);
            let to = to + if closed { closing.chars().count() } else { 0 };
            view.begin_undo_group();
            retype(view, from, to, text, cx);
            if linked && !follows(view, view.head(), " ") {
                view.run_command(&core_commands::insert_text(" "), cx);
            }
            view.end_undo_group();
        });
    }

    fn link_to(&mut self, inner: &str, cx: &mut Context<Self>) {
        let raw = self.mode.is_raw();
        let mark = if self.links_embed() { "!" } else { "" };
        self.replace_typed(CLOSING, &format!("{mark}[[{inner}]]"), !raw, cx);
    }

    fn links_embed(&self) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|menu| menu.trigger.kind == TriggerKind::WikiLink { embed: true })
    }

    pub(super) fn accept(
        &mut self,
        index: usize,
        by_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.menu.as_ref();
        let Some(choice) = chosen.and_then(|menu| menu.choices.get(index)).cloned() else {
            return;
        };
        match choice {
            Choice::Slash(entry) => {
                if let Some(item) = entry.item() {
                    self.run_slash(&item.action, window, cx);
                }
                return;
            }
            Choice::Note(link) if by_tab => {
                let mark = if self.links_embed() { "!" } else { "" };
                self.replace_typed("", &format!("{mark}[[{}", link.insert), false, cx);
            }
            Choice::Note(link) | Choice::Heading(link) => self.link_to(&link.insert, cx),
            Choice::Create(name) => self.link_to(&name, cx),
            Choice::Tag { name, .. } => self.replace_typed("", &format!("#{name} "), false, cx),
            Choice::Person { handle, .. } => {
                let from = self.menu.as_ref().map(|menu| menu.from);
                self.replace_typed("", &format!("@{handle}"), false, cx);
                self.close_menu(cx);
                self.dismissed = from;
            }
            Choice::Address(link) => {
                let address = encoded_address(&link.insert);
                self.replace_typed(")", &format!("]({address})"), false, cx);
            }
            Choice::Snippet { display, .. } => {
                let (text, back) = if display {
                    ("$$\n\t\n$$", 3)
                } else {
                    ("$$", 1)
                };
                self.replace_typed("", text, false, cx);
                self.move_caret_back(back, cx);
            }
        }
        self.focus_text(window, cx);
    }

    fn move_caret_back(&mut self, by: usize, cx: &mut Context<Self>) {
        self.edit_view(cx, |view, cx| {
            let caret = Selection::cursor(view.head().saturating_sub(by));
            view.dispatch([TransactionSpec::new().selection(caret)], cx);
        });
    }

    pub(super) fn accept_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &self.menu else {
            return false;
        };
        if !matches!(menu.trigger.kind, TriggerKind::WikiLink { .. }) {
            return false;
        }
        let query = menu.trigger.query.clone();
        let inner = match split_wiki_link_query(&query) {
            WikiLinkQuery::File(_) => linked_name(&query).to_owned(),
            WikiLinkQuery::Heading { target, query } if query.trim().is_empty() => {
                target.to_owned()
            }
            WikiLinkQuery::Heading { target, query } => format!("{target}#{}", query.trim()),
        };
        if inner.is_empty() || inner.starts_with('#') {
            return false;
        }
        self.link_to(&inner, cx);
        self.focus_text(window, cx);
        true
    }

    pub(super) fn run_slash(
        &mut self,
        action: &SlashAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *action == SlashAction::Template {
            let range = self.take_range(cx);
            if let Some((from, to)) = range {
                self.ask_for_template(from..to, window, cx);
            }
            return;
        }
        let view = self.view.clone();
        if let Some(view) = &view {
            view.update(cx, |view, _| view.begin_undo_group());
        }
        self.replace_typed("", "", false, cx);
        match action {
            SlashAction::Run(command) => self.run(*command, window, cx),
            SlashAction::Paint(paint) => self.paint(*paint, window, cx),
            SlashAction::Embed { language, text } => self.insert(Blocks::code(language, text), cx),
            SlashAction::Contents => self.insert(Blocks::raw(TOC_MARKER), cx),
            SlashAction::Math { display } => self.insert_formula(*display, window, cx),
            SlashAction::Field { field, query } => self.edit_field(*field, query, window, cx),
            SlashAction::Template => {}
        }
        if let Some(view) = &view {
            view.update(cx, |view, _| view.end_undo_group());
        }
        let keeps_focus = matches!(action, SlashAction::Math { .. } | SlashAction::Field { .. })
            || *action == SlashAction::Run(Command::InsertImage);
        if !keeps_focus {
            self.focus_text(window, cx);
        }
    }
}
