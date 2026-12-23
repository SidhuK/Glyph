use base64::{Engine as _, prelude::BASE64_STANDARD};
use glyph_core::{io_atomic::write_atomic, rel_path::parent_dir};
use gpui::{App, Window};

use crate::{
    shell::{ShellContext, show_space_error},
    t,
};

pub fn save_export(
    context: &ShellContext,
    canvas: &str,
    name: &str,
    data: String,
    window: &mut Window,
    cx: &mut App,
) {
    let folder = context.absolute(parent_dir(canvas));
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let chosen = cx.prompt_for_new_path(&folder, Some(name));
    let background = cx.background_executor().clone();
    let saved = cx.spawn(async move |_| {
        let chosen = chosen.await.map_err(|error| error.to_string())?;
        let Some(path) = chosen.map_err(|error| error.to_string())? else {
            return Ok(());
        };
        let written = background.spawn(async move {
            let bytes = BASE64_STANDARD
                .decode(data)
                .map_err(|error| error.to_string())?;
            write_atomic(&path, &bytes).map_err(|error| error.to_string())
        });
        written.await
    });
    context.finish(
        saved,
        window,
        cx,
        |_, saved: Result<(), String>, window, cx| {
            if let Err(error) = saved {
                show_space_error(t!("canvas.exportError", message = error), window, cx);
            }
        },
    );
}
