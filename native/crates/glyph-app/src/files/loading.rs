use std::collections::HashMap;

use glyph_core::api::{FsEntry, notes_archived_paths, space_list_dir};
use gpui::Context;

use super::{Files, FilesFailed, folder_tree::ancestors};

const EXPAND_ALL_LIMIT: u32 = 50_000;

type Loaded = Vec<(String, Result<Vec<FsEntry>, String>)>;

impl Files {
    pub fn load(&mut self, dirs: Vec<String>, cx: &mut Context<Self>) {
        let missing = dirs
            .into_iter()
            .filter(|dir| self.tree.entries(dir).is_none())
            .collect();
        self.reload(missing, cx);
    }

    pub(super) fn reload(&mut self, dirs: Vec<String>, cx: &mut Context<Self>) {
        if dirs.is_empty() {
            return;
        }
        self.revision += 1;
        let revision = self.revision;
        for dir in &dirs {
            self.loads.insert(dir.clone(), revision);
        }
        let loaded = self.access.run(cx, move |core, window| -> Loaded {
            dirs.into_iter()
                .map(|dir| {
                    let within = (!dir.is_empty()).then(|| dir.clone());
                    let entries = space_list_dir(core, window, within, None, None, None);
                    (dir, entries)
                })
                .collect()
        });
        cx.spawn(async move |files, cx| {
            let loaded = loaded.await;
            files.update(cx, |files, cx| files.show_loaded(loaded, revision, cx))
        })
        .detach();
    }

    fn show_loaded(&mut self, loaded: Loaded, revision: usize, cx: &mut Context<Self>) {
        for (dir, entries) in loaded {
            if self.loads.get(&dir) != Some(&revision) {
                continue;
            }
            self.loads.remove(&dir);
            match entries {
                Ok(entries) => self.tree.set_entries(&dir, entries),
                Err(error) if dir.is_empty() => cx.emit(FilesFailed(error.into())),
                Err(error) => {
                    tracing::warn!(%error, %dir, "a folder can no longer be read");
                    self.tree.remove(&dir);
                }
            }
        }
        self.load_space_container(cx);
        self.load_details(cx);
        cx.notify();
    }

    pub(super) fn load_space_container(&mut self, cx: &mut Context<Self>) {
        if let Some(container) = self.space_container(cx) {
            self.load(vec![container.rel_path.clone()], cx);
        }
    }

    pub fn open_dirs(&mut self, dirs: Vec<String>, cx: &mut Context<Self>) {
        self.tree.expand(dirs.iter().cloned());
        self.load(dirs, cx);
        cx.notify();
    }

    pub fn toggle_dir(&mut self, dir: &str, cx: &mut Context<Self>) {
        if self.tree.is_expanded(dir) {
            self.tree.collapse(dir);
            self.loads
                .retain(|loading, _| !glyph_core::rel_path::is_same_or_inside(loading, dir));
            cx.notify();
        } else {
            self.open_dirs(vec![dir.to_owned()], cx);
        }
    }

    pub fn expand_all(&mut self, cx: &mut Context<Self>) {
        let entries = self.access.run(cx, |core, window| {
            space_list_dir(core, window, None, Some(true), None, Some(EXPAND_ALL_LIMIT))
        });
        cx.spawn(async move |files, cx| {
            let entries = entries.await;
            files.update(cx, |files, cx| {
                match entries {
                    Ok(entries) => {
                        files.loads.clear();
                        files.tree.show_everything(entries);
                        files.load_details(cx);
                    }
                    Err(error) => cx.emit(FilesFailed(error.into())),
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.loads.clear();
        self.tree.collapse_all();
        self.load_space_container(cx);
        cx.notify();
    }

    pub fn load_archived(&mut self, cx: &mut Context<Self>) {
        let archived = self.access.run(cx, notes_archived_paths);
        self._archived = Some(cx.spawn(async move |files, cx| {
            let archived = archived.await;
            let shown = files.update(cx, |files, cx| {
                if let Ok(paths) = &archived {
                    files.archived_counts = count_by_folder(paths);
                }
                files.archived = Some(
                    archived
                        .map(|paths| paths.into_iter().collect())
                        .map_err(Into::into),
                );
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its archive was read");
            }
        }));
    }
}

fn count_by_folder(paths: &[String]) -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    for path in paths {
        for dir in ancestors(path) {
            *counts.entry(dir).or_default() += 1;
        }
    }
    counts
}
