use std::{path::PathBuf, sync::Arc};

use glyph_core::rel_path::is_markdown_path;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global, IntoElement, Render,
    SharedString, Subscription, WeakEntity, Window, WindowId,
};

use super::{ActiveSettings, CoreHost, EditorOptions, NoteEditor, NoteEvent, NoteSpace};
use crate::{
    app::{self, SaveRegistration},
    shell::{Location, NavigationEvent, ShellContext, register_file_view},
};

#[derive(Default)]
struct OpenNotes(Vec<OpenNote>);

struct OpenNote {
    context: ShellContext,
    window: WindowId,
    file: WeakEntity<NoteFile>,
}

impl OpenNote {
    fn shown(&self, cx: &App) -> Option<Entity<NoteEditor>> {
        let file = self.file.upgrade()?;
        let file = file.read(cx);
        let current = self.context.navigation.read(cx).current()?;
        (current.file() == Some(&file.path)).then(|| file.editor.clone())
    }
}

fn open_notes(cx: &App) -> &[OpenNote] {
    cx.try_global::<OpenNotes>().map_or(&[], |open| &open.0)
}

impl Global for OpenNotes {}

pub struct NoteFile {
    context: ShellContext,
    path: SharedString,
    editor: Entity<NoteEditor>,
    _saves: SaveRegistration,
    _subscriptions: Vec<Subscription>,
}

pub fn init(cx: &mut App) {
    cx.set_global(OpenNotes::default());
    register_file_view(is_markdown_path, cx, |context, path, window, cx| {
        let context = context.clone();
        let note = cx.new(|cx| NoteFile::new(context.clone(), path, window, cx));
        let open = &mut cx.global_mut::<OpenNotes>().0;
        open.retain(|note| note.file.upgrade().is_some());
        open.push(OpenNote {
            context,
            window: window.window_handle().window_id(),
            file: note.downgrade(),
        });
        note
    });
}

pub fn open_note(context: &ShellContext, cx: &App) -> Option<Entity<NoteEditor>> {
    open_notes(cx)
        .iter()
        .filter(|note| note.context.navigation == context.navigation)
        .find_map(|note| note.shown(cx))
}

pub fn note_in_window(window: WindowId, cx: &App) -> Option<Entity<NoteEditor>> {
    open_notes(cx)
        .iter()
        .filter(|note| note.window == window)
        .find_map(|note| note.shown(cx))
}

pub fn is_behind(editor: &Entity<NoteEditor>, cx: &App) -> bool {
    open_notes(cx).iter().any(|note| {
        let owns = |file: Entity<NoteFile>| file.read(cx).editor == *editor;
        note.file.upgrade().is_some_and(owns) && note.shown(cx).as_ref() != Some(editor)
    })
}

fn space_of(context: &ShellContext, path: &SharedString) -> NoteSpace {
    NoteSpace::new(
        context.core.clone(),
        context.window.clone(),
        PathBuf::from(context.space.as_ref()),
        path.clone(),
    )
}

impl NoteFile {
    fn new(
        context: ShellContext,
        path: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let host = Arc::new(CoreHost::new(space_of(&context, &path)));
        let options = EditorOptions {
            mode: ActiveSettings::get(cx).mode,
            ..EditorOptions::default()
        };
        let editor = cx.new(|cx| NoteEditor::new(host, options, window, cx));
        let session = editor.read(cx).session().clone();
        let closing = session.downgrade();
        let saves = context.saves.register(move |cx| {
            closing
                .update(cx, |session, cx| session.flush(cx))
                .unwrap_or_else(|_| gpui::Task::ready(Ok(())))
        });
        let subscriptions = vec![
            cx.subscribe(&editor, |file, _, event, cx| file.follow(event, cx)),
            cx.subscribe(&context.navigation, |file, _, event, cx| {
                if let NavigationEvent::Renamed { from, to } = event
                    && *from == file.path
                {
                    file.renamed(to.clone(), cx);
                }
            }),
            cx.observe(&session, |file, session, cx| {
                let dirty = session.read(cx).is_dirty();
                let path = file.path.clone();
                file.context.navigation.update(cx, |navigation, cx| {
                    navigation.set_dirty(&path, dirty, cx);
                });
            }),
        ];
        Self {
            context,
            path,
            editor,
            _saves: saves,
            _subscriptions: subscriptions,
        }
    }

    fn follow(&mut self, event: &NoteEvent, cx: &mut Context<Self>) {
        if let NoteEvent::OpenNote(path) = event {
            self.context.open(Location::File(path.clone()), cx);
        }
    }

    fn renamed(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path;
        let host = Arc::new(CoreHost::new(space_of(&self.context, &self.path)));
        let session = self.editor.read(cx).session().clone();
        session.update(cx, |session, cx| session.move_to(host, cx));
    }
}

impl Focusable for NoteFile {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Render for NoteFile {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.editor.clone()
    }
}

pub fn follow_settings(cx: &mut App) {
    let stored = app::settings(cx).editor.clone();
    ActiveSettings::follow(&stored, cx);
}
