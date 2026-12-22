use std::path::{Path, PathBuf};

use gpui::{App, PathPromptOptions, Window};

use super::shell_in;
use crate::ui::report_error;

pub fn open_space(path: &Path, window: &mut Window, cx: &mut App) {
    match shell_in(window, cx) {
        Some(shell) => shell.update(cx, |shell, cx| shell.open_space(path, window, cx)),
        None => super::open_main_window(Some(PathBuf::from(path)), cx),
    }
}

pub fn choose_space(window: &mut Window, cx: &mut App) {
    let shell = shell_in(window, cx);
    let choice = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    if let Some(shell) = &shell {
        shell.update(cx, |shell, cx| shell.set_opening(true, cx));
    }
    window
        .spawn(cx, async move |cx| {
            let choice = choice.await;
            let shown = cx.update(|window, cx| {
                if let Some(shell) = shell {
                    shell.update(cx, |shell, cx| shell.set_opening(false, cx));
                }
                match choice {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            open_space(path, window, cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(error)) => report_error("Could not open the folder", &error, window, cx),
                    Err(error) => report_error("Could not open the folder", &error, window, cx),
                }
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "the window closed while choosing a folder");
            }
        })
        .detach();
}
