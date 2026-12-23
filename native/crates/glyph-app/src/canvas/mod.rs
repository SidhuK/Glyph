#[cfg(any(test, target_os = "macos"))]
mod editor;
mod unavailable;

use glyph_core::rel_path::is_excalidraw_path;
use gpui::{App, AppContext as _};

use crate::shell::register_file_view;

#[cfg(any(test, target_os = "macos"))]
pub fn init(cx: &mut App) {
    register_file_view(is_excalidraw_path, cx, |context, path, window, cx| {
        let context = context.clone();
        cx.new(|cx| editor::CanvasFile::new(context, path, window, cx))
    });
}

#[cfg(not(any(test, target_os = "macos")))]
pub fn init(cx: &mut App) {
    register_file_view(is_excalidraw_path, cx, |_, _, _, cx| {
        cx.new(|cx| unavailable::Unavailable::new(crate::t!("canvas.macOnly"), cx))
    });
}
