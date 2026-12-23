use std::{
    sync::{Mutex, PoisonError},
    thread::{JoinHandle, spawn},
};

use gpui::{App, SharedString};

use super::{
    merge::merge,
    save::{Written, write},
};
use crate::editor::host::{HostResult, SharedHost, StoredText};

static PENDING: Mutex<Vec<(SharedString, JoinHandle<()>)>> = Mutex::new(Vec::new());

pub struct LastEdits {
    pub text: String,
    pub saved: StoredText,
    pub writing: Option<String>,
}

impl LastEdits {
    pub fn over(self, found: StoredText) -> (String, StoredText) {
        if self.writing.as_ref() == Some(&found.text) {
            return (self.text, found);
        }
        match merge(&self.saved.text, &self.text, &found.text) {
            Some(merged) => (merged, found),
            None => (self.text, self.saved),
        }
    }
}

static HELD: Mutex<Vec<(SharedHost, LastEdits)>> = Mutex::new(Vec::new());

fn join(wanted: impl Fn(&SharedString) -> bool) {
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    let (taken, kept) = pending.drain(..).partition(|(id, _)| wanted(id));
    *pending = kept;
    let taken: Vec<(SharedString, JoinHandle<()>)> = taken;
    for (note, handle) in taken {
        if handle.join().is_err() {
            tracing::error!(%note, "a note could not be saved while it closed");
        }
    }
}

fn write_or_merge(host: &SharedHost, edits: &LastEdits) -> HostResult<Written> {
    let LastEdits {
        text,
        saved,
        writing,
    } = edits;
    let written = write(host, text.clone(), Some(saved.version))?;
    let Written::Conflict(found) = written else {
        return Ok(written);
    };
    if writing.as_ref() == Some(&found.text) {
        return write(host, text.clone(), Some(found.version));
    }
    match merge(&saved.text, text, &found.text) {
        Some(merged) => write(host, merged, Some(found.version)),
        None => Ok(Written::Conflict(found)),
    }
}

pub fn write_last_edits(host: &SharedHost, edits: LastEdits) {
    let id = host.id();
    let refused = match write_or_merge(host, &edits) {
        Ok(Written::Saved(_)) => return,
        Ok(Written::Conflict(_)) => "the note changed on disk".to_owned(),
        Err(error) => error,
    };
    match host.keep_copy(&edits.text) {
        Ok(copy) => tracing::warn!(note = %id, %copy, %refused, "kept the last edits in a copy"),
        Err(error) => {
            tracing::error!(note = %id, %refused, %error, "the last edits are only in memory");
            let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
            held.push((host.clone(), edits));
        }
    }
}

pub fn write_in_background(host: SharedHost, edits: LastEdits) {
    let id = host.id();
    let handle = spawn(move || write_last_edits(&host, edits));
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|(_, handle)| !handle.is_finished());
    pending.push((id, handle));
}

fn take_held(wanted: impl Fn(&SharedString) -> bool) -> Vec<(SharedHost, LastEdits)> {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let (taken, kept) = held.drain(..).partition(|(host, _)| wanted(&host.id()));
    *held = kept;
    taken
}

pub fn edits_left_by(id: &SharedString) -> Option<LastEdits> {
    join(|pending| pending == id);
    take_held(|held| held == id).pop().map(|(_, edits)| edits)
}

pub fn init(cx: &mut App) {
    cx.on_app_quit(|_| {
        finish();
        async {}
    })
    .detach();
}

pub fn finish() {
    join(|_| true);
    for (host, edits) in take_held(|_| true) {
        write_last_edits(&host, edits);
    }
}
