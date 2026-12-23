pub(super) mod closing;
mod crash;
mod draft;
mod events;
mod front;
mod last_edits;
mod load;
mod merge;
mod opening;
mod outcome;
mod rescue;
mod save;
mod settle;
#[cfg(test)]
mod tests;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use futures::future::Shared;
use gpui::{Context, EventEmitter, Task};
use markraft_core::{Node, Transaction};

use self::{closing::Unwritten, draft::Draft, outcome::Outcome};
use super::{
    EditorMode,
    host::{SharedHost, StoredText, Version},
    text::{Buffer, FrontMatter},
};

pub use events::{SaveState, SessionEvent};
pub use opening::{OpenAs, is_large};

pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(900);
const AUTOSAVE_LIMIT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(5);
const RETRY_LIMIT: Duration = Duration::from_secs(120);
const EXTERNAL_RELOAD_DELAY: Duration = Duration::from_millis(180);

pub struct NoteSession {
    host: SharedHost,
    mode: EditorMode,
    raw_when_large: bool,
    saved: Arc<StoredText>,
    writing: Option<Arc<str>>,
    outcome: Outcome,
    front: FrontMatter,
    buffer: Option<Buffer>,
    doc: Option<Node>,
    state: SaveState,
    changed_since_save: bool,
    revision: usize,
    is_gone: bool,
    is_given_up: bool,
    missed_change: bool,
    failures: u32,
    is_asked: bool,
    autosave: Option<Task<()>>,
    save_by: Option<Instant>,
    saving: Option<Shared<Task<()>>>,
    loading: Option<Task<()>>,
    reloading: Option<Task<()>>,
    listening: Option<Task<()>>,
    draft: Arc<Draft>,
    unwritten: Unwritten,
}

impl EventEmitter<SessionEvent> for NoteSession {}

impl NoteSession {
    pub fn new(host: SharedHost, open_as: impl Into<OpenAs>, cx: &mut Context<Self>) -> Self {
        let open_as = open_as.into();
        let unwritten = Unwritten::of(cx);
        let mut session = Self {
            mode: open_as.mode,
            raw_when_large: open_as.raw_when_large,
            saved: Arc::new(StoredText {
                text: String::new(),
                version: Version(0),
            }),
            writing: None,
            outcome: Outcome::default(),
            front: FrontMatter::default(),
            buffer: None,
            doc: None,
            state: SaveState::Loading,
            changed_since_save: false,
            revision: 0,
            is_gone: false,
            is_given_up: false,
            missed_change: false,
            failures: 0,
            is_asked: false,
            autosave: None,
            save_by: None,
            saving: None,
            loading: None,
            reloading: None,
            listening: host.events().map(|events| Self::listen(events, cx)),
            host,
            draft: unwritten.new_draft(),
            unwritten,
        };
        session.load(cx);
        cx.on_release(|session, _| session.closed()).detach();
        cx.on_app_quit(|session, _| {
            session.quitting();
            async {}
        })
        .detach();
        session
    }

    pub fn host(&self) -> &SharedHost {
        &self.host
    }

    pub fn move_to(&mut self, host: SharedHost, cx: &mut Context<Self>) {
        self.listening = host.events().map(|events| Self::listen(events, cx));
        self.host = host;
        self.is_gone = false;
        if self.changed_since_save {
            self.schedule_autosave(cx);
        }
        self.keep_draft();
        cx.notify();
    }

    pub fn mode(&self) -> EditorMode {
        self.mode
    }

    pub fn is_large(&self) -> bool {
        self.raw_when_large && self.text().is_ok_and(|text| is_large(&text))
    }

    pub fn state(&self) -> &SaveState {
        &self.state
    }

    pub fn is_dirty(&self) -> bool {
        self.changed_since_save
    }

    pub fn is_loaded(&self) -> bool {
        self.doc.is_some()
    }

    pub fn document(&self) -> Option<&Node> {
        self.doc.as_ref()
    }

    pub fn buffer(&self) -> Option<&Buffer> {
        self.buffer.as_ref()
    }

    pub fn body(&self) -> Result<String, String> {
        match (&self.buffer, &self.doc) {
            (Some(buffer), Some(doc)) => buffer.text(doc),
            _ => Ok(FrontMatter::split(&self.saved.text).1.to_owned()),
        }
    }

    pub fn text(&self) -> Result<String, String> {
        self.body().map(|body| self.front.join(&body))
    }

    pub fn edited(&mut self, doc: Node, cx: &mut Context<Self>) {
        if self.doc.as_ref().is_some_and(|held| held.ptr_eq(&doc)) {
            return;
        }
        self.doc = Some(doc);
        self.touched(cx);
    }

    pub fn accept(&self, transactions: &[Transaction]) -> Result<(), String> {
        match &self.buffer {
            Some(buffer) => buffer.accept(transactions),
            None => Ok(()),
        }
    }

    fn touched(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        self.is_given_up = false;
        self.changed_since_save = true;
        self.notice_finished_save(cx);
        if !matches!(self.state, SaveState::Failed(_)) {
            self.set_state(SaveState::Unsaved, cx);
        }
        self.schedule_autosave(cx);
        self.keep_draft();
    }

    fn set_state(&mut self, state: SaveState, cx: &mut Context<Self>) {
        if self.state != state {
            self.state = state;
            cx.notify();
        }
    }
}
