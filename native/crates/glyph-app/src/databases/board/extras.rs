use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

use glyph_core::{
    Core,
    api::{
        DatabaseRow, NoteThumbnail, note_thumbnails, space_resolve_abs_path,
        task_summaries_for_paths,
    },
    space_changes::SpaceRefresh,
};
use gpui::{Context, Task};

use super::{Board, covers::Cover};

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

#[derive(Default)]
pub struct Extras {
    known: HashMap<String, Known>,
    changed: HashSet<String>,
    reading: Option<Task<()>>,
}

impl Extras {
    pub fn of(&self, path: &str) -> Option<&Extra> {
        Some(&self.known.get(path)?.extra)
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

    pub fn forget(&mut self, refresh: &SpaceRefresh) {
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

    fn missing(&self, rows: &[Arc<DatabaseRow>]) -> Vec<(String, String)> {
        let is_missing = |row: &&Arc<DatabaseRow>| {
            let known = self.known.get(&row.note_path);
            known.and_then(|known| known.updated.as_ref()) != Some(&row.updated)
        };
        rows.iter()
            .filter(is_missing)
            .take(BATCH)
            .map(|row| (row.note_path.clone(), row.updated.clone()))
            .collect()
    }

    fn store(&mut self, path: String, updated: String, extra: Extra) {
        if self.of(&path).unwrap_or(&Extra::default()) != &extra {
            self.changed.insert(path.clone());
        }
        let updated = Some(updated);
        self.known.insert(path, Known { extra, updated });
    }
}

fn cover_file(core: &Core, window: &str, rel_path: String) -> Option<Cover> {
    let path = space_resolve_abs_path(core, window, rel_path).ok()?;
    let metadata = std::fs::metadata(&path).ok()?;
    (metadata.len() <= LARGEST_COVER).then(|| Cover {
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
            tracing::debug!(%error, "a card has no readable cover");
            None
        });
        let cover = match cover {
            Some(NoteThumbnail::SpaceFile(path)) => cover_file(core, window, path),
            Some(NoteThumbnail::Url(_)) | None => None,
        };
        let tasks = tasks.remove(path);
        Extra { cover, tasks }
    });
    Ok(extras.collect())
}

impl Board {
    pub(super) fn read_extras(&mut self, cx: &mut Context<Self>) {
        if self.extras.reading.is_some() {
            return;
        }
        let collections = self.collections.read(cx);
        let missing = self.extras.missing(collections.rows().items());
        if missing.is_empty() {
            return;
        }
        let context = collections.context().clone();
        let paths = missing.iter().map(|(path, _)| path.clone()).collect();
        let found = context.run(cx, move |core, window| read_extras(core, window, paths));
        self.extras.reading = Some(cx.spawn(async move |board, cx| {
            let found = found.await.unwrap_or_else(|error| {
                tracing::warn!(%error, "could not read the card covers and tasks");
                Vec::new()
            });
            let shown = board.update(cx, |board, cx| {
                board.extras.reading = None;
                let mut found = found.into_iter();
                for (path, updated) in missing {
                    let extra = found.next().unwrap_or_default();
                    board.extras.store(path, updated, extra);
                }
                match board.extras.is_shown() {
                    true => board.read_extras(cx),
                    false => cx.notify(),
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the board closed before its covers were read");
            }
        }));
    }
}
