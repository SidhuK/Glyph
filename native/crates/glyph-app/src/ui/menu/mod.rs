#[cfg(not(target_os = "macos"))]
mod context;
mod dropdown;
mod item;
#[cfg(target_os = "macos")]
mod native;
pub(crate) mod row;
mod typed;
mod view;

use gpui::{App, Pixels, Point, Window};

#[cfg(not(target_os = "macos"))]
pub use context::ContextMenuHost;
pub use dropdown::DropdownMenu;
pub use item::{Menu, MenuEntry, MenuItem};
pub use row::{menu_row_frame, menu_separator, menu_trailing};

#[cfg(target_os = "macos")]
pub(super) fn init(cx: &mut App) {
    native::init(cx);
}

#[cfg(target_os = "macos")]
pub fn show_context_menu(menu: Menu, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    native::show(menu, position, window, cx);
}

#[cfg(not(target_os = "macos"))]
pub(super) fn init(_: &mut App) {}

#[cfg(not(target_os = "macos"))]
pub fn show_context_menu(menu: Menu, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    match super::layer::UiLayer::context_menu(window, cx) {
        Some(host) => host.update(cx, |host, cx| host.show(menu, position, window, cx)),
        None => tracing::error!("context menus need a window with the ui layer"),
    }
}
