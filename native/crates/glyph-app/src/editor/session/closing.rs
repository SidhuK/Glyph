use std::{
    sync::{Arc, Mutex, PoisonError},
    thread::{JoinHandle, spawn},
};

use gpui::{App, SharedString};

use super::{
    merge::merge,
    save::{Written, write},
};
use crate::editor::host::{HostResult, SharedHost, StoredText};

type Writing = Arc<Mutex<Option<JoinHandle<()>>>>;

static PENDING: Mutex<Vec<(SharedString, Writing)>> = Mutex::new(Vec::new());

#[derive(Clone)]
pub struct LastEdits {
    pub text: String,
    pub saved: StoredText,
    pub writing: Option<String>,
}

impl LastEdits {
    pub fn over(&self, found: StoredText) -> (String, StoredText) {
        if self.writing.as_ref() == Some(&found.text) {
            return (self.text.clone(), found);
        }
        match merge(&self.saved.text, &self.text, &found.text) {
            Some(merged) => (merged, found),
            None => (self.text.clone(), self.saved.clone()),
        }
    }
}

static HELD: Mutex<Vec<(SharedHost, LastEdits)>> = Mutex::new(Vec::new());
static RETRYING: Mutex<()> = Mutex::new(());

fn is_running(writing: &Writing) -> bool {
    writing.try_lock().map_or(true, |handle| {
        handle.as_ref().is_some_and(|handle| !handle.is_finished())
    })
}

fn join(wanted: impl Fn(&SharedString) -> bool) {
    let pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    let awaited = pending.iter().filter(|(id, _)| wanted(id)).cloned();
    let awaited: Vec<_> = awaited.collect();
    drop(pending);
    for (note, writing) in awaited {
        let mut handle = writing.lock().unwrap_or_else(PoisonError::into_inner);
        if handle.take().is_some_and(|handle| handle.join().is_err()) {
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
    let written = write(host, text.clone(), saved.version)?;
    let Written::Conflict(found) = written else {
        return Ok(written);
    };
    if writing.as_ref() == Some(&found.text) {
        return write(host, text.clone(), found.version);
    }
    match merge(&saved.text, text, &found.text) {
        Some(merged) => write(host, merged, found.version),
        None => Ok(Written::Conflict(found)),
    }
}

fn is_kept(host: &SharedHost, edits: &LastEdits) -> bool {
    let id = host.id();
    let refused = match write_or_merge(host, edits) {
        Ok(Written::Saved(_)) => return true,
        Ok(Written::Conflict(_)) => "the note changed on disk".to_owned(),
        Err(error) => error,
    };
    match host.keep_copy(&edits.text) {
        Ok(copy) => {
            tracing::warn!(note = %id, %copy, %refused, "kept the last edits in a copy");
            true
        }
        Err(error) => {
            tracing::error!(note = %id, %refused, %error, "the last edits are only in memory");
            false
        }
    }
}

pub fn write_last_edits(host: &SharedHost, edits: LastEdits) {
    if !is_kept(host, &edits) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        held.push((host.clone(), edits));
    }
}

pub fn write_in_background(host: SharedHost, edits: LastEdits) {
    let id = host.id();
    let handle = spawn(move || write_last_edits(&host, edits));
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|(_, writing)| is_running(writing));
    pending.push((id, Arc::new(Mutex::new(Some(handle)))));
}

pub fn edits_left_by(id: &SharedString) -> Option<LastEdits> {
    join(|pending| pending == id);
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let left = held.iter().rev().find(|(host, _)| host.id() == *id);
    left.map(|(_, edits)| edits.clone())
}

pub fn let_go(id: &SharedString, edits: &LastEdits) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    held.retain(|(host, kept)| host.id() != *id || kept.text != edits.text);
}

pub fn init(cx: &mut App) {
    cx.on_app_quit(|_| {
        finish();
        async {}
    })
    .detach();
}

pub fn finish() {
    finish_notes(|_| true);
}

pub fn finish_note(id: &SharedString) {
    finish_notes(|note| note == id);
}

fn finish_notes(wanted: impl Fn(&SharedString) -> bool) {
    join(&wanted);
    let _retrying = RETRYING.lock().unwrap_or_else(PoisonError::into_inner);
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for (host, edits) in held {
        if wanted(&host.id()) && is_kept(&host, &edits) {
            let_go(&host.id(), &edits);
        }
    }
}
