mod controls;
mod draft;
mod footer;
mod frame;
mod header;
mod saving;
#[cfg(test)]
mod tests;
mod tuck;
mod view;

use std::{path::Path, sync::Arc, time::Duration};

use glyph_core::{
    api::{QuickNoteDraft, interface_state_load, space_existing_files},
    note_text::count_words,
    quick_note::quick_note_path,
    rel_path::parent_dir,
};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, SharedString, Subscription, Task, Window,
    WindowBounds,
};

use self::{
    draft::{DraftHost, store_draft, stored_draft},
    frame::{FIRST_SIZE, FRAME_KEY, Frame, SAVE_DELAY, SMALLEST, first_bounds},
    tuck::Tuck,
};
use super::{WindowRole, follow_backdrop, hide, open::reveal, open_window};
use crate::{
    app::{SaveRegistration, core, day, saves_in, settings},
    commands::{Command, register_in_any_window},
    editor::{EditorMode, EditorOptions, NoteEditor, NoteEvent, SessionEvent, Surface},
    platform::{Backdrop, float_window, window_options},
    shell::{ShellContext, main_context, main_shell},
    t,
    tasks::{TaskFields, TaskFieldsEvent},
};

const DRAFT_DELAY: Duration = Duration::from_millis(900);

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
    _changes: Vec<Subscription>,
}

pub(super) fn init(cx: &mut App) {
    register_in_any_window(Command::OpenQuickNote, cx, |_, _| true, |_, cx| show(cx));
}

pub fn show(cx: &mut App) {
    cx.defer(|cx| {
        let opening = open(cx);
        cx.spawn(async move |cx| {
            let Some(window) = opening.await else {
                return;
            };
            let shown = window.update(cx, |root, window, cx| {
                if let Some(note) = note_in(&root, cx) {
                    note.update(cx, |note, cx| note.shown(window, cx));
                }
                reveal(window, cx);
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "the quick note closed while it was shown");
            }
        })
        .detach();
    });
}

fn note_in(root: &gpui::AnyView, cx: &App) -> Option<Entity<QuickNote>> {
    let root = root.clone().downcast::<gpui_base::Root>().ok()?;
    root.read(cx).view().clone().downcast().ok()
}

fn open(cx: &mut App) -> super::OpeningWindow {
    let state = interface_state_load(core(cx)).unwrap_or_else(|error| {
        tracing::error!(%error, "the quick note forgot its place");
        Default::default()
    });
    let saved = state.window_frames.get(FRAME_KEY).copied();
    let (bounds, display) = first_bounds(saved.as_ref(), cx);
    let mut options = window_options(
        "Quick Note",
        (FIRST_SIZE, SMALLEST),
        Backdrop::FloatingCard.appearance(),
        cx,
    );
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    options.display_id = display;
    if let Some(titlebar) = &mut options.titlebar {
        titlebar.traffic_light_position = None;
    }
    open_window(WindowRole::QuickNote, options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            hide(window, cx);
            false
        });
        if let Err(error) = float_window(window) {
            tracing::warn!(%error, "the quick note does not stay above other windows");
        }
        follow_backdrop(window, cx);
        cx.new(|cx| QuickNote::new(Frame::new(saved.as_ref()), window, cx))
    })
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
            cx.subscribe_in(&editor, window, |_, editor, event, window, cx| {
                if let NoteEvent::ModeChanged(_) = event {
                    editor.update(cx, |editor, cx| editor.caret_to_end(window, cx));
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
            _changes: changes,
        };
        note.restore_task(window, cx);
        note
    }

    fn restore_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = stored_draft(core(cx)).unwrap_or_else(|error| {
            tracing::error!(%error, "the last quick note could not be read");
            QuickNoteDraft::default()
        });
        let due = draft.due.as_deref().and_then(|due| due.parse().ok());
        self.fields.update(cx, |fields, cx| {
            let choices = (due, draft.priority);
            fields.fill(draft.task, draft.description, choices, window, cx);
        });
        let changed = cx.observe(&self.fields, |note, _, cx| {
            if !note.fields.read(cx).title_text(cx).is_empty() {
                note.confirmation = None;
            }
            note.store_task_later(cx);
            cx.notify();
        });
        self._changes.push(changed);
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_tucking(cx);
        let shell = main_shell(cx);
        self._shell = shell.map(|shell| cx.observe(&shell, |note, _, cx| note.follow_space(cx)));
        self.follow_space(cx);
        self.retarget(cx);
        self.focus_input(window, cx);
    }

    fn follow_space(&mut self, cx: &mut Context<Self>) {
        let context = main_context(cx);
        let space = context.as_ref().map(|context| context.space.clone());
        if space == self.space {
            return;
        }
        self.space = space;
        self.chosen = None;
        self.exists = None;
        let tags = context.map(|context| context.tags);
        self.fields.update(cx, |fields, _| fields.use_tags(tags));
        self.retarget(cx);
    }

    fn today_path(&self, cx: &App) -> String {
        let folder = &settings(cx).quick_notes.folder;
        quick_note_path(folder, day(cx).read(cx).today())
    }

    fn path(&self, cx: &App) -> String {
        self.chosen.clone().unwrap_or_else(|| self.today_path(cx))
    }

    fn folder(&self, cx: &App) -> String {
        parent_dir(&self.path(cx)).to_owned()
    }

    fn choose(&mut self, path: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = path;
        self.confirmation = None;
        self.retarget(cx);
        self.focus_input(window, cx);
    }

    fn retarget(&mut self, cx: &mut Context<Self>) {
        let (context, path) = (main_context(cx), self.path(cx));
        let host = DraftHost::new(core(cx).clone(), context.as_ref(), &path);
        let session = self.editor.read(cx).session().clone();
        session.update(cx, |session, cx| session.move_to(Arc::new(host), cx));
        self.check_target(context, path, cx);
        cx.notify();
    }

    fn check_target(
        &mut self,
        context: Option<ShellContext>,
        path: String,
        cx: &mut Context<Self>,
    ) {
        let Some(context) = context else {
            return;
        };
        let wanted = path.clone();
        let found = context.run(cx, move |core, window| {
            space_existing_files(core, window, vec![wanted])
        });
        self.checking = Some(cx.spawn(async move |note, cx| {
            let found = found.await;
            note.update(cx, |note, cx| {
                match found {
                    Ok(found) => note.exists = Some((path, !found.is_empty())),
                    Err(error) => tracing::warn!(%error, "the quick note target is unknown"),
                }
                cx.notify();
            })
            .ok();
        }));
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

    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let (words, characters) = (count_words(&text), text.encode_utf16().count());
        if (words, characters) == (self.words, self.characters) {
            return;
        }
        (self.words, self.characters) = (words, characters);
        if characters > 0 {
            self.confirmation = None;
        }
        cx.notify();
    }

    fn text(&self, cx: &App) -> String {
        let text = self.editor.read(cx).session().read(cx).text();
        text.map(|text| text.trim().to_owned())
            .unwrap_or_else(|error| {
                tracing::error!(%error, "the quick note cannot be read");
                String::new()
            })
    }

    fn store_task(&self, cx: &App) -> Task<Result<(), String>> {
        let (core, fields) = (core(cx).clone(), self.fields.read(cx));
        let (due, priority) = fields.choices();
        let (task, description) = (fields.title_text(cx), fields.description_text(cx));
        cx.background_spawn(async move {
            store_draft(&core, |draft| {
                draft.task = task;
                draft.description = description;
                draft.due = due.map(glyph_core::dates::iso_date);
                draft.priority = priority;
            })
        })
    }

    fn store_task_later(&mut self, cx: &mut Context<Self>) {
        self.storing = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(DRAFT_DELAY).await;
            let Ok(stored) = note.update(cx, |note, cx| note.store_task(cx)) else {
                return;
            };
            if let Err(error) = stored.await {
                tracing::error!(%error, "the task draft could not be kept");
            }
        }));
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

    fn is_missing(context: &ShellContext) -> bool {
        !Path::new(context.space.as_ref()).is_dir()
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
