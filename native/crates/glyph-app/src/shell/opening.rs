use std::path::PathBuf;

use glyph_core::api::runs_code;
use gpui::{App, AppContext as _};

pub fn open_outside(file: PathBuf, cx: &App) {
    let checked = cx.background_spawn(async move { (runs_code(&file), file) });
    cx.spawn(async move |cx| {
        let (is_code, file) = checked.await;
        cx.update(|cx| match is_code {
            true => cx.reveal_path(&file),
            false => cx.open_with_system(&file),
        });
    })
    .detach();
}
