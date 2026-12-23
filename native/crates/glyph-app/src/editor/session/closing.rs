use std::{
    sync::{Mutex, PoisonError},
    thread::{JoinHandle, spawn},
};

use gpui::SharedString;

use super::{
    merge::merge,
    save::{Written, write},
};
use crate::editor::host::{HostResult, SharedHost, StoredText};

static PENDING: Mutex<Vec<(SharedString, JoinHandle<()>)>> = Mutex::new(Vec::new());

pub struct LastEdits {
    host: SharedHost,
    pub text: String,
    pub saved: StoredText,
}

impl LastEdits {
    pub fn over(self, found: StoredText) -> (String, StoredText) {
        match merge(&self.saved.text, &self.text, &found.text) {
            Some(merged) => (merged, found),
            None => (self.text, self.saved),
        }
    }
}

static HELD: Mutex<Vec<LastEdits>> = Mutex::new(Vec::new());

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

fn write_or_merge(host: &SharedHost, text: &str, saved: &StoredText) -> HostResult<Written> {
    let written = write(host, text.to_owned(), Some(saved.version))?;
    let Written::Conflict(found) = written else {
        return Ok(written);
    };
    match merge(&saved.text, text, &found.text) {
        Some(merged) => write(host, merged, Some(found.version)),
        None => Ok(Written::Conflict(found)),
    }
}

pub fn write_last_edits(host: &SharedHost, text: String, saved: &StoredText) {
    let id = host.id();
    let refused = match write_or_merge(host, &text, saved) {
        Ok(Written::Saved(_)) => return,
        Ok(Written::Conflict(_)) => "the note changed on disk".to_owned(),
        Err(error) => error,
    };
    match host.keep_copy(&text) {
        Ok(copy) => tracing::warn!(note = %id, %copy, %refused, "kept the last edits in a copy"),
        Err(error) => {
            tracing::error!(note = %id, %refused, %error, "the last edits are only in memory");
            let (host, saved) = (host.clone(), saved.clone());
            let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
            held.push(LastEdits { host, text, saved });
        }
    }
}

pub fn write_in_background(host: SharedHost, text: String, saved: StoredText) {
    let id = host.id();
    let handle = spawn(move || write_last_edits(&host, text, &saved));
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|(_, handle)| !handle.is_finished());
    pending.push((id, handle));
}

fn take_held(wanted: impl Fn(&SharedString) -> bool) -> Vec<LastEdits> {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let (taken, kept) = held.drain(..).partition(|edits| wanted(&edits.host.id()));
    *held = kept;
    taken
}

pub fn edits_left_by(id: &SharedString) -> Option<LastEdits> {
    join(|pending| pending == id);
    take_held(|held| held == id).pop()
}

pub fn finish() {
    join(|_| true);
    for LastEdits { host, text, saved } in take_held(|_| true) {
        write_last_edits(&host, text, &saved);
    }
}
