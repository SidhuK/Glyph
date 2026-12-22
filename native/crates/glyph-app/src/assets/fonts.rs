use std::borrow::Cow;

use anyhow::Result;
use gpui::App;

use super::source::embedded_in;

pub fn bundled_fonts() -> impl Iterator<Item = &'static [u8]> {
    embedded_in("fonts/")
        .filter(|(path, _)| path.ends_with(".ttf"))
        .map(|(_, bytes)| bytes)
}

pub fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system()
        .add_fonts(bundled_fonts().map(Cow::Borrowed).collect())
}
