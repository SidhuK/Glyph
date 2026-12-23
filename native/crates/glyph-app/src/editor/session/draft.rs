use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use glyph_core::diagnostics::lock_soon;
use markraft_core::Node;

use super::{
    NoteSession,
    crash::unlocked,
    last_edits::{Kept, LastEdits},
};
use crate::editor::{
    host::{SharedHost, StoredText},
    text::{BufferSnapshot, FrontMatter},
};

struct Unsaved {
    host: SharedHost,
    saved: Arc<StoredText>,
    writing: Option<Arc<str>>,
    front: FrontMatter,
    buffer: BufferSnapshot,
    doc: Node,
}

#[derive(Default)]
struct Held {
    unsaved: Option<Unsaved>,
    rescued: Option<Arc<StoredText>>,
    copied: Option<String>,
}

#[derive(Default)]
pub(super) struct Draft(Mutex<Held>);

impl Held {
    fn rescue(&mut self) {
        let Some(unsaved) = &mut self.unsaved else {
            return;
        };
        let body = match unsaved.buffer.text(&unsaved.doc) {
            Ok(body) => body,
            Err(error) => {
                let note = unsaved.host.id();
                return tracing::error!(%note, %error, "unsaved text could not be written");
            }
        };
        let text = unsaved.front.join(&body);
        let is_kept = unsaved.writing.is_none() && text == unsaved.saved.text;
        if is_kept || self.copied.as_ref() == Some(&text) {
            return;
        }
        let edits = LastEdits {
            text,
            saved: StoredText::clone(&unsaved.saved),
            writing: unsaved.writing.clone(),
        };
        match edits.keep(&unlocked(&unsaved.host)) {
            Kept::Saved(stored) => {
                let version = match stored.text == edits.text {
                    true => stored.version,
                    false => edits.saved.version,
                };
                unsaved.saved = Arc::new(StoredText {
                    text: edits.text,
                    version,
                });
                unsaved.writing = None;
                self.rescued = Some(unsaved.saved.clone());
            }
            Kept::Copied => self.copied = Some(edits.text),
            Kept::Nowhere => {}
        }
    }
}

impl Draft {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn rescue(&self) {
        match lock_soon(&self.0) {
            Some(mut held) => held.rescue(),
            None => tracing::error!("an open note was in use and could not be rescued"),
        }
    }

    pub fn is_rescued(&self) -> bool {
        self.held().rescued.is_some()
    }

    fn take_rescued(&self) -> Option<Arc<StoredText>> {
        self.held().rescued.take()
    }

    pub fn clear(&self) {
        self.keep(None);
    }

    fn keep(&self, mut unsaved: Option<Unsaved>) {
        let mut held = self.held();
        if let (Some(unsaved), Some(rescued)) = (&mut unsaved, &held.rescued) {
            unsaved.saved = rescued.clone();
            unsaved.writing = None;
        }
        let before = std::mem::replace(&mut held.unsaved, unsaved);
        drop(held);
        drop(before);
    }
}

impl NoteSession {
    fn unsaved(&self) -> Option<Unsaved> {
        if !self.changed_since_save && self.saving.is_none() {
            return None;
        }
        Some(Unsaved {
            host: self.host.clone(),
            saved: self.saved.clone(),
            writing: self.writing.clone(),
            front: self.front.clone(),
            buffer: self.buffer.as_ref()?.snapshot(),
            doc: self.doc.clone()?,
        })
    }

    pub(super) fn keep_draft(&self) {
        self.draft.keep(self.unsaved());
    }

    pub(super) fn accept_rescue(&mut self) -> bool {
        let rescued = self.draft.take_rescued();
        let is_rescued = rescued.is_some();
        if let Some(rescued) = rescued {
            self.saved = rescued;
            self.missed_change = true;
        }
        is_rescued
    }

    pub(super) fn forget_rescue(&self) {
        self.draft.take_rescued();
    }
}
