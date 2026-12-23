use std::path::{Path, PathBuf};

use glyph_core::{
    Core,
    api::AppSettings,
    rel_path::{is_markdown_path, is_workspace_document_path},
    workspace::{
        TabId,
        links::{LinkPlace, LinkedFile},
    },
};
use gpui::{App, AppContext as _, Entity, SharedString, Task, Window};

use super::{
    AppearanceHost, Location, Navigation, PageJump, ShellLayout, SpaceChanges, show_space_error,
};
use crate::{
    app::{self, Saves},
    files::Files,
    git::GitSync,
    sidebar::SidebarState,
    tags::Tags,
};

#[derive(Clone)]
pub struct SpaceAccess {
    pub core: Core,
    pub window: SharedString,
    pub space: SharedString,
}

impl SpaceAccess {
    pub fn run<T: Send + 'static>(
        &self,
        cx: &App,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
    ) -> Task<T> {
        let (core, window) = (self.core.clone(), self.window.clone());
        cx.background_spawn(async move { work(&core, &window) })
    }
}

#[derive(Clone)]
pub struct ShellContext {
    pub core: Core,
    pub window: SharedString,
    pub space: SharedString,
    pub pane: Option<SharedString>,
    pub navigation: Entity<Navigation>,
    pub layout: Entity<ShellLayout>,
    pub sidebar: Entity<SidebarState>,
    pub files: Entity<Files>,
    pub tags: Entity<Tags>,
    pub appearance: Entity<AppearanceHost>,
    pub changes: Entity<SpaceChanges>,
    pub saves: Saves,
    pub git: Entity<GitSync>,
}

impl ShellContext {
    pub fn open(&self, location: Location, cx: &mut App) {
        if let Location::File(path) = &location {
            if !is_workspace_document_path(path) {
                return self.open_externally(path, cx);
            }
            self.files
                .update(cx, |files, cx| files.follow_opened(path, cx));
        }
        self.navigation
            .update(cx, |navigation, cx| navigation.open(location, cx));
    }

    pub fn open_file(&self, path: impl Into<SharedString>, cx: &mut App) {
        self.open(Location::File(path.into()), cx);
    }

    pub fn peek_or_open(&self, path: impl Into<SharedString>, cx: &mut App) {
        let path = path.into();
        if !self.settings(cx).ui.note_side_peek || !is_markdown_path(&path) {
            return self.open_file(path, cx);
        }
        self.navigation
            .update(cx, |navigation, cx| navigation.peek(Some(path), cx));
    }

    pub fn open_linked(&self, file: &LinkedFile, cx: &mut App) {
        if let Some(LinkPlace::PdfPage(page)) = file.place {
            let jump = PageJump {
                path: file.path.clone().into(),
                page,
            };
            return self
                .navigation
                .update(cx, |navigation, cx| navigation.request_page(jump, cx));
        }
        match file.is_new {
            true => self.open_file(file.path.clone(), cx),
            false => self.peek_or_open(file.path.clone(), cx),
        }
    }

    pub fn open_in_new_tab(&self, path: impl Into<SharedString>, cx: &mut App) {
        let path = path.into();
        if !is_workspace_document_path(&path) {
            return self.open_file(path, cx);
        }
        self.navigation.update(cx, |navigation, cx| {
            navigation.open_in_new_tab(Location::File(path), cx);
        });
    }

    pub fn close_tab(&self, id: TabId, window: &mut Window, cx: &mut App) {
        let navigation = self.navigation.read(cx);
        let path = navigation
            .tabs()
            .tab(id)
            .and_then(|tab| tab.content.file_path());
        let is_dirty = path.is_some_and(|path| navigation.tabs().is_dirty(path));
        let close = move |context: &Self, cx: &mut App| {
            context.navigation.update(cx, |navigation, cx| {
                navigation.change(cx, |tabs| tabs.close(id));
            });
        };
        if !is_dirty {
            return close(self, cx);
        }
        let saved = self.saves.flush(cx);
        self.finish(
            saved,
            window,
            cx,
            move |context, saved, window, cx| match saved {
                Ok(()) => close(context, cx),
                Err(error) => show_space_error(error, window, cx),
            },
        );
    }

    pub fn open_externally(&self, path: &str, cx: &App) {
        cx.open_with_system(&self.absolute(path));
        self.remember_recent(path, cx);
    }

    pub(super) fn remember_recent(&self, path: &str, cx: &App) {
        let (path, space) = (path.to_owned(), self.space.clone());
        let saved = self.run(cx, move |core, _| {
            glyph_core::api::recent_file_add(core, &path, &space)
        });
        let files = self.files.downgrade();
        cx.spawn(async move |cx| {
            if let Err(error) = saved.await {
                tracing::error!(%error, "could not update the recent files");
            }
            if let Err(error) = files.update(cx, |_, cx| cx.notify()) {
                tracing::debug!(%error, "the space closed before its recent files were saved");
            }
        })
        .detach();
    }

    pub fn absolute(&self, path: &str) -> PathBuf {
        Path::new(self.space.as_ref()).join(path)
    }

    pub fn settings<'a>(&self, cx: &'a App) -> &'a AppSettings {
        app::settings(cx)
    }

    pub fn access(&self) -> SpaceAccess {
        SpaceAccess {
            core: self.core.clone(),
            window: self.window.clone(),
            space: self.space.clone(),
        }
    }

    pub fn run<T: Send + 'static>(
        &self,
        cx: &App,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
    ) -> Task<T> {
        self.access().run(cx, work)
    }

    pub fn finish<T: 'static>(
        &self,
        task: Task<T>,
        window: &mut Window,
        cx: &mut App,
        done: impl FnOnce(&Self, T, &mut Window, &mut App) + 'static,
    ) {
        let context = self.clone();
        window
            .spawn(cx, async move |cx| {
                let result = task.await;
                let shown = cx.update(|window, cx| done(&context, result, window, cx));
                if let Err(error) = shown {
                    tracing::warn!(%error, "the window closed before its work finished");
                }
            })
            .detach();
    }

    pub fn act<T: Send + 'static>(
        &self,
        window: &mut Window,
        cx: &mut App,
        work: impl FnOnce(&Core, &str) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&Self, T, &mut Window, &mut App) + 'static,
    ) {
        let task = self.run(cx, work);
        self.finish(
            task,
            window,
            cx,
            |context, result, window, cx| match result {
                Ok(result) => done(context, result, window, cx),
                Err(error) => show_space_error(error, window, cx),
            },
        );
    }

    pub fn act_after_saving<T: Send + 'static>(
        &self,
        window: &mut Window,
        cx: &mut App,
        work: impl FnOnce(&Core, &str) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&Self, T, &mut Window, &mut App) + 'static,
    ) {
        let saved = self.saves.flush(cx);
        self.finish(
            saved,
            window,
            cx,
            |context, saved, window, cx| match saved {
                Ok(()) => context.act(window, cx, work, done),
                Err(error) => show_space_error(error, window, cx),
            },
        );
    }
}
