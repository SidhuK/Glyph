mod backlinks;
mod header;
mod mentions;
mod outline;
mod panel;
mod parts;
mod stats;
mod text;

use gpui::{App, AppContext as _};

use super::file::context_in_window;
use crate::{
    assets::IconName,
    commands::{self, Command},
    shell::{Location, Panel, PanelId, register_panel},
    t,
};

pub use panel::InfoPanel;
pub(super) use parts::quiet_line;
pub(super) use text::grouped;

fn has_note(location: Option<&Location>) -> bool {
    let path = location.and_then(Location::file);
    path.is_some_and(|path| glyph_core::rel_path::is_markdown_path(path))
}

pub fn init(cx: &mut App) {
    let panel = Panel {
        id: PanelId::NoteInfo,
        icon: IconName::LayoutAlignRightIcon,
        label: || t!("editor:toolbar.info"),
        command: Some(Command::ToggleNoteInfoSidebar),
        shown_at: |location, _| has_note(location),
        button_at: has_note,
    };
    register_panel(panel, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| InfoPanel::new(context, window, cx))
    });
    commands::register_when(
        Command::ToggleNoteInfoSidebar,
        cx,
        |window, cx| context_in_window(window.window_handle().window_id(), cx).is_some(),
        |window, cx| {
            if let Some(context) = context_in_window(window.window_handle().window_id(), cx) {
                context
                    .layout
                    .update(cx, |layout, cx| layout.toggle_panel(PanelId::NoteInfo, cx));
            }
        },
    );
}
