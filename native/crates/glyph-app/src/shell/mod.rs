mod breadcrumbs;
mod chrome;
mod commands;
mod empty_state;
mod header;
mod layout;
mod list_header;
mod main_area;
mod navigation;
mod registry;
mod settings;
mod slots;
mod spaces;
mod view;
mod welcome;

use std::path::PathBuf;

use gpui::{App, AppContext as _, Entity, SharedString};

pub use chrome::DragsWindow;
pub use layout::{LayoutEvent, LayoutSettings, PaneSize, ShellLayout};
pub use list_header::ListHeader;
pub use navigation::{Location, Navigation, NavigationEvent, Section};
pub(crate) use registry::{badge, sidebar_menu, sidebar_view};
pub use registry::{
    Panel, PanelId, register_badge, register_file_view, register_header_item, register_list,
    register_panel, register_section, register_sidebar_menu,
    register_sidebar_view,
};
pub use settings::{EnabledPeriods, LicenseNotice, ShellSettings};
pub use spaces::{choose_space, open_space};
pub use view::{Shell, shell_in};

use crate::{
    app,
    sidebar::SidebarState,
    platform::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options},
};

#[derive(Clone)]
pub struct ShellContext {
    pub space: SharedString,
    pub navigation: Entity<Navigation>,
    pub layout: Entity<ShellLayout>,
    pub sidebar: Entity<SidebarState>,
}

impl ShellContext {
    pub fn open(&self, location: Location, cx: &mut App) {
        self.navigation
            .update(cx, |navigation, cx| navigation.open(location, cx));
    }
}

pub fn init(settings: ShellSettings, cx: &mut App) {
    cx.set_global(settings);
    registry::init(cx);
    view::init(cx);
    commands::init(cx);
}

pub fn open_main_window(space: Option<PathBuf>, cx: &mut App) {
    let bounds = (MAIN_WINDOW_SIZE, MAIN_WINDOW_MIN);
    let options = window_options(
        crate::commands::APP_NAME,
        bounds,
        app::window_background(cx),
        cx,
    );
    app::open_window(options, cx, move |window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        if let Some(space) = space {
            shell.update(cx, |shell, cx| shell.open_space(&space, window, cx));
        }
        shell
    });
}
