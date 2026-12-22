mod edits;
mod file;
mod host;
mod keys;
mod languages;
mod mode;
mod note;
mod options;
mod present;
mod session;
mod settings;
mod space;
mod text;
mod widgets;

use gpui::App;

use crate::shell::ShellSettings;

pub use file::open_note;
pub use host::{
    CoreHost, DiskHost, DocumentHost, HostEvent, HostEvents, SharedHost, StoredText, Version,
    WriteOutcome,
};
pub use mode::EditorMode;
pub use note::{EditorOptions, NoteEditor, NoteEvent, Surface};
pub use options::{EditorSettings, FocusMode, WidthMode};
pub use session::{NoteSession, SaveState, SessionEvent};
pub use settings::ActiveSettings;
pub use space::NoteSpace;

pub fn init(cx: &mut App) {
    keys::init(cx);
    file::init(cx);
    file::follow_settings(cx);
    cx.observe_global::<ShellSettings>(file::follow_settings)
        .detach();
}
