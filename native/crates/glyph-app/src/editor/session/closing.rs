use std::{
    sync::{Mutex, PoisonError},
    thread::{JoinHandle, spawn},
};

use gpui::SharedString;

use super::save::{Written, write};
use crate::editor::host::{SharedHost, Version};

static PENDING: Mutex<Vec<(SharedString, JoinHandle<()>)>> = Mutex::new(Vec::new());

fn take(wanted: impl Fn(&SharedString) -> bool) -> Vec<JoinHandle<()>> {
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    let (taken, kept) = pending.drain(..).partition(|(id, _)| wanted(id));
    *pending = kept;
    let taken: Vec<(SharedString, JoinHandle<()>)> = taken;
    taken.into_iter().map(|(_, handle)| handle).collect()
}

fn join(handles: Vec<JoinHandle<()>>) {
    for handle in handles {
        if handle.join().is_err() {
            tracing::error!("a note could not be saved while it closed");
        }
    }
}

pub fn write_last_edits(host: &SharedHost, text: String, expected: Version) {
    let id = host.id();
    let refused = match write(host, text.clone(), Some(expected)) {
        Ok(Written::Saved(_)) => return,
        Ok(Written::Conflict(_)) => "the note changed on disk".to_owned(),
        Err(error) => error,
    };
    match host.keep_copy(&text) {
        Ok(copy) => tracing::warn!(note = %id, %copy, %refused, "kept the last edits in a copy"),
        Err(error) => tracing::error!(note = %id, %refused, %error, "the last edits are lost"),
    }
}

pub fn write_in_background(host: SharedHost, text: String, expected: Version) {
    let id = host.id();
    let handle = spawn(move || write_last_edits(&host, text, expected));
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|(_, handle)| !handle.is_finished());
    pending.push((id, handle));
}

pub fn wait_for(id: &SharedString) {
    join(take(|pending| pending == id));
}

pub fn finish() {
    join(take(|_| true));
}
