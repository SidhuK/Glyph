use glyph_core::{CoreEvent, api::forget_external_markdown_window, windows::MAIN_WINDOW_LABEL};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*,
};

use super::{NoteTarget, header::header, status::status_bar};
use crate::{
    app::{SaveRegistration, core, core_events, saves_in},
    editor::{ActiveSettings, EditorOptions, ModeSwitch, NoteEditor, SaveState, Surface},
    t,
    theme::ActiveTheme as _,
    ui::ConfirmDialog,
    windows::on_close_refused,
};

pub struct NoteWindow {
    pub(super) target: NoteTarget,
    pub(super) editor: Entity<NoteEditor>,
    pub(super) modes: Entity<ModeSwitch>,
    pub(super) words: usize,
    pub(super) dismissed: Option<String>,
    pub(super) shows_saved: bool,
    pub(super) pulse: Option<Task<()>>,
    pub(super) counting: Option<Task<()>>,
    pub(super) moving: Option<Task<()>>,
    pub(super) _view: Option<Subscription>,
    _saves: SaveRegistration,
    _changes: Vec<Subscription>,
}

impl NoteWindow {
    pub fn new(target: NoteTarget, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = EditorOptions {
            surface: Surface::Window,
            mode: ActiveSettings::get(cx).mode,
            read_only: target.is_read_only,
            ..EditorOptions::default()
        };
        let editor = cx.new(|cx| NoteEditor::new(target.host(), options, window, cx));
        editor.update(cx, |editor, cx| editor.focus_text(window, cx));
        let session = editor.read(cx).session().clone();
        let closing = session.downgrade();
        let saves = saves_in(window, cx).register(move |cx| {
            closing
                .update(cx, |session, cx| session.flush(cx))
                .unwrap_or_else(|_| Task::ready(Ok(())))
        });
        let changes = vec![
            cx.subscribe_in(&editor, window, Self::follow_note),
            cx.subscribe(&session, Self::follow_session),
            cx.observe(&session, |note, _, cx| note.count_later(cx)),
            cx.subscribe_in(&core_events(cx), window, |note, _, envelope, window, cx| {
                match &envelope.event {
                    CoreEvent::SpaceChanged(change)
                        if envelope.target.reaches(MAIN_WINDOW_LABEL) =>
                    {
                        note.follow_change(change, window, cx);
                    }
                    CoreEvent::SpaceSession { .. } => cx.notify(),
                    _ => {}
                }
            }),
            cx.observe_window_activation(window, |note, window, cx| {
                if window.is_window_active() {
                    let session = note.editor.read(cx).session().clone();
                    session.update(cx, |session, cx| session.look_at_disk(cx));
                }
            }),
        ];
        let note = cx.weak_entity();
        on_close_refused(window, cx, move |error, window, cx| {
            if let Some(note) = note.upgrade() {
                offer_to_discard(&note, error, window, cx);
            }
        });
        cx.on_release(|note, cx| forget(note.target.label.clone(), cx))
            .detach();
        Self {
            modes: cx.new(|cx| ModeSwitch::new(editor.clone(), cx).at_end()),
            target,
            editor,
            words: 0,
            dismissed: None,
            shows_saved: false,
            pulse: None,
            counting: None,
            moving: None,
            _view: None,
            _saves: saves,
            _changes: changes,
        }
    }

    pub(super) fn state(&self, cx: &App) -> SaveState {
        self.editor.read(cx).session().read(cx).state().clone()
    }

    pub(super) fn is_inside(&self) -> bool {
        let space = self.target.inside.as_ref();
        space.is_some_and(|space| space.is_open())
    }
}

fn offer_to_discard(note: &Entity<NoteWindow>, error: String, window: &mut Window, cx: &mut App) {
    let session = note.read(cx).editor.read(cx).session().clone();
    let description = match session.read(cx).state() {
        SaveState::Conflict => t!("editor:conflict.pending"),
        _ => error.into(),
    };
    let dialog = ConfirmDialog {
        title: t!("windows.closeFailed"),
        description,
        confirm: t!("windows.discard"),
        destructive: true,
    };
    dialog.open(window, cx, move |window, cx| {
        session.update(cx, |session, cx| session.discard(cx));
        window.remove_window();
    });
}

pub(super) fn forget(label: SharedString, cx: &App) {
    if let Err(error) = forget_external_markdown_window(core(cx), &label) {
        tracing::error!(%error, "a closed note window is still registered");
    }
}

impl Focusable for NoteWindow {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Render for NoteWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("note-window")
            .debug_selector(|| "note-window".into())
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.colors.bg_canvas)
            .text_color(theme.colors.text_primary)
            .text_size(theme.scale.text.base)
            .child(header(self, cx))
            .child(div().flex_1().min_h_0().child(self.editor.clone()))
            .child(status_bar(self, cx))
    }
}
