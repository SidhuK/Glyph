mod action;
mod folder_menu;
mod folders;
mod render;
mod tiles;

use std::rc::Rc;

use glyph_core::{
    api::NewDatabaseView, databases::views::next_collection_name, rel_path::basename,
};
use gpui::{Context, Entity, SharedString, Subscription, Task, Window};

use self::{
    folders::{CollectionFolder, load_folders},
    tiles::Layout,
};
use super::state::Collections;
use crate::shell::SpaceEvent;

type Folders = Result<Rc<Vec<CollectionFolder>>, SharedString>;

pub struct Creator {
    collections: Entity<Collections>,
    folders: Option<Folders>,
    layout: Layout,
    chosen: Option<String>,
    creating: Option<Task<()>>,
    load: Option<Task<()>>,
    _changes: [Subscription; 2],
}

impl Creator {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        let context = collections.read(cx).context().clone();
        let changes = [
            cx.observe(&collections, |_, _, cx| cx.notify()),
            cx.subscribe(&context.changes, |creator, _, event, cx| {
                if matches!(event, SpaceEvent::Changed(_)) {
                    creator.load(cx);
                }
            }),
        ];
        let mut creator = Self {
            collections,
            folders: None,
            layout: Layout::Board,
            chosen: None,
            creating: None,
            load: None,
            _changes: changes,
        };
        creator.load(cx);
        creator
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let context = self.collections.read(cx).context().clone();
        let folders = context.run(cx, load_folders);
        self.load = Some(cx.spawn(async move |creator, cx| {
            let folders = folders.await;
            let shown = creator.update(cx, |creator, cx| {
                creator.folders = Some(folders.map(Rc::new).map_err(SharedString::from));
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the pane closed before its folders were read");
            }
        }));
    }

    fn create(&mut self, folder: String, cx: &mut Context<Self>) {
        let layout = self.layout;
        let task = self.collections.update(cx, |collections, cx| {
            let summaries = collections.summaries().cloned().unwrap_or_default();
            let name = next_collection_name(&summaries, Some(basename(&folder)));
            let view = NewDatabaseView {
                name: layout.label().to_string(),
                layout: layout.id().to_owned(),
            };
            collections.create_database(name, folder, view, cx)
        });
        self.creating = Some(cx.spawn(async move |creator, cx| {
            task.await;
            let finished = creator.update(cx, |creator, cx| {
                creator.creating = None;
                cx.notify();
            });
            if let Err(error) = finished {
                tracing::debug!(%error, "the pane closed before the collection was created");
            }
        }));
        cx.notify();
    }

    fn create_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.collections.read(cx).context().clone();
        let creator = cx.entity().downgrade();
        context.create_folder_then("", window, cx, move |_, path, _, cx| {
            let chosen = creator.update(cx, |creator, cx| {
                creator.chosen = Some(path);
                creator.load(cx);
            });
            if let Err(error) = chosen {
                tracing::debug!(%error, "the pane closed before the folder was created");
            }
        });
    }
}
