use std::path::PathBuf;

use anyhow::Result;
use futures::channel::oneshot;
use gpui::{App, PathPromptOptions, SharedString};

type Picked = oneshot::Receiver<Result<Option<Vec<PathBuf>>>>;

pub(super) fn ask_for_folder(prompt: SharedString, cx: &App) -> Picked {
    cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(prompt),
    })
}

pub(super) fn ask_for_file(prompt: SharedString, cx: &App) -> Picked {
    cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(prompt),
    })
}

pub(super) async fn picked_path(picked: Picked) -> Result<Option<PathBuf>, String> {
    match picked.await {
        Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Ok(None),
    }
}

pub(super) async fn new_path(
    chosen: oneshot::Receiver<Result<Option<PathBuf>>>,
) -> Result<Option<PathBuf>, String> {
    match chosen.await {
        Ok(path) => path.map_err(|error| error.to_string()),
        Err(_) => Ok(None),
    }
}

pub(super) fn home_folder() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}
