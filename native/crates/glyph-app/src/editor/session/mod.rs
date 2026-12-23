pub(super) mod closing;
mod events;
mod load;
mod merge;
mod opening;
mod save;
mod settle;
#[cfg(test)]
mod tests;

use std::time::Duration;

use futures::future::Shared;
use gpui::{Context, EventEmitter, Task};
use markraft_core::{Node, Transaction};

use super::{
    EditorMode,
    host::{SharedHost, StoredText, Version},
    text::{Buffer, FrontMatter},
};

pub use events::{SaveState, SessionEvent};
pub use opening::{OpenAs, is_large};

pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(900);
const EXTERNAL_RELOAD_DELAY: Duration = Duration::from_millis(180);

pub struct NoteSession {
    host: SharedHost,
    mode: EditorMode,
    raw_when_large: bool,
    saved: StoredText,
    front: FrontMatter,
    buffer: Option<Buffer>,
    doc: Option<Node>,
    state: SaveState,
    changed_since_save: bool,
    forced: bool,
    missed_change: bool,
    autosave: Option<Task<()>>,
    saving: Option<Shared<Task<()>>>,
    loading: Option<Task<()>>,
    reloading: Option<Task<()>>,
    listening: Option<Task<()>>,
}

impl EventEmitter<SessionEvent> for NoteSession {}

impl NoteSession {
    pub fn new(host: SharedHost, open_as: impl Into<OpenAs>, cx: &mut Context<Self>) -> Self {
        let open_as = open_as.into();
        let mut session = Self {
            mode: open_as.mode,
            raw_when_large: open_as.raw_when_large,
            saved: StoredText {
                text: String::new(),
                version: Version(0),
            },
            front: FrontMatter::default(),
            buffer: None,
            doc: None,
            state: SaveState::Loading,
            changed_since_save: false,
            forced: false,
            missed_change: false,
            autosave: None,
            saving: None,
            loading: None,
            reloading: None,
            listening: host.events().map(|events| Self::listen(events, cx)),
            host,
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

    pub fn front_matter(&self) -> &FrontMatter {
        &self.front
    }

    pub fn front_block(&self) -> Result<String, String> {
        if self.mode.is_raw() {
            let text = self.text()?;
            return Ok(FrontMatter::split(&text).0.block);
        }
        Ok(self.front.block.clone())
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

    pub fn set_front_matter(&mut self, block: String, cx: &mut Context<Self>) {
        if self.front.block != block {
            self.front.block = block;
            self.touched(cx);
            cx.emit(SessionEvent::FrontMatterChanged);
        }
    }

    pub fn accept(&self, transactions: &[Transaction]) -> Result<(), String> {
        match &self.buffer {
            Some(buffer) => buffer.accept(transactions),
            None => Ok(()),
        }
    }

    fn touched(&mut self, cx: &mut Context<Self>) {
        self.changed_since_save = true;
        self.set_state(SaveState::Unsaved, cx);
        self.schedule_autosave(cx);
    }

    fn set_state(&mut self, state: SaveState, cx: &mut Context<Self>) {
        if self.state != state {
            self.state = state;
            cx.notify();
        }
    }
}
