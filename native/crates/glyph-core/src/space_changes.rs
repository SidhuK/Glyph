use std::collections::BTreeSet;
use std::time::Duration;

use crate::note_mutation::SpaceChange;
use crate::pinned_files::commands::{pinned_files_delete_path, pinned_files_rename_path};
use crate::rel_path::{is_same_or_inside, normalize_rel_path, parent_dir};
use crate::settings::space_settings::SIDEBAR_FOLDER_TABS;
use crate::settings::{
    recent_files_apply_change, settings_load_for_window, space_setting_write, RecentFileChange,
    SettingsScope,
};
use crate::Core;

pub const SPACE_CHANGE_BATCH: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, Default)]
pub struct SpaceChangeQueue {
    changes: Vec<SpaceChange>,
}

impl SpaceChangeQueue {
    pub fn push(&mut self, change: SpaceChange) -> bool {
        let is_first = self.changes.is_empty();
        if !self.changes.contains(&change) {
            self.changes.push(change);
        }
        is_first
    }

    pub fn take(&mut self, space_path: &str) -> SpaceRefresh {
        SpaceRefresh::from_changes(space_path, &std::mem::take(&mut self.changes))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathChange {
    Remove {
        path: String,
        recursive: bool,
    },
    Rename {
        from: String,
        to: String,
        recursive: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceRefresh {
    pub reload_all: bool,
    pub dirs: BTreeSet<String>,
    pub removed: BTreeSet<String>,
    pub written: BTreeSet<String>,
    pub path_changes: Vec<PathChange>,
    pub open_note_paths: BTreeSet<String>,
    pub has_structure_changes: bool,
}

impl SpaceRefresh {
    pub fn from_changes(space_path: &str, changes: &[SpaceChange]) -> Self {
        let mut refresh = Self::default();
        for change in changes {
            refresh.add(space_path, change);
        }
        refresh
    }

    pub fn is_empty(&self) -> bool {
        !self.reload_all && self.dirs.is_empty()
    }

    pub fn is_stale(&self, path: &str) -> bool {
        self.reload_all
            || self
                .written
                .iter()
                .chain(&self.removed)
                .any(|changed| is_same_or_inside(path, changed))
    }

    fn add_written(&mut self, path: &str) {
        self.dirs.insert(String::new());
        self.dirs.insert(parent_dir(path).to_string());
        self.dirs.insert(path.to_string());
        self.written.insert(path.to_string());
    }

    fn add_removed(&mut self, path: &str) {
        self.dirs.insert(String::new());
        self.dirs.insert(parent_dir(path).to_string());
        self.removed.insert(path.to_string());
        self.has_structure_changes = true;
    }

    fn add(&mut self, space_path: &str, change: &SpaceChange) {
        if change.space_path() != space_path {
            return;
        }
        match change {
            SpaceChange::Batch { changes, .. } => {
                for change in changes {
                    self.add(space_path, change);
                }
            }
            SpaceChange::Rename {
                from_path,
                to_path,
                recursive,
                ..
            } => {
                let (from, to) = (normalize_rel_path(from_path), normalize_rel_path(to_path));
                self.add_removed(&from);
                self.add_written(&to);
                self.open_note_paths.insert(to.clone());
                self.path_changes.push(PathChange::Rename {
                    from,
                    to,
                    recursive: *recursive,
                });
            }
            SpaceChange::Remove {
                rel_path,
                recursive,
                ..
            } => {
                let path = normalize_rel_path(rel_path);
                if path.is_empty() {
                    self.add_rescan();
                    return;
                }
                self.add_removed(&path);
                self.path_changes.push(PathChange::Remove {
                    path,
                    recursive: *recursive,
                });
            }
            SpaceChange::Create { rel_path, .. } => {
                let path = normalize_rel_path(rel_path);
                if path.is_empty() {
                    self.add_rescan();
                } else {
                    self.add_written(&path);
                    self.has_structure_changes = true;
                }
            }
            SpaceChange::Content { rel_path, .. } => {
                let path = normalize_rel_path(rel_path);
                if path.is_empty() {
                    self.add_rescan();
                } else {
                    self.add_written(&path);
                    self.open_note_paths.insert(path);
                }
            }
        }
    }

    fn add_rescan(&mut self) {
        self.reload_all = true;
        self.has_structure_changes = true;
    }
}

fn follow_in_folder_tabs(tabs: &[String], change: &PathChange) -> Vec<String> {
    let affects = |tab: &str, path: &str, recursive: bool| {
        tab == path || (recursive && is_same_or_inside(tab, path))
    };
    match change {
        PathChange::Remove { path, recursive } => tabs
            .iter()
            .filter(|tab| !affects(tab, path, *recursive))
            .cloned()
            .collect(),
        PathChange::Rename {
            from,
            to,
            recursive,
        } => tabs
            .iter()
            .map(|tab| {
                if affects(tab, from, *recursive) {
                    format!("{to}{}", &tab[from.len()..])
                } else {
                    tab.clone()
                }
            })
            .collect(),
    }
}

fn follow_pins(core: &Core, window: &str, change: &PathChange) -> Result<(), String> {
    match change.clone() {
        PathChange::Remove { path, .. } => pinned_files_delete_path(core, window, path),
        PathChange::Rename { from, to, .. } => pinned_files_rename_path(core, window, from, to),
    }
    .map(|_| ())
}

fn follow_sidebar_folders(core: &Core, window: &str, changes: &[PathChange]) -> Result<(), String> {
    let tabs = settings_load_for_window(core, window)
        .ui
        .sidebar_folder_tabs;
    let followed = changes.iter().fold(tabs.clone(), |tabs, change| {
        follow_in_folder_tabs(&tabs, change)
    });
    if followed == tabs {
        return Ok(());
    }
    let scope = SettingsScope::for_window(core, window);
    space_setting_write(core, &SIDEBAR_FOLDER_TABS, &followed, &scope)
}

fn follow_recent_files(core: &Core, space_path: &str, change: &PathChange) -> Result<(), String> {
    let change = match change.clone() {
        PathChange::Remove { path, recursive } => RecentFileChange::Remove { path, recursive },
        PathChange::Rename {
            from,
            to,
            recursive,
        } => RecentFileChange::Rename {
            from,
            to,
            recursive,
        },
    };
    recent_files_apply_change(core, space_path, &change)
}

pub fn space_follow_path_changes(
    core: &Core,
    window: &str,
    space_path: &str,
    changes: &[PathChange],
) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    let root = core.space().root_for_window(window)?;
    if root.to_string_lossy() != space_path {
        return Ok(());
    }
    let mut results = vec![follow_sidebar_folders(core, window, changes)];
    for change in changes {
        results.push(follow_pins(core, window, change));
        results.push(follow_recent_files(core, space_path, change));
    }
    results.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinned_files::commands::{pinned_files_list, pinned_files_toggle};
    use crate::settings::{recent_file_add, recent_files_list};
    use crate::test_support::TestCore;

    #[test]
    fn combines_a_batch_into_one_refresh() {
        let mut queue = SpaceChangeQueue::default();
        let edited = SpaceChange::content("/space", "Notes/a.md");
        assert!(queue.push(edited.clone()));
        assert!(!queue.push(edited));
        queue.push(SpaceChange::content("/other", "b.md"));
        queue.push(SpaceChange::rename("/space", "Old", "New/Place", true));
        let refresh = queue.take("/space");
        let dirs: Vec<&str> = refresh.dirs.iter().map(String::as_str).collect();
        assert_eq!(dirs, ["", "New", "New/Place", "Notes", "Notes/a.md"]);
        assert!(refresh.is_stale("Old/x.md"));
        assert!(refresh.is_stale("New/Place/x.md"));
        assert!(!refresh.is_stale("Notes/b.md"));
        assert_eq!(refresh.path_changes.len(), 1);
        assert!(refresh.open_note_paths.contains("Notes/a.md"));
        assert!(queue.take("/space").is_empty());
    }

    #[test]
    fn an_empty_path_reloads_everything() {
        let refresh = SpaceRefresh::from_changes("/space", &[SpaceChange::content("/space", "")]);
        assert!(refresh.reload_all);
        assert!(refresh.is_stale("any.md"));
        assert!(refresh.path_changes.is_empty());
    }

    #[test]
    fn pins_folder_tabs_and_recent_files_follow_a_moved_folder() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let space = root.to_string_lossy().to_string();
        std::fs::create_dir_all(root.join("Work")).unwrap();
        std::fs::write(root.join("Work/a.md"), "a").unwrap();
        pinned_files_toggle(&core, "main", "Work/a.md".into()).unwrap();
        recent_file_add(&core, "Work/a.md", &space).unwrap();
        let scope = SettingsScope::for_window(&core, "main");
        space_setting_write(&core, &SIDEBAR_FOLDER_TABS, &vec!["Work".into()], &scope).unwrap();
        std::fs::rename(root.join("Work"), root.join("Jobs")).unwrap();
        let change = PathChange::Rename {
            from: "Work".into(),
            to: "Jobs".into(),
            recursive: true,
        };
        space_follow_path_changes(&core, "main", &space, std::slice::from_ref(&change)).unwrap();
        assert_eq!(pinned_files_list(&core, "main").unwrap(), ["Jobs/a.md"]);
        assert_eq!(recent_files_list(&core)[0].path, "Jobs/a.md");
        let tabs = settings_load_for_window(&core, "main")
            .ui
            .sidebar_folder_tabs;
        assert_eq!(tabs, ["Jobs"]);
    }
}
