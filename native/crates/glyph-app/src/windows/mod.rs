mod backdrop;
mod closing;
mod links;
mod main_window;
mod note_window;
mod open;
mod opened;
mod quick_note;
mod quick_search;
mod shortcuts;
#[cfg(test)]
mod tests;

use gpui::App;

pub use backdrop::{follow_backdrop, window_backdrop};
pub use closing::close_window;
pub use main_window::{in_main_window, main_window, search_in_main, show_main_window};
pub use open::{
    OpeningWindow, WindowRole, accepts_every_command, change_role, hide, is_hidden,
    on_close_refused, open_window, reveal, reveal_later,
};
pub use opened::{follow_request, start};
pub use shortcuts::{follow_shortcuts, refusal_text, shortcut_refusal};

pub fn init(cx: &mut App) {
    open::init(cx);
    links::init(cx);
    note_window::init(cx);
    quick_note::init(cx);
    quick_search::init(cx);
    shortcuts::init(cx);
}
