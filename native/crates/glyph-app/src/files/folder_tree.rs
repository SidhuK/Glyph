use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use glyph_core::{
    api::FsEntry,
    file_tree::entries::{is_visible_entry, normalize_entries, sort_entries},
    rel_path::{basename, is_same_or_inside, parent_dir},
    settings::FileTreeSortMode,
    text_order::compare_alphabetic,
};

#[derive(Clone, Debug)]
pub struct TreeRow {
    pub entry: Rc<FsEntry>,
    pub depth: usize,
}

impl TreeRow {
    pub fn path(&self) -> &str {
        &self.entry.rel_path
    }

    pub fn is_dir(&self) -> bool {
        self.entry.kind == "dir"
    }
}

pub struct RowOptions<'a> {
    pub root: &'a str,
    pub folders_only: bool,
    pub other_files: bool,
    pub hidden: &'a HashSet<String>,
    pub flattened: Option<&'a str>,
}

#[derive(Default)]
pub struct FolderTree {
    folders: HashMap<String, Vec<Rc<FsEntry>>>,
    expanded: HashSet<String>,
    sort: FileTreeSortMode,
}

fn moved(path: &str, from: &str, to: &str) -> Option<String> {
    is_same_or_inside(path, from).then(|| format!("{to}{}", &path[from.len()..]))
}

pub fn ancestors(path: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = parent_dir(path);
    while !current.is_empty() {
        found.push(current.to_owned());
        current = parent_dir(current);
    }
    found.reverse();
    found
}

impl FolderTree {
    pub fn new(sort: FileTreeSortMode) -> Self {
        Self {
            sort,
            ..Self::default()
        }
    }

    pub fn entries(&self, dir: &str) -> Option<&[Rc<FsEntry>]> {
        self.folders.get(dir).map(Vec::as_slice)
    }

    pub fn entry(&self, path: &str) -> Option<&Rc<FsEntry>> {
        let siblings = self.folders.get(parent_dir(path))?;
        siblings.iter().find(|entry| entry.rel_path == path)
    }

    pub fn is_expanded(&self, dir: &str) -> bool {
        self.expanded.contains(dir)
    }

    pub fn loaded(&self) -> impl Iterator<Item = &String> {
        self.folders.keys()
    }

    pub fn known_folders(&self) -> Vec<String> {
        let entries = self.folders.values().flatten();
        let mut folders: Vec<String> = entries
            .filter(|entry| entry.kind == "dir")
            .map(|entry| entry.rel_path.clone())
            .collect();
        folders.sort_by(|left, right| compare_alphabetic(left, right));
        folders.dedup();
        folders
    }

    pub fn sort(&self) -> FileTreeSortMode {
        self.sort
    }

    pub fn set_sort(&mut self, sort: FileTreeSortMode) {
        self.sort = sort;
        for entries in self.folders.values_mut() {
            *entries = sorted(entries, sort);
        }
    }

    pub fn set_entries(&mut self, dir: &str, entries: Vec<FsEntry>) {
        let mut entries = normalize_entries(entries);
        sort_entries(&mut entries, self.sort);
        let entries = entries.into_iter().map(Rc::new).collect();
        self.folders.insert(dir.to_owned(), entries);
    }

    pub fn show_everything(&mut self, entries: Vec<FsEntry>) {
        let mut folders: HashMap<String, Vec<FsEntry>> = HashMap::new();
        folders.entry(String::new()).or_default();
        self.expanded.clear();
        for entry in entries {
            if entry.kind == "dir" {
                folders.entry(entry.rel_path.clone()).or_default();
                self.expanded.insert(entry.rel_path.clone());
            }
            let parent = parent_dir(&entry.rel_path).to_owned();
            folders.entry(parent).or_default().push(entry);
        }
        self.folders.clear();
        for (dir, entries) in folders {
            self.set_entries(&dir, entries);
        }
    }

    pub fn insert(&mut self, entry: FsEntry) {
        let sort = self.sort;
        let Some(siblings) = self.folders.get_mut(parent_dir(&entry.rel_path)) else {
            return;
        };
        if siblings
            .iter()
            .all(|known| known.rel_path != entry.rel_path)
        {
            siblings.push(Rc::new(entry));
            *siblings = sorted(siblings, sort);
        }
    }

    pub fn expand(&mut self, dirs: impl IntoIterator<Item = String>) {
        self.expanded
            .extend(dirs.into_iter().filter(|dir| !dir.is_empty()));
    }

    pub fn collapse(&mut self, dir: &str) {
        self.expanded.retain(|open| !is_same_or_inside(open, dir));
        self.folders
            .retain(|loaded, _| loaded == dir || !is_same_or_inside(loaded, dir));
    }

    pub fn collapse_all(&mut self) {
        self.expanded.clear();
        self.folders.retain(|dir, _| dir.is_empty());
    }

    pub fn remove(&mut self, path: &str) {
        self.expanded.retain(|open| !is_same_or_inside(open, path));
        self.folders
            .retain(|loaded, _| loaded.is_empty() || !is_same_or_inside(loaded, path));
        if let Some(siblings) = self.folders.get_mut(parent_dir(path)) {
            siblings.retain(|entry| entry.rel_path != path);
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        let Some(entry) = self.entry(from).cloned() else {
            return;
        };
        if let Some(siblings) = self.folders.get_mut(parent_dir(from)) {
            siblings.retain(|sibling| sibling.rel_path != from);
        }
        let rewrite = |path: String| moved(&path, from, to).unwrap_or(path);
        self.expanded = self.expanded.drain().map(rewrite).collect();
        self.folders = self
            .folders
            .drain()
            .map(|(dir, entries)| {
                let entries = match moved(&dir, from, to) {
                    Some(_) => entries
                        .iter()
                        .map(|entry| {
                            let rel_path = rewrite(entry.rel_path.clone());
                            Rc::new(FsEntry {
                                rel_path,
                                ..entry.as_ref().clone()
                            })
                        })
                        .collect(),
                    None => entries,
                };
                (rewrite(dir), entries)
            })
            .collect();
        self.insert(FsEntry {
            name: basename(to).to_owned(),
            rel_path: to.to_owned(),
            ..entry.as_ref().clone()
        });
    }

    pub fn rows(&self, options: &RowOptions) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        let merged = options.flattened.map(|container| {
            let root = self.entries("").unwrap_or_default().iter();
            let inside = self.entries(container).unwrap_or_default().iter();
            let entries: Vec<_> = root
                .filter(|entry| entry.rel_path != container)
                .chain(inside)
                .cloned()
                .collect();
            sorted(&entries, self.sort)
        });
        let entries = match (&merged, options.root) {
            (Some(entries), "") => entries,
            (_, root) => self.entries(root).unwrap_or_default(),
        };
        self.walk(entries, 0, options, &mut rows);
        rows
    }

    fn walk(
        &self,
        entries: &[Rc<FsEntry>],
        depth: usize,
        options: &RowOptions,
        rows: &mut Vec<TreeRow>,
    ) {
        for entry in entries {
            let is_dir = entry.kind == "dir";
            if (options.folders_only && !is_dir)
                || !is_visible_entry(entry, options.other_files)
                || options.hidden.contains(&entry.rel_path)
            {
                continue;
            }
            rows.push(TreeRow {
                entry: entry.clone(),
                depth,
            });
            if is_dir && self.is_expanded(&entry.rel_path) {
                let children = self.entries(&entry.rel_path).unwrap_or_default();
                self.walk(children, depth + 1, options, rows);
            }
        }
    }
}

fn sorted(entries: &[Rc<FsEntry>], sort: FileTreeSortMode) -> Vec<Rc<FsEntry>> {
    let mut entries: Vec<FsEntry> = entries.iter().map(|entry| entry.as_ref().clone()).collect();
    sort_entries(&mut entries, sort);
    entries.into_iter().map(Rc::new).collect()
}

pub fn holder_of(rows: &[TreeRow], open: &str) -> Option<String> {
    let shown: HashSet<&str> = rows.iter().map(TreeRow::path).collect();
    if shown.contains(open) {
        return None;
    }
    ancestors(open)
        .into_iter()
        .rev()
        .find(|dir| shown.contains(dir.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, kind: &str) -> FsEntry {
        FsEntry {
            name: basename(path).to_owned(),
            rel_path: path.to_owned(),
            kind: kind.to_owned(),
            is_markdown: path.ends_with(".md"),
            created: None,
            updated: None,
        }
    }

    fn tree() -> FolderTree {
        let mut tree = FolderTree::new(FileTreeSortMode::default());
        tree.set_entries(
            "",
            vec![
                entry("Work", "dir"),
                entry("b.md", "file"),
                entry("a.zip", "file"),
            ],
        );
        tree.set_entries(
            "Work",
            vec![entry("Work/Old", "dir"), entry("Work/plan.md", "file")],
        );
        tree
    }

    fn shown(tree: &FolderTree, folders_only: bool, other_files: bool) -> Vec<(String, usize)> {
        let hidden = HashSet::new();
        let options = RowOptions {
            root: "",
            folders_only,
            other_files,
            hidden: &hidden,
            flattened: None,
        };
        let rows = tree.rows(&options).into_iter();
        rows.map(|row| (row.path().to_owned(), row.depth)).collect()
    }

    #[test]
    fn rows_follow_open_folders_and_the_shown_kinds() {
        let mut tree = tree();
        let paths = |rows: Vec<(String, usize)>| -> Vec<String> {
            rows.into_iter().map(|(path, _)| path).collect()
        };
        assert_eq!(paths(shown(&tree, false, true)), ["Work", "a.zip", "b.md"]);
        assert_eq!(paths(shown(&tree, false, false)), ["Work", "b.md"]);
        tree.expand(["Work".to_owned()]);
        assert_eq!(
            shown(&tree, false, false),
            [
                ("Work".to_owned(), 0),
                ("Work/Old".to_owned(), 1),
                ("Work/plan.md".to_owned(), 1),
                ("b.md".to_owned(), 0),
            ]
        );
        assert_eq!(paths(shown(&tree, true, false)), ["Work", "Work/Old"]);
    }

    #[test]
    fn a_renamed_folder_stays_open_with_its_content() {
        let mut tree = tree();
        tree.expand(["Work".to_owned()]);
        tree.rename("Work", "Jobs");
        assert!(tree.is_expanded("Jobs"));
        assert_eq!(tree.entry("Jobs/plan.md").unwrap().name, "plan.md");
        assert!(tree.entry("Work").is_none());
        tree.remove("Jobs");
        assert_eq!(tree.loaded().count(), 1);
    }

    #[test]
    fn ancestors_run_from_the_top() {
        assert_eq!(ancestors("a/b/c.md"), ["a", "a/b"]);
        assert!(ancestors("c.md").is_empty());
    }
}
