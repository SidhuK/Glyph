mod commands;
mod dialogs;
mod edits;
mod file;
mod find;
mod history;
mod host;
mod info;
mod keys;
mod languages;
mod messages;
mod mode;
mod mode_switch;
mod note;
mod options;
mod popups;
mod present;
pub(crate) mod preview;
mod previews;
mod properties;
mod raw;
mod ribbon;
mod rollover;
mod session;
mod settings;
mod space;
mod suggest;
#[cfg(test)]
mod tests;
mod text;
mod vim;
mod widgets;

use gpui::App;

use crate::shell::ShellSettings;

pub use commands::target as note_in_use;
pub use file::{note_at, open_note};
pub use host::{
    CoreHost, DiskHost, DocumentHost, HostEvent, HostEvents, SharedHost, StoredText, TextHost,
    Version, WriteOutcome, is_read_only,
};
pub use mode::EditorMode;
pub use mode_switch::ModeSwitch;
pub use note::{
    EXAMPLE_ADDRESS, EditorOptions, HoveredLink, NoteEditor, NoteEvent, Paint, Passage,
    PassageEdit, PassageRefusal, Surface,
};
pub use options::{EditorSettings, FocusMode, WidthMode};
pub use present::page_gutter;
pub use preview::{fixed_note, note_preview};
pub use previews::{DiagramPalette, Drawing, draw_diagram, is_drawing};
pub use properties::{PropertiesEvent, PropertiesPanel};
pub use session::{NoteSession, SaveState, SessionEvent};
pub use settings::ActiveSettings;
pub use space::NoteSpace;

pub fn init(cx: &mut App) {
    keys::init(cx);
    find::init(cx);
    commands::init(cx);
    file::init(cx);
    preview::init(cx);
    mode_switch::init(cx);
    info::init(cx);
    session::closing::init(cx);
    file::follow_settings(cx);
    cx.observe_global::<ShellSettings>(file::follow_settings)
        .detach();
}
