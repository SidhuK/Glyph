mod closing;
mod dragging;
mod modes;
mod spacing;
mod spelling;
mod suggestions;
mod typing;
mod undoing;
mod vim;

use std::{sync::Arc, time::Duration};

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_base::Root;
use markraft_core::{Selection, Transaction, TransactionSpec};
use markraft_gpui::EditorCx;

use super::{EditorOptions, NoteEditor, events::position_of};
use crate::{
    app::testing::TestApp,
    commands::Command,
    editor::{EditorMode, host::memory::MemoryHost, session::AUTOSAVE_DELAY},
};

struct Opened<'a> {
    _app: TestApp,
    host: MemoryHost,
    note: Entity<NoteEditor>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Opened<'a> {
    fn new(text: &str, cx: &'a mut TestAppContext) -> Self {
        Self::in_mode(text, EditorMode::Edit, cx)
    }

    fn in_mode(text: &str, mode: EditorMode, cx: &'a mut TestAppContext) -> Self {
        let mut opened = Self::unfocused(text, mode, cx);
        opened.focus();
        opened
    }

    fn focus(&mut self) {
        self.note
            .update_in(self.cx, |note, window, cx| note.focus_text(window, cx));
        self.cx.run_until_parked();
    }

    fn unfocused(text: &str, mode: EditorMode, cx: &'a mut TestAppContext) -> Self {
        let app = TestApp::start(cx);
        let host = MemoryHost::new(text);
        let shared = Arc::new(host.clone());
        let mut held = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let options = EditorOptions {
                mode,
                ..EditorOptions::default()
            };
            let note = cx.new(|cx| NoteEditor::new(shared, options, window, cx));
            held = Some(note.clone());
            Root::new(note, window, cx)
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        Self {
            _app: app,
            host,
            note: held.expect("the window built the note"),
            cx,
        }
    }

    fn wait(&mut self, delay: Duration) {
        self.cx.executor().advance_clock(delay);
        self.cx.run_until_parked();
    }

    fn saved(&mut self) -> String {
        self.wait(AUTOSAVE_DELAY);
        self.host.text()
    }

    fn run(&mut self, command: Command) {
        self.note
            .update_in(self.cx, |note, window, cx| note.run(command, window, cx));
        self.cx.run_until_parked();
    }

    fn step_back(&mut self, times: usize) {
        self.history(times, |cx| cx.undo());
    }

    fn step_forward(&mut self, times: usize) {
        self.history(times, |cx| cx.redo());
    }

    fn history(&mut self, times: usize, step: fn(&mut EditorCx<'_>) -> Option<Transaction>) {
        for _ in 0..times {
            self.note.update(self.cx, |note, cx| {
                let view = note.view.clone().expect("the note is open");
                view.update(cx, |view, cx| view.as_extension("test", step, cx));
            });
        }
        self.cx.run_until_parked();
    }

    fn place(&mut self, before: &str) {
        self.note.update(self.cx, |note, cx| {
            let view = note.view.clone().expect("the note is open");
            view.update(cx, |view, cx| {
                let projection = view.projection();
                let text = projection.plain_text();
                let found = text.find(before).expect("the note reads this text");
                let offset = text[..found].chars().count();
                let caret = Selection::cursor(position_of(&projection, offset));
                view.dispatch([TransactionSpec::new().selection(caret)], cx);
            });
        });
        self.cx.run_until_parked();
    }
}
