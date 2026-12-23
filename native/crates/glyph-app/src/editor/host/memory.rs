use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use futures::{
    StreamExt as _,
    channel::mpsc::{UnboundedSender, unbounded},
};
use gpui::SharedString;

use super::{DocumentHost, HostEvent, HostEvents, HostResult, StoredText, Version, WriteOutcome};

struct Disk {
    text: String,
    version: u64,
    writes: Vec<String>,
    copies: Vec<String>,
    failure: Option<String>,
    refuses_copies: bool,
    watchers: Vec<UnboundedSender<HostEvent>>,
}

#[derive(Clone)]
pub struct MemoryHost(Arc<Mutex<Disk>>);

impl MemoryHost {
    pub fn new(text: &str) -> Self {
        Self(Arc::new(Mutex::new(Disk {
            text: text.into(),
            version: 1,
            writes: Vec::new(),
            copies: Vec::new(),
            failure: None,
            refuses_copies: false,
            watchers: Vec::new(),
        })))
    }

    fn disk(&self) -> MutexGuard<'_, Disk> {
        self.0
            .lock()
            .expect("no test panics while holding the disk")
    }

    pub fn text(&self) -> String {
        self.disk().text.clone()
    }

    pub fn writes(&self) -> usize {
        self.disk().writes.len()
    }

    pub fn copies(&self) -> Vec<String> {
        self.disk().copies.clone()
    }

    pub fn fail_with(&self, failure: Option<&str>) {
        self.disk().failure = failure.map(str::to_owned);
    }

    pub fn hold_for(&self, time: Duration) {
        let host = self.clone();
        let (held, is_held) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _disk = host.disk();
            held.send(()).expect("the test is waiting");
            std::thread::sleep(time);
        });
        is_held.recv().expect("the disk is held");
    }

    pub fn change_unseen(&self, text: &str) {
        let mut disk = self.disk();
        disk.text = text.into();
        disk.version += 1;
    }

    pub fn refuse_copies(&self, refuses: bool) {
        self.disk().refuses_copies = refuses;
    }

    pub fn change_outside(&self, text: &str) {
        let mut disk = self.disk();
        disk.text = text.into();
        disk.version += 1;
        for watcher in &disk.watchers {
            let _ = watcher.unbounded_send(HostEvent::Changed);
        }
    }
}

impl DocumentHost for MemoryHost {
    fn id(&self) -> SharedString {
        format!("note-{:p}.md", Arc::as_ptr(&self.0)).into()
    }

    fn read(&self) -> HostResult<StoredText> {
        let disk = self.disk();
        Ok(StoredText {
            text: disk.text.clone(),
            version: Version(disk.version),
        })
    }

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome> {
        let mut disk = self.disk();
        if let Some(failure) = &disk.failure {
            return Err(failure.clone());
        }
        if expected.is_some_and(|expected| expected.0 != disk.version) {
            return Ok(WriteOutcome::Conflict);
        }
        disk.text = text.into();
        disk.version += 1;
        disk.writes.push(text.into());
        Ok(WriteOutcome::Saved(Version(disk.version)))
    }

    fn keep_copy(&self, text: &str) -> HostResult<String> {
        let mut disk = self.disk();
        if disk.refuses_copies {
            return Err("the folder is read-only".into());
        }
        disk.copies.push(text.into());
        Ok("note (unsaved edits).md".into())
    }

    fn events(&self) -> Option<HostEvents> {
        let (sender, receiver) = unbounded();
        self.disk().watchers.push(sender);
        Some(receiver.boxed())
    }
}
