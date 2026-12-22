mod edits;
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
mod wiring;

use std::{path::Path, sync::Arc};

use gpui::{App, AppContext as _};

use crate::shell::{Location, register_file_view};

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
    register_file_view(
        |path| path.to_ascii_lowercase().ends_with(".md"),
        cx,
        |context, path, window, cx| {
            let host: SharedHost = match wiring::space_for(&context.space, &path, cx) {
                Ok(space) => Arc::new(CoreHost::new(space)),
                Err(error) => {
                    tracing::error!(%error, "the note opened without its space");
                    let file = Path::new(context.space.as_ref()).join(path.as_ref());
                    Arc::new(DiskHost::new(file))
                }
            };
            let editor = cx.new(|cx| NoteEditor::new(host, EditorOptions::default(), window, cx));
            let context = context.clone();
            cx.subscribe(&editor, move |_, event, cx| match event {
                NoteEvent::OpenNote(path) => context.open(Location::File(path.clone()), cx),
                NoteEvent::Search(_) | NoteEvent::ModeChanged(_) | NoteEvent::Saved => {}
            })
            .detach();
            editor
        },
    );
}
