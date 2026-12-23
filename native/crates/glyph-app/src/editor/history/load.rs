use std::rc::Rc;

use glyph_core::{
    api::{GitHistoryCommit, git_history_diff, git_history_list},
    note_text::parse_note_diff,
};
use gpui::Context;

use super::{NoteHistory, OpenVersion};

const LISTED_VERSIONS: u32 = 40;

impl NoteHistory {
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let path = self.path.to_string();
        let listed = self.context.run(cx, |core, window| {
            git_history_list(core, window, path, Some(LISTED_VERSIONS))
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let listed = listed.await;
            let shown = this.update(cx, |history, cx| {
                history.loading = None;
                match listed {
                    Ok(versions) => {
                        history.versions = Some(versions.into());
                        history.load_error = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the versions of a note were not listed");
                        history.load_error = Some(error.into());
                    }
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the note closed before its versions were listed");
            }
        }));
        cx.notify();
    }

    pub(super) fn load_if_missing(&mut self, cx: &mut Context<Self>) {
        if self.versions.is_none() && self.loading.is_none() && self.load_error.is_none() {
            self.load(cx);
        }
    }

    pub fn open(&mut self, commit: GitHistoryCommit, cx: &mut Context<Self>) {
        self.opening = Some(commit.hash.clone());
        self.open_error = None;
        let path = self.path.to_string();
        let read = self.context.run(cx, |core, window| {
            let read = git_history_diff(core, window, path, commit)?;
            Ok::<_, String>((read.commit, parse_note_diff(&read.diff)))
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let shown = this.update(cx, |history, cx| {
                history.opening = None;
                match read {
                    Ok((commit, diff)) => {
                        let diff = Rc::new(diff);
                        history.opened = Some(OpenVersion { commit, diff });
                    }
                    Err(error) => {
                        tracing::warn!(%error, "a version of a note was not opened");
                        history.open_error = Some(error.into());
                    }
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the note closed before its version was read");
            }
        }));
        cx.notify();
    }
}
