mod app_icon;
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) mod appkit_window;
mod backdrop;
mod file_picker;
mod global_shortcuts;
#[cfg(feature = "desktop")]
mod launch;
mod native_window;
mod screens;
mod spelling;
mod termination;
mod text_question;
mod window;
#[cfg(all(target_os = "linux", not(test)))]
mod x11_window;

pub use app_icon::show_app_icon;
pub use backdrop::{Backdrop, show_backdrop};
pub use file_picker::{FilePicker, JSON, MARKDOWN, PICTURES, Pick};
pub use global_shortcuts::{OnPress, ShortcutRefusal, SystemShortcuts, system_shortcuts};
#[cfg(feature = "desktop")]
pub use launch::launch;
pub use native_window::{float_window, hide_window, place_window, show_window};
pub use screens::{Screen, global_bounds, screens};
pub use spelling::{SpellChecker, spell_checker};
#[cfg(target_os = "macos")]
pub use termination::ask_before_quitting;
pub use termination::{allow_quitting, finish_quitting};
pub use text_question::{TextAnswer, TextQuestion, ask_for_text};
pub use window::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemRequest {
    Open(Vec<String>),
    Quit,
}
