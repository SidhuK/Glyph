use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{self, ThreadId},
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
    is_gone: bool,
    watchers: Vec<UnboundedSender<HostEvent>>,
    test: ThreadId,
}

impl Disk {
    fn hold(&mut self, text: &str) {
        self.text = text.into();
        self.version += 1;
        self.is_gone = false;
    }

    fn tell(&self, event: &HostEvent) {
        if thread::current().id() != self.test {
            return;
        }
        for watcher in &self.watchers {
            let _ = watcher.unbounded_send(event.clone());
        }
    }
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone)]
pub struct MemoryHost {
    id: SharedString,
    held: Arc<Mutex<Disk>>,
}

impl MemoryHost {
    pub fn new(text: &str) -> Self {
        let id = format!("note-{}.md", NEXT_ID.fetch_add(1, Ordering::Relaxed));
        let held = Arc::new(Mutex::new(Disk {
            text: text.into(),
            version: 1,
            writes: Vec::new(),
            copies: Vec::new(),
            failure: None,
            refuses_copies: false,
            is_gone: false,
            watchers: Vec::new(),
            test: thread::current().id(),
        }));
        Self {
            id: id.into(),
            held,
        }
    }

    fn disk(&self) -> MutexGuard<'_, Disk> {
        self.held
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
        self.disk().hold(text);
    }

    pub fn is_missing(&self) -> bool {
        self.disk().is_gone
    }

    pub fn remove(&self) {
        let mut disk = self.disk();
        disk.is_gone = true;
        disk.tell(&HostEvent::Removed);
    }

    pub fn refuse_copies(&self, refuses: bool) {
        self.disk().refuses_copies = refuses;
    }

    pub fn change_outside(&self, text: &str) {
        let mut disk = self.disk();
        disk.hold(text);
        disk.tell(&HostEvent::Changed);
    }
}

impl DocumentHost for MemoryHost {
    fn id(&self) -> SharedString {
        self.id.clone()
    }

    fn read(&self) -> HostResult<StoredText> {
        let disk = self.disk();
        if disk.is_gone {
            return Err("no such file".into());
        }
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
        if expected.is_some_and(|expected| expected.0 != disk.version || disk.is_gone) {
            return Ok(WriteOutcome::Conflict);
        }
        disk.hold(text);
        disk.writes.push(text.into());
        disk.tell(&HostEvent::Changed);
        Ok(WriteOutcome::Saved(Version(disk.version)))
    }

    fn is_gone(&self) -> bool {
        self.disk().is_gone
    }

    fn write_again(&self, text: &str) -> HostResult<WriteOutcome> {
        match self.is_gone() {
            true => self.write(text, None),
            false => Ok(WriteOutcome::Conflict),
        }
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
