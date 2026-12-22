mod attachments;
mod extract;
mod links;
mod media;
mod notes;
mod remote;

use std::{path::PathBuf, sync::Arc};

use glyph_core::{Core, api::settings_load_for_window, settings::AppSettings};
use gpui::{App, AppContext as _, SharedString, Task};

pub use attachments::{Attachment, encoded_address};
pub use extract::Extracted;
pub use links::{Embed, LinkChoice};
pub use media::PictureSource;

#[derive(Clone)]
pub struct NoteSpace {
    core: Core,
    window: SharedString,
    root: Arc<PathBuf>,
    path: SharedString,
}

impl NoteSpace {
    pub fn new(
        core: Core,
        window: impl Into<SharedString>,
        root: PathBuf,
        path: impl Into<SharedString>,
    ) -> Self {
        Self {
            core,
            window: window.into(),
            root: Arc::new(root),
            path: path.into(),
        }
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    pub fn window(&self) -> &str {
        &self.window
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn absolute(&self) -> PathBuf {
        self.root.join(self.path.as_ref())
    }

    pub fn is_open(&self) -> bool {
        let open = self.core.space().root_for_window(&self.window);
        open.is_ok_and(|open| open == *self.root)
    }

    pub fn settings(&self) -> AppSettings {
        settings_load_for_window(&self.core, &self.window)
    }

    pub fn run<T: Send + 'static>(
        &self,
        cx: &App,
        work: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> Task<T> {
        let space = self.clone();
        cx.background_spawn(async move { work(&space) })
    }
}
