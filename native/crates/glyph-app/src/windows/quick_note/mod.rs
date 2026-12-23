mod controls;
mod draft;
mod footer;
mod frame;
mod header;
mod opening;
mod place;
mod saved;
mod saving;
#[cfg(test)]
mod tests;
mod text;
mod tuck;
mod view;

use std::sync::Arc;

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, SharedString, Subscription, Task, Window,
};

use self::{
    draft::DraftHost,
    frame::{Frame, SAVE_DELAY},
    tuck::Tuck,
};
pub use opening::show;

use super::hide;
use crate::{
    app::{SaveRegistration, core, day, saves_in},
    commands::{Command, register_in_any_window},
    editor::{EditorMode, EditorOptions, NoteEditor, NoteEvent, SessionEvent, Surface},
    shell::{main_context, main_shell},
    t,
    tasks::{TaskFields, TaskFieldsEvent},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Note,
    Task,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Append,
    New,
}

pub struct QuickNote {
    kind: Kind,
    mode: Mode,
    chosen: Option<String>,
    space: Option<SharedString>,
    editor: Entity<NoteEditor>,
    fields: Entity<TaskFields>,
    focus: FocusHandle,
    words: usize,
    characters: usize,
    exists: Option<(String, bool)>,
    error: Option<SharedString>,
    confirmation: Option<SharedString>,
    is_saving: bool,
    tuck: Option<Tuck>,
    frame: Frame,
    confirming: Option<Task<()>>,
    tucking: Option<Task<()>>,
    checking: Option<Task<()>>,
    storing: Option<Task<()>>,
    _saves: [SaveRegistration; 2],
    _shell: Option<Subscription>,
    _view: Option<Subscription>,
    _changes: Vec<Subscription>,
}

pub(super) fn init(cx: &mut App) {
    register_in_any_window(Command::OpenQuickNote, cx, |_, _| true, |_, cx| show(cx));
}

impl QuickNote {
    fn new(frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let context = main_context(cx);
        let host = DraftHost::new(core(cx).clone(), context.as_ref(), "");
        let options = EditorOptions {
            surface: Surface::Draft,
            mode: EditorMode::Edit,
            placeholder: Some(t!("quickNoteWindow.placeholder")),
            ..EditorOptions::default()
        };
        let editor = cx.new(|cx| NoteEditor::new(Arc::new(host), options, window, cx));
        let session = editor.read(cx).session().clone();
        let fields = cx.new(|cx| TaskFields::new(None, None, window, cx));
        let (noted, listed) = (session.downgrade(), cx.weak_entity());
        let saves = saves_in(window, cx);
        let saves = [
            saves.register(move |cx| {
                noted
                    .update(cx, |session, cx| session.flush(cx))
                    .unwrap_or_else(|_| Task::ready(Ok(())))
            }),
            saves.register(move |cx| {
                listed
                    .update(cx, |note, cx| note.store_task(cx))
                    .unwrap_or_else(|_| Task::ready(Ok(())))
            }),
        ];
        let today = day(cx).clone();
        let changes = vec![
            cx.observe(&session, |note, _, cx| note.typed(cx)),
            cx.subscribe(&session, |note, session, event, cx| {
                if let SessionEvent::SaveFailed(error) = event {
                    note.error = Some(error.clone().into());
                }
                if let SessionEvent::Reloaded = event {
                    session.update(cx, |_, cx| cx.notify());
                }
                cx.notify();
            }),
            cx.subscribe_in(&editor, window, |note, editor, event, window, cx| {
                if let NoteEvent::ModeChanged(_) = event {
                    editor.update(cx, |editor, cx| editor.caret_to_end(window, cx));
                    let view = editor.read(cx).view().cloned();
                    note._view = view.map(|view| cx.observe(&view, |note, _, cx| note.typed(cx)));
                }
            }),
            cx.subscribe_in(&fields, window, |note, _, event, window, cx| match event {
                TaskFieldsEvent::Submit => note.save(window, cx),
                TaskFieldsEvent::Cancel => hide(window, cx),
            }),
            cx.observe_window_bounds(window, |note, window, cx| note.moved(window, cx)),
            cx.observe_window_activation(window, |_, _, cx| cx.notify()),
            cx.observe(&today, |note, _, cx| note.retarget(cx)),
            cx.observe_global::<crate::shell::ShellSettings>(|note, cx| note.retarget(cx)),
            note_keys(window, cx),
        ];
        let mut note = Self {
            kind: Kind::Note,
            mode: Mode::Append,
            chosen: None,
            space: None,
            editor,
            fields,
            focus: cx.focus_handle(),
            words: 0,
            characters: 0,
            exists: None,
            error: None,
            confirmation: None,
            is_saving: false,
            tuck: None,
            frame,
            confirming: None,
            tucking: None,
            checking: None,
            storing: None,
            _saves: saves,
            _shell: None,
            _view: None,
            _changes: changes,
        };
        note.restore_task(window, cx);
        note
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_tucking(cx);
        let shell = main_shell(cx);
        self._shell = shell.map(|shell| cx.observe(&shell, |note, _, cx| note.follow_space(cx)));
        self.follow_space(cx);
        self.retarget(cx);
        self.focus_input(window, cx);
    }

    fn choose_kind(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.confirmation = None;
        self.error = None;
        self.focus_input(window, cx);
        cx.notify();
    }

    fn choose_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        self.confirmation = None;
        self.focus_input(window, cx);
        cx.notify();
    }

    fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.kind {
            Kind::Note => self
                .editor
                .update(cx, |editor, cx| editor.focus_text(window, cx)),
            Kind::Task => self
                .fields
                .update(cx, |fields, cx| fields.focus(window, cx)),
        }
    }

    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.frame.changed(window, cx) {
            return;
        }
        self.frame.saving = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            note.update(cx, |note, cx| note.frame.save(cx)).ok();
        }));
    }
}

fn note_keys(window: &Window, cx: &mut Context<QuickNote>) -> Subscription {
    let (note, handle) = (cx.weak_entity(), window.window_handle());
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != handle {
            return;
        }
        let pressed = note.update(cx, |note, cx| note.pressed(&event.keystroke, window, cx));
        if pressed.unwrap_or(false) {
            window.prevent_default();
            cx.stop_propagation();
        }
    })
}
