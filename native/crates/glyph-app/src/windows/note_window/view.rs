use std::time::Duration;

use glyph_core::{
    CoreEvent,
    api::{SpaceChange, forget_external_markdown_window},
    note_text::count_words,
    space_changes::{PathChange, SpaceRefresh},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*,
};

use super::{NoteTarget, header::header, status::status_bar};
use crate::{
    app::{SaveRegistration, core, core_events, saves_in},
    editor::{
        ActiveSettings, EditorOptions, ModeSwitch, NoteEditor, NoteEvent, SaveState, SessionEvent,
        Surface,
    },
    shell::context_in,
    t,
    theme::ActiveTheme as _,
    ui::{ConfirmDialog, report_error},
    windows::{WindowRole, change_role, in_main_window, on_close_refused, search_in_main},
};

const SAVED_SHOWN_FOR: Duration = Duration::from_millis(1400);
const COUNT_DELAY: Duration = Duration::from_millis(200);

pub struct NoteWindow {
    pub(super) target: NoteTarget,
    pub(super) editor: Entity<NoteEditor>,
    pub(super) modes: Entity<ModeSwitch>,
    pub(super) words: usize,
    pub(super) dismissed: Option<String>,
    pub(super) shows_saved: bool,
    pulse: Option<Task<()>>,
    counting: Option<Task<()>>,
    moving: Option<Task<()>>,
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

    fn follow_session(
        &mut self,
        _: Entity<crate::editor::NoteSession>,
        event: &SessionEvent,
        cx: &mut Context<Self>,
    ) {
        self.dismissed = None;
        if !matches!(event, SessionEvent::Saved) {
            return cx.notify();
        }
        self.shows_saved = true;
        self.pulse = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(SAVED_SHOWN_FOR).await;
            note.update(cx, |note, cx| {
                note.shows_saved = false;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn count_later(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.counting = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(COUNT_DELAY).await;
            let text = note.read_with(cx, |note, cx| {
                note.editor.read(cx).session().read(cx).text()
            });
            let Ok(Ok(text)) = text else {
                return;
            };
            let words = cx.background_spawn(async move { count_words(&text) }).await;
            note.update(cx, |note, cx| {
                note.words = words;
                cx.notify();
            })
            .ok();
        }));
    }

    fn follow_note(
        &mut self,
        _: &Entity<NoteEditor>,
        event: &NoteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            NoteEvent::OpenNote(path) => self.show_in_main(path.clone(), window, cx),
            NoteEvent::Search(query) => search_in_main(query.clone(), cx),
            _ => {}
        }
    }

    pub(super) fn open_in_glyph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self
            .target
            .inside
            .as_ref()
            .map(|space| space.path().to_owned())
        else {
            return;
        };
        let session = self.editor.read(cx).session().clone();
        let saved = session.update(cx, |session, cx| session.flush(cx));
        cx.spawn_in(window, async move |note, cx| {
            let saved = saved.await;
            note.update_in(cx, |note, window, cx| match saved {
                Ok(()) => note.show_in_main(path.into(), window, cx),
                Err(error) => report_error(t!("editor:note.saveFailed"), &error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    fn show_in_main(&self, path: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_inside() {
            let error = t!("windows.spaceClosed");
            return report_error(t!("windows.openFailed"), &error, window, cx);
        }
        in_main_window(cx, move |window, cx| {
            if let Some(context) = context_in(window, cx) {
                context.open_file(path, cx);
            }
        });
    }

    fn follow_change(&mut self, change: &SpaceChange, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.target.inside.as_ref().map(|space| space.root()) else {
            return;
        };
        let refresh =
            SpaceRefresh::from_changes(&root.to_string_lossy(), std::slice::from_ref(change));
        let moved = refresh.path_changes.iter().find_map(|change| match change {
            PathChange::Rename {
                from,
                to,
                recursive,
            } => self.target.path_after(from, to, *recursive),
            PathChange::Remove { .. } => None,
        });
        if let Some(path) = moved {
            self.move_to(path, window, cx);
        }
    }

    fn move_to(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let core = core(cx).clone();
        let target = cx
            .background_spawn(async move { NoteTarget::in_space(&core, MAIN_WINDOW_LABEL, path) });
        self.moving = Some(cx.spawn_in(window, async move |note, cx| {
            let target = target.await;
            note.update_in(cx, |note, window, cx| match target {
                Ok(target) => {
                    let session = note.editor.read(cx).session().clone();
                    session.update(cx, |session, cx| session.move_to(target.host(), cx));
                    window.set_window_title(&target.window_title());
                    change_role(window, WindowRole::Note(target.label.clone()), cx);
                    forget(std::mem::replace(&mut note.target, target).label, cx);
                    cx.notify();
                }
                Err(error) => tracing::error!(%error, "a note window did not follow its file"),
            })
            .ok();
        }));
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

fn forget(label: SharedString, cx: &App) {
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
