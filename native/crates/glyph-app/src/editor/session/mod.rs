pub(super) mod closing;
mod events;
mod load;
mod merge;
mod rescue;
mod save;
mod settle;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use futures::future::Shared;
use glyph_core::notes::frontmatter::has_unclosed_frontmatter;
use gpui::{Context, EventEmitter, SharedString, Task};
use markraft_core::{Node, Transaction};

use super::{
    EditorMode,
    host::{SharedHost, StoredText, Version},
    text::{Buffer, FrontMatter},
};
use crate::t;

pub use events::{SaveState, SessionEvent};

pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(900);
const AUTOSAVE_LIMIT: Duration = Duration::from_secs(5);
const EXTERNAL_RELOAD_DELAY: Duration = Duration::from_millis(180);

pub struct NoteSession {
    host: SharedHost,
    mode: EditorMode,
    saved: StoredText,
    writing: Option<String>,
    front: FrontMatter,
    buffer: Option<Buffer>,
    doc: Option<Node>,
    state: SaveState,
    changed_since_save: bool,
    forced: bool,
    is_gone: bool,
    autosave: Option<Task<()>>,
    save_by: Option<Instant>,
    saving: Option<Shared<Task<()>>>,
    loading: Option<Task<()>>,
    reloading: Option<Task<()>>,
    listening: Option<Task<()>>,
}

impl EventEmitter<SessionEvent> for NoteSession {}

impl NoteSession {
    pub fn new(host: SharedHost, mode: EditorMode, cx: &mut Context<Self>) -> Self {
        let mut session = Self {
            mode,
            saved: StoredText {
                text: String::new(),
                version: Version(0),
            },
            writing: None,
            front: FrontMatter::default(),
            buffer: None,
            doc: None,
            state: SaveState::Loading,
            changed_since_save: false,
            forced: false,
            is_gone: false,
            autosave: None,
            save_by: None,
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

    pub fn set_front_matter(
        &mut self,
        block: String,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        if self.front.block == block {
            return Ok(());
        }
        if self.front.is_empty() && has_unclosed_frontmatter(&self.body()?) {
            return Err(t!("editor:properties.unclosed"));
        }
        self.front.block = block;
        self.touched(cx);
        cx.emit(SessionEvent::FrontMatterChanged);
        Ok(())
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
