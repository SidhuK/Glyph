use std::{sync::mpsc, thread, time::Duration};

use glyph_core::diagnostics::{contained, rescue_with};

use super::closing::Unwritten;
use crate::editor::host::SharedHost;

const LONGEST_RESCUE: Duration = Duration::from_secs(3);

pub(super) fn unlocked(host: &SharedHost) -> SharedHost {
    host.on_disk().unwrap_or_else(|| host.clone())
}

pub(super) fn attempt(work: impl FnOnce()) {
    if contained(work).is_err() {
        tracing::error!("the unsaved text of a note could not be rescued");
    }
}

pub(super) fn rescue_when_it_happens(unwritten: Unwritten) {
    let (ask, asked) = mpsc::channel::<mpsc::Sender<()>>();
    let standby = thread::Builder::new()
        .name("note rescue".into())
        .spawn(move || {
            for done in asked {
                attempt(|| unwritten.rescue());
                if done.send(()).is_err() {
                    tracing::error!("unsaved text was written later than the app waited for it");
                }
            }
        });
    if let Err(error) = standby {
        return tracing::error!(%error, "unsaved text cannot be rescued after a panic");
    }
    rescue_with(move || {
        let (done, is_done) = mpsc::channel();
        if ask.send(done).is_ok() && is_done.recv_timeout(LONGEST_RESCUE).is_err() {
            tracing::error!("unsaved text could not be written in time");
        }
    });
}
