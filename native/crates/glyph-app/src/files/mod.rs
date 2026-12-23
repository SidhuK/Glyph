mod actions;
mod archive;
mod commands;
mod details;
mod folder_tree;
mod import;
mod kinds;
mod loading;
mod menus;
mod periods;
mod templates;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use glyph_core::{
    api::{FileTreeAppearance, FsEntry, InitialFileTree},
    rel_path::{is_same_or_inside, parent_dir},
    space_changes::{PathChange, SpaceRefresh},
};
use gpui::{Context, Entity, EventEmitter, SharedString, Subscription, Task};

pub use commands::init;
pub use folder_tree::{FolderTree, RowOptions, TreeRow, holder_of};
pub use kinds::{file_glyph, kind_label};
pub use menus::{FileMenuPlace, copy_path_items};
pub use periods::show_period_setup;

use self::{details::Details, folder_tree::ancestors};
use crate::{
    app,
    shell::{ShellSettings, SpaceAccess, SpaceChanges, SpaceEvent},
};

pub const DROP_FLASH: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renaming {
    pub path: SharedString,
    pub opens: bool,
    pub is_new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesFailed(pub SharedString);

pub struct Files {
    access: SpaceAccess,
    tree: FolderTree,
    active_dir: Option<SharedString>,
    pinned: Vec<String>,
    appearance: BTreeMap<String, FileTreeAppearance>,
    archived: Option<Result<HashSet<String>, SharedString>>,
    details: Details,
    renaming: Option<Renaming>,
    shown: Option<SharedString>,
    dropped: Option<SharedString>,
    archived_counts: HashMap<String, u32>,
    loads: HashMap<String, usize>,
    revision: usize,
    _flash: Option<Task<()>>,
    _details: Option<Task<()>>,
    _archived: Option<Task<()>>,
    _changes: [Subscription; 2],
}

impl EventEmitter<FilesFailed> for Files {}

impl Files {
    pub fn new(
        access: SpaceAccess,
        initial: InitialFileTree,
        changes: &Entity<SpaceChanges>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut tree = FolderTree::new(app::settings(cx).ui.file_tree_sort_mode);
        tree.set_entries("", initial.root_entries);
        let changes = [
            cx.subscribe(changes, |files, _, event, cx| match event {
                SpaceEvent::Changed(refresh) => files.follow(refresh, cx),
                SpaceEvent::Indexed => {
                    files.load_archived(cx);
                    files.load_details(cx);
                }
            }),
            cx.observe_global::<ShellSettings>(|files, cx| files.follow_settings(cx)),
        ];
        let mut files = Self {
            access,
            tree,
            active_dir: None,
            pinned: initial.pinned_files,
            appearance: initial.item_appearance,
            archived: None,
            details: Details::default(),
            renaming: None,
            shown: None,
            dropped: None,
            archived_counts: HashMap::new(),
            loads: Default::default(),
            revision: 0,
            _flash: None,
            _details: None,
            _archived: None,
            _changes: changes,
        };
        files.load_archived(cx);
        files.load_details(cx);
        files.load_space_container(cx);
        files
    }

    pub fn tree(&self) -> &FolderTree {
        &self.tree
    }

    pub fn active_dir(&self) -> Option<&SharedString> {
        self.active_dir.as_ref()
    }

    pub fn select_dir(&mut self, dir: Option<SharedString>, cx: &mut Context<Self>) {
        self.active_dir = dir;
        cx.notify();
    }

    pub fn follow_opened(&mut self, path: &str, cx: &mut Context<Self>) {
        self.select_dir(Some(parent_dir(path).to_owned().into()), cx);
    }

    pub fn pinned(&self) -> &[String] {
        &self.pinned
    }

    pub fn is_pinned(&self, path: &str) -> bool {
        self.pinned.iter().any(|pinned| pinned == path)
    }

    pub fn set_pinned(&mut self, pinned: Vec<String>, cx: &mut Context<Self>) {
        self.pinned = pinned;
        cx.notify();
    }

    pub fn appearances(&self) -> &BTreeMap<String, FileTreeAppearance> {
        &self.appearance
    }

    pub fn appearance(&self, path: &str) -> Option<&FileTreeAppearance> {
        self.appearance.get(path)
    }

    pub(crate) fn set_appearance(
        &mut self,
        path: &str,
        appearance: Option<FileTreeAppearance>,
        cx: &mut Context<Self>,
    ) {
        match appearance {
            Some(appearance) => self.appearance.insert(path.to_owned(), appearance),
            None => self.appearance.remove(path),
        };
        cx.notify();
    }

    pub fn is_archived(&self, path: &str) -> bool {
        matches!(&self.archived, Some(Ok(paths)) if paths.contains(path))
    }

    pub fn archived(&self) -> Option<Result<&HashSet<String>, &SharedString>> {
        self.archived.as_ref().map(Result::as_ref)
    }

    pub fn folder_count(&self, dir: &str) -> Option<u32> {
        let count = *self.details.counts.get(dir)?;
        let archived = self.archived_counts.get(dir).copied().unwrap_or_default();
        Some(count.saturating_sub(archived))
    }

    pub fn task_progress(&self, path: &str) -> Option<(u32, u32)> {
        self.details.tasks.get(path).copied()
    }

    pub fn renaming(&self) -> Option<&Renaming> {
        self.renaming.as_ref()
    }

    pub fn start_rename(&mut self, path: &str, opens: bool, cx: &mut Context<Self>) {
        self.renaming = Some(Renaming {
            path: path.to_owned().into(),
            opens,
            is_new: false,
        });
        self.show(path, cx);
    }

    pub fn name_new(&mut self, path: &str, cx: &mut Context<Self>) {
        self.renaming = Some(Renaming {
            path: path.to_owned().into(),
            opens: true,
            is_new: true,
        });
        self.show(path, cx);
    }

    pub fn end_rename(&mut self, path: &str, cx: &mut Context<Self>) -> Option<Renaming> {
        cx.notify();
        self.renaming.take_if(|renaming| *renaming.path == *path)
    }

    pub fn show(&mut self, path: &str, cx: &mut Context<Self>) {
        self.open_dirs(ancestors(path), cx);
        self.shown = Some(path.to_owned().into());
        cx.notify();
    }

    pub fn shown(&self) -> Option<&SharedString> {
        self.shown.as_ref()
    }

    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    pub fn dropped(&self) -> Option<&SharedString> {
        self.dropped.as_ref()
    }

    pub fn flash(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.dropped = Some(path);
        cx.notify();
        self._flash = Some(cx.spawn(async move |files, cx| {
            cx.background_executor().timer(DROP_FLASH).await;
            let ended = files.update(cx, |files, cx| {
                files.dropped = None;
                cx.notify();
            });
            if let Err(error) = ended {
                tracing::debug!(%error, "the space closed during a drop");
            }
        }));
    }

    pub fn insert(&mut self, entry: FsEntry, cx: &mut Context<Self>) {
        self.tree.insert(entry);
        cx.notify();
    }

    pub fn reload_parent(&mut self, path: &str, cx: &mut Context<Self>) {
        self.reload(vec![parent_dir(path).to_owned()], cx);
    }

    pub fn space_container(&self, cx: &gpui::App) -> Option<Rc<FsEntry>> {
        if !app::settings(cx).ui.folio_mode {
            return None;
        }
        let label = glyph_core::file_tree::names::space_label(Some(&self.access.space));
        let label = label.trim().to_lowercase();
        let mut root = self.tree.entries("").unwrap_or_default().iter();
        root.find(|entry| entry.kind == "dir" && entry.name.trim().to_lowercase() == label)
            .cloned()
    }

    fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let sort = app::settings(cx).ui.file_tree_sort_mode;
        if sort != self.tree.sort() {
            self.tree.set_sort(sort);
        }
        self.load_space_container(cx);
        self.load_details(cx);
        cx.notify();
    }

    fn follow(&mut self, refresh: &SpaceRefresh, cx: &mut Context<Self>) {
        for change in &refresh.path_changes {
            self.follow_path(change);
        }
        for removed in &refresh.removed {
            self.tree.remove(removed);
        }
        let loaded: Vec<String> = self
            .tree
            .loaded()
            .filter(|dir| refresh.reload_all || refresh.dirs.contains(dir.as_str()))
            .cloned()
            .collect();
        self.reload(loaded, cx);
        self.load_archived(cx);
        cx.notify();
    }

    pub(crate) fn follow_path(&mut self, change: &PathChange) {
        match change {
            PathChange::Rename { from, to, .. } => self.move_path(from, to),
            PathChange::Remove { path, .. } => self.remove_path(path),
        }
    }

    fn move_path(&mut self, from: &str, to: &str) {
        let rewrite = |path: &str| {
            is_same_or_inside(path, from).then(|| format!("{to}{}", &path[from.len()..]))
        };
        self.tree.rename(from, to);
        for path in &mut self.pinned {
            if let Some(moved) = rewrite(path) {
                *path = moved;
            }
        }
        let appearance = std::mem::take(&mut self.appearance);
        self.appearance = appearance
            .into_iter()
            .map(|(path, look)| (rewrite(&path).unwrap_or(path), look))
            .collect();
        if let Some(dir) = self.active_dir.as_ref().and_then(|dir| rewrite(dir)) {
            self.active_dir = Some(dir.into());
        }
    }

    fn remove_path(&mut self, path: &str) {
        self.tree.remove(path);
        self.pinned
            .retain(|pinned| !is_same_or_inside(pinned, path));
        self.appearance
            .retain(|known, _| !is_same_or_inside(known, path));
        if self
            .active_dir
            .as_ref()
            .is_some_and(|dir| is_same_or_inside(dir, path))
        {
            self.active_dir = None;
        }
    }
}
