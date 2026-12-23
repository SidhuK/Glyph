use std::time::Duration;

use glyph_core::{
    api::SpaceChange,
    note_text::count_words,
    space_changes::{PathChange, SpaceRefresh},
    windows::MAIN_WINDOW_LABEL,
    workspace::links::LinkedFile,
};
use gpui::{AppContext as _, Context, Entity, Window};

use super::{NoteTarget, NoteWindow, view::forget};
use crate::{
    app::core,
    editor::{NoteEditor, NoteEvent, SessionEvent},
    shell::context_in,
    t,
    ui::report_error,
    windows::{WindowRole, change_role, in_main_window, search_in_main},
};

const SAVED_SHOWN_FOR: Duration = Duration::from_millis(1400);
const COUNT_DELAY: Duration = Duration::from_millis(200);

impl NoteWindow {
    pub(super) fn follow_session(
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

    pub(super) fn count_later(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn follow_note(
        &mut self,
        _: &Entity<NoteEditor>,
        event: &NoteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            NoteEvent::OpenNote(file) => self.show_in_main(file.clone(), window, cx),
            NoteEvent::ModeChanged(_) => {
                let view = self.editor.read(cx).view().cloned();
                self._view = view.map(|view| cx.observe(&view, |note, _, cx| note.count_later(cx)));
                self.count_later(cx);
            }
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
                Ok(()) => {
                    let file = LinkedFile {
                        path,
                        place: None,
                        is_new: false,
                    };
                    note.show_in_main(file, window, cx);
                }
                Err(error) => report_error(t!("editor:note.saveFailed"), &error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn show_in_main(
        &self,
        file: LinkedFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_inside() {
            let error = t!("windows.spaceClosed");
            return report_error(t!("windows.openFailed"), &error, window, cx);
        }
        in_main_window(cx, move |window, cx| {
            if let Some(context) = context_in(window, cx) {
                match file.place {
                    Some(_) => context.open_linked(&file, cx),
                    None => context.open_file(file.path, cx),
                }
            }
        });
    }

    pub(super) fn follow_change(
        &mut self,
        change: &SpaceChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(super) fn move_to(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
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
