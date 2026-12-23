use std::sync::Arc;

use super::{
    merge::merge,
    save::{Written, write},
};
use crate::editor::host::{HostResult, SharedHost, StoredText};

#[derive(Clone)]
pub struct LastEdits {
    pub text: String,
    pub saved: StoredText,
    pub writing: Option<Arc<str>>,
}

pub(super) enum Kept {
    Saved(StoredText),
    Copied,
    Nowhere,
}

impl Kept {
    pub fn is_on_disk(&self) -> bool {
        !matches!(self, Self::Nowhere)
    }
}

impl LastEdits {
    fn is_ours(&self, found: &StoredText) -> bool {
        self.writing.as_deref() == Some(&found.text)
    }

    pub fn over(&self, found: StoredText) -> (String, StoredText) {
        if self.is_ours(&found) {
            return (self.text.clone(), found);
        }
        match merge(&self.saved.text, &self.text, &found.text) {
            Some(merged) => (merged, found),
            None => (self.text.clone(), self.saved.clone()),
        }
    }

    fn write_or_merge(&self, host: &SharedHost) -> HostResult<Written> {
        let Self { text, saved, .. } = self;
        let written = write(host, text.clone(), saved.version)?;
        let Written::Conflict(found) = written else {
            return Ok(written);
        };
        if self.is_ours(&found) {
            return write(host, text.clone(), found.version);
        }
        match merge(&saved.text, text, &found.text) {
            Some(merged) => write(host, merged, found.version),
            None => Ok(Written::Conflict(found)),
        }
    }

    pub(super) fn keep(&self, host: &SharedHost) -> Kept {
        let id = host.id();
        let refused = match self.write_or_merge(host) {
            Ok(Written::Saved(stored)) => return Kept::Saved(stored),
            Ok(Written::Conflict(_)) => "the note changed on disk".to_owned(),
            Err(error) => error,
        };
        match host.keep_copy(&self.text) {
            Ok(copy) => {
                tracing::warn!(note = %id, %copy, %refused, "kept the last edits in a copy");
                Kept::Copied
            }
            Err(error) => {
                tracing::error!(note = %id, %refused, %error, "the last edits are only in memory");
                Kept::Nowhere
            }
        }
    }
}
