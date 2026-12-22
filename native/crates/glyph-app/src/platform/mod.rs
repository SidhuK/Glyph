#[cfg(feature = "desktop")]
mod launch;
mod spelling;
mod window;

#[cfg(feature = "desktop")]
pub use launch::launch;
pub use spelling::{SpellChecker, spell_checker};
pub use window::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options};
