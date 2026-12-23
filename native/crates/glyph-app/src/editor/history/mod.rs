mod changes;
mod dates;
mod header;
mod inline;
mod load;
mod parts;
mod restore;
#[cfg(test)]
mod tests;
mod timeline;
mod version;

use std::rc::Rc;

use glyph_core::{
    api::GitHistoryCommit, git_sync::presentation::can_show_git_history, note_text::NoteDiff,
};
use gpui::{App, Context, SharedString, Subscription, Task};

use crate::shell::ShellContext;
use restore::Restored;
pub use timeline::HistoryTimeline;
pub use version::VersionView;

#[derive(Clone)]
pub struct OpenVersion {
    pub commit: GitHistoryCommit,
    pub diff: Rc<NoteDiff>,
}

pub struct NoteHistory {
    context: ShellContext,
    path: SharedString,
    versions: Option<Rc<[GitHistoryCommit]>>,
    load_error: Option<SharedString>,
    opened: Option<OpenVersion>,
    opening: Option<String>,
    open_error: Option<SharedString>,
    restored: Option<Restored>,
    loading: Option<Task<()>>,
    reading: Option<Task<()>>,
    writing: Option<Task<()>>,
    _git: Subscription,
}

pub fn can_show_history(context: &ShellContext, cx: &App) -> bool {
    context
        .git
        .read(cx)
        .status()
        .is_some_and(can_show_git_history)
}

impl NoteHistory {
    pub fn new(context: ShellContext, path: SharedString, cx: &mut Context<Self>) -> Self {
        let git = cx.observe(&context.git, |history, _, cx| {
            if history.is_open() && !can_show_history(&history.context, cx) {
                history.close(cx);
            }
        });
        Self {
            context,
            path,
            versions: None,
            load_error: None,
            opened: None,
            opening: None,
            open_error: None,
            restored: None,
            loading: None,
            reading: None,
            writing: None,
            _git: git,
        }
    }

    pub fn opened(&self) -> Option<&OpenVersion> {
        self.opened.as_ref()
    }

    pub fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    fn is_opened(&self, commit: &GitHistoryCommit) -> bool {
        let opened = self.opened.as_ref();
        opened.is_some_and(|opened| opened.commit.hash == commit.hash)
    }

    pub fn moved(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path;
        self.restored = None;
        self.versions = None;
        self.load_error = None;
        self.close(cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.reading = None;
        self.opening = None;
        self.open_error = None;
        self.opened = None;
        cx.notify();
    }
}
