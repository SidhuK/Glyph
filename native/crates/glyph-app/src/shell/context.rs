use std::path::Path;

use glyph_core::{Core, api::AppSettings, rel_path::is_workspace_document_path};
use gpui::{App, AppContext as _, Entity, SharedString, Task};

use super::{Location, Navigation, ShellLayout, SpaceChanges};
use crate::{
    app::{self, Saves},
    sidebar::SidebarState,
};

#[derive(Clone)]
pub struct ShellContext {
    pub core: Core,
    pub window: SharedString,
    pub space: SharedString,
    pub navigation: Entity<Navigation>,
    pub layout: Entity<ShellLayout>,
    pub sidebar: Entity<SidebarState>,
    pub changes: Entity<SpaceChanges>,
    pub saves: Saves,
}

impl ShellContext {
    pub fn open(&self, location: Location, cx: &mut App) {
        if let Location::File(path) = &location
            && !is_workspace_document_path(path)
        {
            return self.open_externally(path, cx);
        }
        self.navigation
            .update(cx, |navigation, cx| navigation.open(location, cx));
    }

    pub fn open_externally(&self, path: &str, cx: &App) {
        cx.open_with_system(&self.absolute(path));
    }

    pub fn absolute(&self, path: &str) -> std::path::PathBuf {
        Path::new(self.space.as_ref()).join(path)
    }

    pub fn settings<'a>(&self, cx: &'a App) -> &'a AppSettings {
        app::settings(cx)
    }

    pub fn run<T: Send + 'static>(
        &self,
        cx: &App,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
    ) -> Task<T> {
        let (core, window) = (self.core.clone(), self.window.clone());
        cx.background_spawn(async move { work(&core, &window) })
    }
}
