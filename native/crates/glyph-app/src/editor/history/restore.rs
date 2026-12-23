use glyph_core::{
    Core,
    api::{GitHistoryCommit, git_history_note_text, space_read_text, space_write_text},
};
use gpui::{Context, SharedString, Window};

use super::NoteHistory;
use crate::{t, ui::Toast};

#[derive(Clone)]
pub(super) struct Restored {
    pub commit: GitHistoryCommit,
    previous_text: String,
    restored_text: String,
}

enum UndoFailure {
    NoteChanged,
    Failed(String),
}

impl From<String> for UndoFailure {
    fn from(error: String) -> Self {
        Self::Failed(error)
    }
}

fn restore_version(
    core: &Core,
    window: &str,
    path: String,
    commit: GitHistoryCommit,
) -> Result<Restored, String> {
    let current = space_read_text(core, window, path.clone())?;
    let restored_text = git_history_note_text(core, window, path.clone(), commit.clone())?;
    let base = Some(current.mtime_ms);
    space_write_text(core, window, path, restored_text.clone(), base)?;
    Ok(Restored {
        commit,
        previous_text: current.text,
        restored_text,
    })
}

fn undo_restore(
    core: &Core,
    window: &str,
    path: String,
    restored: Restored,
) -> Result<(), UndoFailure> {
    let current = space_read_text(core, window, path.clone())?;
    if current.text != restored.restored_text {
        return Err(UndoFailure::NoteChanged);
    }
    let base = Some(current.mtime_ms);
    space_write_text(core, window, path, restored.previous_text, base)?;
    Ok(())
}

impl NoteHistory {
    pub fn is_writing(&self) -> bool {
        self.writing.is_some()
    }

    pub fn restored_commit(&self) -> Option<&GitHistoryCommit> {
        self.restored.as_ref().map(|restored| &restored.commit)
    }

    pub fn restore(
        &mut self,
        commit: GitHistoryCommit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.write(
            move |core, window, path| restore_version(core, window, path, commit),
            |history, restored| {
                history.restored = Some(restored.map_err(SharedString::from)?);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(restored) = self.restored.clone() else {
            return;
        };
        self.write(
            move |core, window, path| undo_restore(core, window, path, restored),
            |history, undone| match undone {
                Ok(()) => {
                    history.restored = None;
                    Ok(())
                }
                Err(UndoFailure::NoteChanged) => Err(t!("editor:infoSidebar.history.undoChanged")),
                Err(UndoFailure::Failed(error)) => Err(error.into()),
            },
            window,
            cx,
        );
    }

    fn write<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Core, &str, String) -> T + Send + 'static,
        written: impl FnOnce(&mut Self, T) -> Result<(), SharedString> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_writing() {
            return;
        }
        let saved = self.context.saves.flush(cx);
        let (context, path) = (self.context.clone(), self.path.to_string());
        self.writing = Some(cx.spawn_in(window, async move |this, cx| {
            let result = match saved.await {
                Ok(()) => {
                    let work = cx.update(|_, cx| {
                        context.run(cx, move |core, window| work(core, window, path))
                    });
                    match work {
                        Ok(work) => Ok(work.await),
                        Err(error) => {
                            tracing::debug!(%error, "the window closed before a version was written");
                            return;
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "unsaved edits kept a version from being restored");
                    Err(t!("editor:infoSidebar.history.restoreUnsaved"))
                }
            };
            let shown = this.update_in(cx, |history, window, cx| {
                history.writing = None;
                let shown = result.and_then(|result| written(history, result));
                if let Err(error) = shown {
                    tracing::error!(%error, "the note was not changed");
                    Toast::error(error).show(window, cx);
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the note closed before its version was written");
            }
        }));
        cx.notify();
    }
}
