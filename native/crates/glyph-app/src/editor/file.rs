use std::{path::PathBuf, sync::Arc};

use glyph_core::rel_path::is_markdown_path;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global, IntoElement, Render,
    SharedString, Subscription, WeakEntity, Window, WindowId, div, prelude::*,
};

use super::{
    ActiveSettings, CoreHost, EditorOptions, NoteEditor, NoteEvent, NoteSpace,
    history::{NoteHistory, VersionView},
};
use crate::{
    app::{self, SaveRegistration},
    palette::{PaletteLaunch, open_palette},
    preview::LinkCard,
    shell::{NavigationEvent, PanelId, ShellContext, register_file_view},
};

#[derive(Default)]
struct OpenNotes(Vec<OpenNote>);

struct OpenNote {
    context: ShellContext,
    window: WindowId,
    file: WeakEntity<NoteFile>,
}

impl OpenNote {
    fn current<'a>(&self, cx: &'a App) -> Option<&'a NoteFile> {
        let file = self.file.upgrade()?.read(cx);
        file.is_current(cx).then_some(file)
    }

    fn shown(&self, cx: &App) -> Option<Entity<NoteEditor>> {
        self.current(cx).map(|file| file.editor.clone())
    }

    fn editable(&self, cx: &App) -> Option<Entity<NoteEditor>> {
        let file = self.current(cx)?;
        file.version.is_none().then(|| file.editor.clone())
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
    history: Entity<NoteHistory>,
    version: Option<Entity<VersionView>>,
    card: Entity<LinkCard>,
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

pub fn note_at(
    context: &ShellContext,
    path: &SharedString,
    cx: &App,
) -> Option<Entity<NoteEditor>> {
    open_notes(cx)
        .iter()
        .filter(|note| note.context.navigation == context.navigation)
        .filter_map(|note| note.file.upgrade())
        .find(|file| file.read(cx).path == *path)
        .map(|file| file.read(cx).editor.clone())
}

pub fn note_history(context: &ShellContext, cx: &App) -> Option<Entity<NoteHistory>> {
    open_notes(cx)
        .iter()
        .filter(|note| note.context.navigation == context.navigation)
        .find_map(|note| note.current(cx))
        .map(|file| file.history.clone())
}

pub fn context_in_window(window: WindowId, cx: &App) -> Option<ShellContext> {
    open_notes(cx)
        .iter()
        .find(|note| note.window == window && note.shown(cx).is_some())
        .map(|note| note.context.clone())
}

pub fn note_in_window(window: WindowId, cx: &App) -> Option<Entity<NoteEditor>> {
    open_notes(cx)
        .iter()
        .filter(|note| note.window == window)
        .find_map(|note| note.editable(cx))
}

pub fn is_behind(editor: &Entity<NoteEditor>, cx: &App) -> bool {
    open_notes(cx).iter().any(|note| {
        let owns = |file: Entity<NoteFile>| file.read(cx).editor == *editor;
        note.file.upgrade().is_some_and(owns) && note.editable(cx).as_ref() != Some(editor)
    })
}

pub fn space_of(context: &ShellContext, path: &SharedString) -> NoteSpace {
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
        let history = cx.new(|cx| NoteHistory::new(context.clone(), path.clone(), cx));
        let closing = session.downgrade();
        let saves = context.saves.register(move |cx| {
            closing
                .update(cx, |session, cx| session.flush(cx))
                .unwrap_or_else(|_| gpui::Task::ready(Ok(())))
        });
        let subscriptions = vec![
            cx.subscribe_in(&editor, window, |file, _, event, window, cx| {
                file.follow(event, window, cx);
            }),
            cx.subscribe_in(&context.navigation, window, |file, _, event, window, cx| {
                match event {
                    NavigationEvent::Renamed { from, to } if *from == file.path => {
                        file.renamed(to.clone(), cx);
                    }
                    NavigationEvent::JumpRequested(path) if *path == file.path => {
                        file.jump(window, cx);
                    }
                    NavigationEvent::LineRequested(path) if *path == file.path => {
                        file.go_to_line(window, cx);
                    }
                    _ => {}
                }
                if file.version.is_some() && !file.is_current(cx) {
                    file.history.update(cx, |history, cx| history.close(cx));
                }
            }),
            cx.observe_in(&history, window, |file, _, window, cx| {
                file.show_version(window, cx);
            }),
            cx.observe(&context.layout, |file, layout, cx| {
                let covered = layout.read(cx).panel() == Some(PanelId::NoteInfo);
                file.editor
                    .update(cx, |editor, cx| editor.cover_contents(covered, cx));
            }),
            cx.observe(&session, |file, session, cx| {
                let dirty = session.read(cx).is_dirty();
                let path = file.path.clone();
                file.context.navigation.update(cx, |navigation, cx| {
                    navigation.set_dirty(&path, dirty, cx);
                });
            }),
        ];
        let card = cx.new(|cx| LinkCard::new(context.clone(), cx));
        let mut file = Self {
            card,
            context,
            path,
            editor,
            history,
            version: None,
            _saves: saves,
            _subscriptions: subscriptions,
        };
        file.jump(window, cx);
        file
    }

    fn is_current(&self, cx: &App) -> bool {
        let current = self.context.navigation.read(cx).current();
        current.is_some_and(|current| current.file() == Some(&self.path))
    }

    fn show_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self.history.read(cx).is_open();
        if is_open == self.version.is_some() {
            return;
        }
        let had_focus = self.focus_handle(cx).contains_focused(window, cx);
        self.version = is_open.then(|| {
            let history = self.history.clone();
            cx.new(|cx| VersionView::new(history, window, cx))
        });
        if had_focus {
            window.focus(&self.focus_handle(cx), cx);
        }
        cx.notify();
    }

    fn jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let navigation = &self.context.navigation;
        let jump = navigation.update(cx, |navigation, _| navigation.take_jump(&path));
        if let Some(jump) = jump {
            self.editor
                .update(cx, |editor, cx| editor.jump_to(jump, window, cx));
        }
    }

    fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.read(cx).view().is_none() {
            return;
        }
        let path = self.path.clone();
        let navigation = &self.context.navigation;
        let line = navigation.update(cx, |navigation, _| navigation.take_line(&path));
        if let Some(line) = line {
            self.editor.update(cx, |_, cx| {
                cx.on_next_frame(window, move |editor, window, cx| {
                    editor.go_to_task(line.byte_offset, window, cx);
                });
            });
        }
    }

    fn follow(&mut self, event: &NoteEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.card
            .update(cx, |card, cx| card.follow(event, window, cx));
        match event {
            NoteEvent::OpenNote(file) => self.context.open_linked(file, cx),
            NoteEvent::ModeChanged(_) => self.go_to_line(window, cx),
            NoteEvent::Search(query) => {
                let (context, query) = (Some(self.context.clone()), query.clone());
                window.defer(cx, move |window, cx| {
                    open_palette(context, PaletteLaunch::Search, &query, window, cx);
                });
            }
            _ => {}
        }
    }

    fn renamed(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path.clone();
        self.history
            .update(cx, |history, cx| history.moved(path, cx));
        let host = Arc::new(CoreHost::new(space_of(&self.context, &self.path)));
        let session = self.editor.read(cx).session().clone();
        session.update(cx, |session, cx| session.move_to(host, cx));
    }
}

impl Focusable for NoteFile {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.version {
            Some(version) => version.focus_handle(cx),
            None => self.editor.focus_handle(cx),
        }
    }
}

impl Render for NoteFile {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.version {
            Some(version) => version.clone().into_any_element(),
            None => div()
                .size_full()
                .child(self.editor.clone())
                .child(self.card.clone())
                .into_any_element(),
        }
    }
}

pub fn follow_settings(cx: &mut App) {
    let stored = app::settings(cx).clone();
    ActiveSettings::follow(&stored, cx);
}
