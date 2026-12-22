mod host;
mod keys;
mod languages;
mod mode;
mod note;
mod options;
mod present;
mod session;
mod text;

use std::{path::Path, sync::Arc};

use gpui::{App, AppContext as _};

use crate::shell::register_file_view;

pub use host::{DiskHost, DocumentHost, HostEvent, SharedHost, StoredText, Version, WriteOutcome};
pub use mode::EditorMode;
pub use note::{ActiveSettings, EditorOptions, NoteEditor, NoteEvent, Surface};
pub use options::{EditorSettings, FocusMode, WidthMode};
pub use session::{NoteSession, SaveState, SessionEvent};

pub fn init(cx: &mut App) {
    keys::init(cx);
    register_file_view(
        |path| path.to_ascii_lowercase().ends_with(".md"),
        cx,
        |context, path, window, cx| {
            let file = Path::new(context.space.as_ref()).join(path.as_ref());
            let host = Arc::new(DiskHost::new(file));
            cx.new(|cx| NoteEditor::new(host, EditorOptions::default(), window, cx))
        },
    );
}
