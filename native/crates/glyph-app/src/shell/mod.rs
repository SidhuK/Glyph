mod appearance;
mod bloom;
mod changes;
mod chrome;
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
mod panes;
mod plain_note;
mod registry;
mod session;
mod settings;
mod slots;
mod spaces;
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
pub use commands::{register_for_space, register_for_space_when};
pub use context::{ShellContext, SpaceAccess};
pub use indexing::Indexing;
pub use layout::{LayoutEvent, LayoutSettings, PaneSize, ShellLayout};
pub use list_header::ListHeader;
pub use navigation::{
    DatabaseRequest, LineJump, Location, Navigation, NavigationEvent, SearchJump, Section,
};
pub use open_shells::{open_space_paths, shell_in};
pub use plain_note::register_plain_notes;
pub use registry::{
    NotePreview, Panel, PanelId, has_list, has_panel, has_section, register_ask_ai, register_badge,
    register_calendar_palette, register_file_view, register_header_item, register_list,
    register_note_preview, register_note_window, register_panel, register_section,
    register_section_header, register_sidebar_calendar, register_sidebar_menu,
    register_sidebar_view,
};
pub(crate) use registry::{
    ask_ai, badge, calendar_palette, note_preview, note_window_opener, sidebar_calendar,
    sidebar_menu, sidebar_view,
};
pub use settings::{EnabledPeriods, LicenseNotice, ShellSettings};
pub use spaces::{choose_space, open_space, show_space_error};
pub use view::Shell;
pub use writer::Writer;

use crate::{
    app,
    platform::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options},
};

pub fn init(settings: ShellSettings, cx: &mut App) {
    cx.set_global(settings);
    registry::init(cx);
    open_shells::init(cx);
    commands::init(cx);
}

pub fn open_main_window(space: Option<PathBuf>, cx: &mut App) {
    let bounds = (MAIN_WINDOW_SIZE, MAIN_WINDOW_MIN);
    let mut options = window_options(
        crate::commands::APP_NAME,
        bounds,
        app::window_background(cx),
        cx,
    );
    if let Some(saved) = app::saved_bounds(cx) {
        options.window_bounds = Some(saved);
    }
    app::open_window(options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            app::close_window(window, cx);
            false
        });
        let shell = cx.new(|cx| Shell::new(window, cx));
        shell.update(cx, |shell, cx| shell.start(space, window, cx));
        shell
    });
}
