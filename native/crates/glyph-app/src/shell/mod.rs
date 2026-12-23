mod appearance;
mod bloom;
mod changes;
mod chrome;
mod columns;
mod commands;
mod context;
mod empty_state;
mod indexing;
mod indexing_notice;
mod layout;
mod layout_store;
mod list_header;
mod main_area;
mod navigation;
mod open_shells;
mod open_space;
mod opening;
mod panes;
mod registry;
mod session;
mod settings;
mod slots;
mod spaces;
#[cfg(test)]
mod spoken;
mod steady;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
pub(crate) mod tests;
mod view;
mod welcome;
mod writer;

use std::path::PathBuf;

use gpui::{App, AppContext as _};

pub use appearance::AppearanceHost;
pub use changes::{SpaceChanges, SpaceEvent};
pub use commands::{context_in, register_for_space, register_for_space_when};
pub use context::{ShellContext, SpaceAccess};
pub use indexing::Indexing;
pub use layout::{LayoutEvent, LayoutSettings, PaneSize, ShellLayout};
pub use list_header::ListHeader;
pub use navigation::{
    DatabaseRequest, LineJump, Location, Navigation, NavigationEvent, PageJump, SearchJump, Section,
};
pub use open_shells::{main_context, main_shell, open_space_paths, shell_in};
pub use opening::open_outside;
pub use panes::FolderPicker;
pub use registry::{
    NotePreview, Panel, PanelId, has_list, has_panel, has_section, register_ask_ai, register_badge,
    register_calendar_palette, register_file_view, register_header_item, register_list,
    register_note_preview, register_note_window, register_panel, register_section,
    register_section_header, register_side_peek, register_sidebar_calendar, register_sidebar_menu,
    register_sidebar_view,
};
pub(crate) use registry::{
    ask_ai, badge, calendar_palette, note_preview, note_window_opener, sidebar_calendar,
    sidebar_menu, sidebar_view,
};
pub use settings::{EnabledPeriods, ShellSettings};
pub use spaces::{choose_space, open_space, show_space_error};
pub use view::Shell;
pub use writer::Writer;

use crate::{
    app,
    platform::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options},
    windows::{
        OpeningWindow, WindowRole, close_window, follow_backdrop, open_window, window_backdrop,
    },
};

pub fn init(settings: ShellSettings, cx: &mut App) {
    cx.set_global(settings);
    registry::init(cx);
    open_shells::init(cx);
    commands::init(cx);
}

pub fn open_main_window(space: Option<PathBuf>, cx: &mut App) -> OpeningWindow {
    let mut options = window_options(
        crate::commands::APP_NAME,
        (MAIN_WINDOW_SIZE, MAIN_WINDOW_MIN),
        window_backdrop(cx).appearance(),
        cx,
    );
    if let Some((bounds, display)) = app::saved_bounds(cx) {
        options.window_bounds = Some(bounds);
        options.display_id = display;
    }
    open_window(WindowRole::Main, options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            close_window(window, cx);
            false
        });
        follow_backdrop(window, cx);
        let shell = cx.new(|cx| Shell::new(window, cx));
        shell.update(cx, |shell, cx| shell.start(space, window, cx));
        shell
    })
}
