use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use glyph_core::{
    Core,
    api::{NoteThumbnail, note_thumbnails, space_resolve_abs_path, task_summaries_for_paths},
    space_changes::SpaceRefresh,
};
use gpui::{App, Context, Entity, Subscription, Task};

use super::Cover;
use crate::{
    app::settings,
    shell::{SpaceAccess, SpaceChanges, SpaceEvent},
};

const LARGEST_COVER: u64 = 4 * 1024 * 1024;
const BATCH: usize = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub cover: Option<Cover>,
    pub tasks: Option<(u32, u32)>,
}

#[derive(Debug)]
struct Known {
    extra: Extra,
    updated: Option<String>,
}

pub struct Extras {
    access: SpaceAccess,
    known: HashMap<String, Known>,
    changed: HashSet<String>,
    wanted: Vec<(String, String)>,
    reading: Option<Task<()>>,
    _changes: Subscription,
}

fn cover_file(core: &Core, window: &str, rel_path: String) -> Option<Cover> {
    let path = space_resolve_abs_path(core, window, rel_path).ok()?;
    let metadata = std::fs::metadata(&path).ok()?;
    (metadata.len() <= LARGEST_COVER).then(|| Cover::File {
        path: Path::new(&path).into(),
        modified: metadata.modified().ok(),
    })
}

fn read_extras(core: &Core, window: &str, paths: Vec<String>) -> Result<Vec<Extra>, String> {
    let tasks = task_summaries_for_paths(core, window, paths.clone())?;
    let mut tasks: HashMap<_, _> = tasks
        .into_iter()
        .filter(|task| task.total_count > 0)
        .map(|task| (task.note_path, (task.completed_count, task.total_count)))
        .collect();
    let covers = note_thumbnails(core, window, paths.clone())?;
    let extras = paths.iter().zip(covers).map(|(path, cover)| {
        let cover = cover.unwrap_or_else(|error| {
            tracing::debug!(%error, "a note has no readable cover");
            None
        });
        let cover = match cover {
            Some(NoteThumbnail::SpaceFile(path)) => cover_file(core, window, path),
            Some(NoteThumbnail::Url(address)) => Cover::at(&address),
            None => None,
        };
        let tasks = tasks.remove(path);
        Extra { cover, tasks }
    });
    Ok(extras.collect())
}

impl Extras {
    pub fn new(
        access: SpaceAccess,
        changes: &Entity<SpaceChanges>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.subscribe(changes, |extras, _, event, cx| {
            if let SpaceEvent::Changed(refresh) = event {
                extras.forget(refresh);
                cx.notify();
            }
        });
        Self {
            access,
            known: HashMap::new(),
            changed: HashSet::new(),
            wanted: Vec::new(),
            reading: None,
            _changes: changes,
        }
    }

    pub fn of(&self, path: &str) -> Option<&Extra> {
        Some(&self.known.get(path)?.extra)
    }

    pub fn shown(&self, path: &str, cx: &App) -> Extra {
        let mut extra = self.of(path).cloned().unwrap_or_default();
        if !settings(cx).ui.show_task_progress_rings {
            extra.tasks = None;
        }
        extra
    }

    pub fn has_changed(&self, path: &str) -> bool {
        self.changed.contains(path)
    }

    pub fn is_shown(&self) -> bool {
        self.changed.is_empty()
    }

    pub fn mark_shown(&mut self) {
        self.changed.clear();
    }

    fn forget(&mut self, refresh: &SpaceRefresh) {
        if refresh.reload_all {
            for known in self.known.values_mut() {
                known.updated = None;
            }
        }
        for path in &refresh.written {
            if let Some(known) = self.known.get_mut(path) {
                known.updated = None;
            }
        }
    }

    fn is_missing(&self, path: &str, updated: &str) -> bool {
        let known = self.known.get(path);
        known.and_then(|known| known.updated.as_deref()) != Some(updated)
    }

    pub fn want<'a>(
        &mut self,
        notes: impl IntoIterator<Item = (&'a str, &'a str)>,
        cx: &mut Context<Self>,
    ) {
        self.wanted = notes
            .into_iter()
            .filter(|(path, updated)| self.is_missing(path, updated))
            .map(|(path, updated)| (path.to_owned(), updated.to_owned()))
            .collect();
        self.read_next(cx);
    }

    fn store(&mut self, path: String, updated: String, extra: Extra) {
        if self.of(&path).unwrap_or(&Extra::default()) != &extra {
            self.changed.insert(path.clone());
        }
        let updated = Some(updated);
        self.known.insert(path, Known { extra, updated });
    }

    fn read_next(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() || self.wanted.is_empty() {
            return;
        }
        let later = self.wanted.split_off(self.wanted.len().min(BATCH));
        let batch = std::mem::replace(&mut self.wanted, later);
        let paths = batch.iter().map(|(path, _)| path.clone()).collect();
        let found = self
            .access
            .run(cx, move |core, window| read_extras(core, window, paths));
        self.reading = Some(cx.spawn(async move |extras, cx| {
            let found = found.await.unwrap_or_else(|error| {
                tracing::warn!(%error, "could not read the covers and tasks of the notes");
                Vec::new()
            });
            let shown = extras.update(cx, |extras, cx| {
                extras.reading = None;
                let mut found = found.into_iter();
                for (path, updated) in batch {
                    let extra = found.next().unwrap_or_default();
                    extras.store(path, updated, extra);
                }
                if !extras.is_shown() {
                    cx.notify();
                }
                extras
                    .wanted
                    .retain(|(path, updated)| match extras.known.get(path) {
                        Some(known) => known.updated.as_ref() != Some(updated),
                        None => true,
                    });
                extras.read_next(cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the view closed before its covers were read");
            }
        }));
    }
}
