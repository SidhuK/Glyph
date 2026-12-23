use std::path::PathBuf;

use glyph_core::{
    Core,
    api::{AppSettings, space_relativize_path},
    settings::SettingsScope,
};
use gpui::{AppContext as _, Context, IntoElement, Render, SharedString, Task, Window};

use crate::{
    app::core,
    settings::{
        pane::{Pane, space_scope},
        parts::FolderBox,
        picking::{ask_for_folder, picked_path},
    },
    t,
};

type SaveFolder = fn(&Core, &SettingsScope, Option<String>) -> Result<(), String>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Clearing {
    ToNothing,
    ToDefault,
}

#[derive(Clone, Copy)]
pub(super) struct FolderSetting {
    pub read: fn(&AppSettings) -> Option<String>,
    pub save: SaveFolder,
    pub clearing: Clearing,
    pub clear_hint: &'static str,
}

pub(super) struct FolderField {
    pane: Pane,
    setting: FolderSetting,
    error: Option<SharedString>,
    running: Option<Task<()>>,
}

fn folder_in_space(core: &Core, window: &str, path: PathBuf) -> Result<String, String> {
    space_scope(core, window)?;
    space_relativize_path(core, window, path.to_string_lossy().into_owned())
        .map_err(|_| t!("settings.general:space.folderOutside").to_string())
}

impl FolderField {
    pub fn new(pane: Pane, setting: FolderSetting) -> Self {
        Self {
            pane,
            setting,
            error: None,
            running: None,
        }
    }

    pub fn fail(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    fn follow(
        &mut self,
        work: impl Future<Output = Result<(), String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        self.running = Some(cx.spawn(async move |field, cx| {
            let error = work.await.err().map(SharedString::from);
            let shown = field.update(cx, |field, cx| {
                field.running = None;
                field.fail(error, cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed while a folder was saved");
            }
        }));
        cx.notify();
    }

    fn browse(&mut self, cx: &mut Context<Self>) {
        let picked = ask_for_folder(t!("settings.general:newNotes.browse"), cx);
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let (background, save) = (cx.background_executor().clone(), self.setting.save);
        let work = async move {
            let Some(path) = picked_path(picked).await? else {
                return Ok(());
            };
            background
                .spawn(async move {
                    let folder = folder_in_space(&core, &window, path)?;
                    save(&core, &space_scope(&core, &window)?, Some(folder))
                })
                .await
        };
        self.follow(work, cx);
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let save = self.setting.save;
        let work =
            cx.background_spawn(async move { save(&core, &space_scope(&core, &window)?, None) });
        self.follow(work, cx);
    }
}

impl Render for FolderField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path = (self.setting.read)(self.pane.settings(cx));
        let is_empty = path.is_none();
        let shown = match path {
            None => t!("settings.general:newNotes.root"),
            Some(path) if path.is_empty() => "/".into(),
            Some(path) => path.into(),
        };
        let field = cx.entity();
        let browser = field.clone();
        let folder = FolderBox::new(
            shown,
            t!("settings.general:newNotes.browse"),
            move |_, cx| browser.update(cx, |field, cx| field.browse(cx)),
        )
        .empty(is_empty)
        .error(self.error.clone());
        let label = match self.setting.clearing {
            Clearing::ToNothing if is_empty => return folder,
            Clearing::ToNothing => t!("settings.general:folderPicker.clear"),
            Clearing::ToDefault => t!("settings.general:folderPicker.reset"),
        };
        folder.on_clear(label, t!(self.setting.clear_hint), move |_, cx| {
            field.update(cx, |field, cx| field.clear(cx));
        })
    }
}
