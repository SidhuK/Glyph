use std::borrow::Cow;

use anyhow::Result;
use gpui::App;

use super::source::embedded_in;

pub fn load_fonts(cx: &App) -> Result<()> {
    let fonts = embedded_in("fonts/")
        .filter(|(path, _)| path.ends_with(".ttf"))
        .map(|(_, bytes)| Cow::Borrowed(bytes))
        .collect();
    cx.text_system().add_fonts(fonts)
}
