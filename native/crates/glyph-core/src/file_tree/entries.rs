use std::cmp::Ordering;

use chrono::DateTime;
use indexmap::IndexMap;

use crate::rel_path::{basename, is_workspace_document_path, normalize_rel_path};
use crate::settings::FileTreeSortMode;
use crate::space_fs::types::FsEntry;
use crate::text_order::compare_alphabetic_ignoring_case;

pub fn is_visible_entry(entry: &FsEntry, show_non_markdown_files: bool) -> bool {
    show_non_markdown_files
        || entry.kind == "dir"
        || entry.is_markdown
        || is_workspace_document_path(&entry.rel_path)
}

fn compare_names(left: &FsEntry, right: &FsEntry, descending: bool) -> Ordering {
    let by_name = compare_alphabetic_ignoring_case(&left.name, &right.name);
    let by_name = if descending {
        by_name.reverse()
    } else {
        by_name
    };
    by_name.then_with(|| compare_alphabetic_ignoring_case(&left.rel_path, &right.rel_path))
}

fn timestamp(value: Option<&str>) -> Option<i64> {
    DateTime::parse_from_rfc3339(value?)
        .ok()
        .map(|time| time.timestamp_millis())
}

fn sort_time(entry: &FsEntry, mode: FileTreeSortMode) -> Option<i64> {
    match mode {
        FileTreeSortMode::ModifiedAsc | FileTreeSortMode::ModifiedDesc => {
            timestamp(entry.updated.as_deref())
        }
        FileTreeSortMode::CreatedAsc | FileTreeSortMode::CreatedDesc => {
            timestamp(entry.created.as_deref())
        }
        FileTreeSortMode::NameAsc | FileTreeSortMode::NameDesc => None,
    }
}

fn compare_times(left: Option<i64>, right: Option<i64>, mode: FileTreeSortMode) -> Ordering {
    match (left, right) {
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (left, right) => match mode {
            FileTreeSortMode::ModifiedDesc | FileTreeSortMode::CreatedDesc => right.cmp(&left),
            _ => left.cmp(&right),
        },
    }
}

pub fn sort_entries(entries: &mut Vec<FsEntry>, mode: FileTreeSortMode) {
    let mut timed: Vec<(Option<i64>, FsEntry)> = std::mem::take(entries)
        .into_iter()
        .map(|entry| (sort_time(&entry, mode), entry))
        .collect();
    timed.sort_by(|(left_time, left), (right_time, right)| {
        (left.kind != "dir")
            .cmp(&(right.kind != "dir"))
            .then_with(|| compare_times(*left_time, *right_time, mode))
            .then_with(|| compare_names(left, right, mode == FileTreeSortMode::NameDesc))
    });
    entries.extend(timed.into_iter().map(|(_, entry)| entry));
}

pub fn normalize_entry(mut entry: FsEntry) -> Option<FsEntry> {
    let rel_path = normalize_rel_path(&entry.rel_path);
    if rel_path.is_empty() {
        return None;
    }
    let name = entry.name.replace('\u{200b}', "").trim().to_string();
    entry.name = if name.is_empty() {
        basename(&rel_path).to_string()
    } else {
        name
    };
    entry.rel_path = rel_path;
    Some(entry)
}

pub fn normalize_entries(entries: Vec<FsEntry>) -> Vec<FsEntry> {
    let by_path: IndexMap<String, FsEntry> = entries
        .into_iter()
        .filter_map(normalize_entry)
        .map(|entry| (entry.rel_path.clone(), entry))
        .collect();
    let mut entries: Vec<FsEntry> = by_path.into_values().collect();
    sort_entries(&mut entries, FileTreeSortMode::NameAsc);
    entries
}

pub fn insert_entry(entries: &mut Vec<FsEntry>, entry: FsEntry, mode: FileTreeSortMode) {
    if entries.iter().all(|known| known.rel_path != entry.rel_path) {
        entries.push(entry);
        sort_entries(entries, mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, rel_path: &str, kind: &str) -> FsEntry {
        FsEntry {
            name: name.to_string(),
            rel_path: rel_path.to_string(),
            kind: kind.to_string(),
            is_markdown: rel_path.ends_with(".md"),
            created: None,
            updated: None,
        }
    }

    fn paths(entries: &[FsEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.rel_path.as_str())
            .collect()
    }

    fn sorted(mut entries: Vec<FsEntry>, mode: FileTreeSortMode) -> Vec<FsEntry> {
        sort_entries(&mut entries, mode);
        entries
    }

    #[test]
    fn hides_other_files_unless_they_are_shown() {
        assert!(is_visible_entry(
            &entry("note.md", "note.md", "file"),
            false
        ));
        assert!(!is_visible_entry(&entry("a.png", "a.png", "file"), false));
        assert!(is_visible_entry(&entry("a.png", "a.png", "file"), true));
        assert!(is_visible_entry(&entry("a", "a", "dir"), false));
    }

    #[test]
    fn normalizes_entries_and_applies_fallback_names() {
        let file = normalize_entry(entry(" \u{200b} ", "/notes/New Doc.md/", "file")).unwrap();
        assert_eq!(
            (file.name, file.rel_path),
            ("New Doc.md".into(), "notes/New Doc.md".into())
        );
        let folder = normalize_entry(entry(" ", "projects/", "dir")).unwrap();
        assert_eq!(
            (folder.name, folder.rel_path),
            ("projects".into(), "projects".into())
        );
    }

    #[test]
    fn removes_duplicates_and_sorts_normalized_entries() {
        let entries = normalize_entries(vec![
            entry("b.md", "b.md", "file"),
            entry("A", "A", "dir"),
            entry("dup", "b.md", "file"),
        ]);
        assert_eq!(paths(&entries), ["A", "b.md"]);
        assert_eq!(entries[1].name, "dup");
    }

    #[test]
    fn inserts_only_missing_entries_in_order() {
        let mut entries = vec![entry("Zeta", "Zeta", "dir"), entry("b.md", "b.md", "file")];
        insert_entry(
            &mut entries,
            entry("a.md", "a.md", "file"),
            FileTreeSortMode::NameAsc,
        );
        insert_entry(
            &mut entries,
            entry("dupe", "a.md", "file"),
            FileTreeSortMode::NameAsc,
        );
        assert_eq!(paths(&entries), ["Zeta", "a.md", "b.md"]);
    }

    #[test]
    fn sorts_reverse_alphabetically_within_folders_and_files() {
        let entries = ["Alpha.md", "Zeta.md"]
            .map(|name| entry(name, name, "file"))
            .into_iter()
            .chain(["Bravo", "Omega"].map(|name| entry(name, name, "dir")))
            .collect();
        assert_eq!(
            paths(&sorted(entries, FileTreeSortMode::NameDesc)),
            ["Omega", "Bravo", "Zeta.md", "Alpha.md"]
        );
    }

    #[test]
    fn sorts_missing_modified_times_last() {
        let updated = |name: &str, day: Option<u32>| FsEntry {
            updated: day.map(|day| format!("2024-01-0{day}T00:00:00.000Z")),
            ..entry(name, name, "file")
        };
        let entries = vec![
            updated("old.md", Some(1)),
            updated("missing.md", None),
            updated("new.md", Some(3)),
        ];
        assert_eq!(
            paths(&sorted(entries.clone(), FileTreeSortMode::ModifiedDesc)),
            ["new.md", "old.md", "missing.md"]
        );
        assert_eq!(
            paths(&sorted(entries, FileTreeSortMode::ModifiedAsc)),
            ["old.md", "new.md", "missing.md"]
        );
    }

    #[test]
    fn sorts_equal_created_times_by_name() {
        let created = |name: &str, day: u32| FsEntry {
            created: Some(format!("2024-01-0{day}T00:00:00.000Z")),
            ..entry(name, name, "file")
        };
        let entries = vec![
            created("Beta.md", 2),
            created("Alpha.md", 2),
            created("Gamma.md", 3),
        ];
        assert_eq!(
            paths(&sorted(entries, FileTreeSortMode::CreatedAsc)),
            ["Alpha.md", "Beta.md", "Gamma.md"]
        );
    }
}
