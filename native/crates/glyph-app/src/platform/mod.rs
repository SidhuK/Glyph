#[cfg(feature = "desktop")]
mod launch;
mod window;

#[cfg(feature = "desktop")]
pub use launch::launch;
pub use window::{MAIN_WINDOW_MIN, MAIN_WINDOW_SIZE, window_options};
