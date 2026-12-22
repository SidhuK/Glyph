mod host;
mod mode;
mod session;
mod text;

use gpui::App;

pub use host::{DiskHost, DocumentHost, HostEvent, SharedHost, StoredText, Version, WriteOutcome};
pub use mode::EditorMode;
pub use session::{NoteSession, SaveState, SessionEvent};

pub fn init(_: &mut App) {}
