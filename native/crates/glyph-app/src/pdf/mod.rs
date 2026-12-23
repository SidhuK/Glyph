mod engine;
mod file;
mod layout;
mod notes;
mod reader;
mod selection;
#[cfg(test)]
mod tests;

use glyph_core::rel_path::is_pdf_path;
use gpui::{App, AppContext as _};

use self::file::PdfFile;
use crate::shell::register_file_view;

pub fn init(cx: &mut App) {
    reader::init(cx);
    register_file_view(is_pdf_path, cx, |context, path, window, cx| {
        let context = context.clone();
        cx.new(|cx| PdfFile::new(context, path, window, cx))
    });
}
