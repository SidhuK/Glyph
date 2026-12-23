mod actions;
mod bindings;
mod dispatch;
mod manifest;
mod menu_bar;
mod menu_layout;
mod registry;
mod shortcut;

pub use actions::{CloseWindow, Hide, HideOthers, Minimize, OpenSpaceAt, Quit, RunCommand, Zoom};
pub use bindings::{
    EDITABLE_CONTEXTS, EDITOR_CONTEXT, LOCKED_CONTEXT, SPACE_CONTEXT, ShortcutOverrides,
};
pub use dispatch::{DispatchError, dispatch};
pub use manifest::{COMMANDS, Command, CommandCategory, CommandContext, CommandInfo};
pub use menu_bar::{APP_NAME, MenuState, RecentSpace, update_menu_state};
pub use registry::{
    register, register_in_any_window, register_in_view, register_when, set_locked,
    unhandled_commands,
};
pub use shortcut::{Shortcut, normalize_key, shifted_digit};

use std::collections::HashSet;

use gpui::App;

pub fn init(overrides: ShortcutOverrides, cx: &mut App) {
    registry::init(cx);
    actions::init(cx);
    bindings::init(overrides, cx);
    menu_bar::init(cx);
}

pub fn set_shortcuts(overrides: ShortcutOverrides, cx: &mut App) {
    bindings::set(overrides, cx);
    menu_bar::rebuild(cx);
}

pub fn keep_from_windows(commands: HashSet<Command>, cx: &mut App) {
    bindings::keep_from_windows(commands, cx);
}

pub fn shortcut_for(command: Command, cx: &App) -> Option<Shortcut> {
    bindings::shortcut_for(command, cx)
}

pub fn language_changed(cx: &mut App) {
    menu_bar::rebuild(cx);
}
