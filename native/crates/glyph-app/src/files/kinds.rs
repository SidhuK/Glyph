use glyph_core::{api::FsEntry, file_tree::kinds::FileKind};
use gpui::Hsla;

use crate::{assets::IconName, theme::Theme};

pub fn kind_label(entry: &FsEntry) -> String {
    if entry.is_markdown {
        return "markdown".into();
    }
    FileKind::of(&entry.rel_path).label(&entry.rel_path)
}

pub fn file_glyph(path: &str, theme: &Theme) -> (IconName, Option<Hsla>) {
    let colors = &theme.colors;
    let (icon, color) = match FileKind::of(path) {
        FileKind::Markdown => return (IconName::NoteIcon, None),
        FileKind::Canvas => return (IconName::BrushIcon, None),
        FileKind::Image => (IconName::FileImage, colors.color_green_500),
        FileKind::Video => (IconName::Film, colors.palette_purple),
        FileKind::Audio => (IconName::Music, colors.color_yellow_500),
        FileKind::Archive => (IconName::Archive, colors.color_yellow_500),
        FileKind::Code => (IconName::FileCode, colors.color_yellow_500),
        FileKind::Json | FileKind::Config => (IconName::DocumentCodeIcon, colors.text_tertiary),
        FileKind::Csv => (IconName::Csv01Icon, colors.color_green_500),
        FileKind::Spreadsheet => (IconName::Xls01Icon, colors.color_green_500),
        FileKind::Presentation => (IconName::Ppt01Icon, colors.palette_purple),
        FileKind::Html => (IconName::HtmlFile01Icon, colors.color_yellow_500),
        FileKind::Styles => (IconName::CssFile01Icon, colors.color_yellow_500),
        FileKind::Xml => (IconName::Xml01Icon, colors.text_tertiary),
        FileKind::Database => (IconName::Database, colors.text_accent),
        FileKind::Executable => (IconName::Cpu, colors.palette_purple),
        FileKind::Design => (IconName::Palette, colors.palette_purple),
        FileKind::Security => (IconName::Hash, colors.text_error),
        FileKind::Text => (IconName::Txt01Icon, colors.text_secondary),
        FileKind::Pdf => (IconName::Pdf01Icon, colors.text_error),
        FileKind::Document => (IconName::Doc01Icon, colors.color_blue_500),
        FileKind::Other => (IconName::File, colors.text_tertiary),
    };
    (icon, Some(color))
}
