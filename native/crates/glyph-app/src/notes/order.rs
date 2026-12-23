use std::{cmp::Reverse, collections::HashMap, sync::Arc};

use glyph_core::{dates::parse_timestamp, folio::FolioItem, settings::FileTreeSortMode};

type Name = (String, String);
type Moment = (bool, i64);

fn name_of(item: &FolioItem) -> Name {
    let title = item.title.trim();
    let title = if title.is_empty() {
        &item.note_path
    } else {
        title
    };
    (
        title.to_ascii_lowercase(),
        item.note_path.to_ascii_lowercase(),
    )
}

fn moment(text: Option<&str>, is_newest_first: bool) -> Moment {
    match text.and_then(parse_timestamp) {
        Some(time) if is_newest_first => (false, -time.timestamp_millis()),
        Some(time) => (false, time.timestamp_millis()),
        None => (true, 0),
    }
}

fn time_key(item: &FolioItem, sort: FileTreeSortMode) -> Moment {
    match sort {
        FileTreeSortMode::NameAsc | FileTreeSortMode::NameDesc => (false, 0),
        FileTreeSortMode::ModifiedDesc => moment(item.updated.as_deref(), true),
        FileTreeSortMode::ModifiedAsc => moment(item.updated.as_deref(), false),
        FileTreeSortMode::CreatedDesc => moment(item.created.as_deref(), true),
        FileTreeSortMode::CreatedAsc => moment(item.created.as_deref(), false),
    }
}

pub fn sort_items(items: &mut [Arc<FolioItem>], sort: FileTreeSortMode, pinned: &[String]) {
    let ranks: HashMap<&str, usize> = pinned
        .iter()
        .enumerate()
        .map(|(rank, path)| (path.as_str(), rank))
        .collect();
    let rank = |item: &FolioItem| ranks.get(item.note_path.as_str()).copied();
    let rank = |item: &FolioItem| rank(item).unwrap_or(usize::MAX);
    match sort {
        FileTreeSortMode::NameDesc => {
            items.sort_by_cached_key(|item| (rank(item), Reverse(name_of(item))));
        }
        _ => items.sort_by_cached_key(|item| (rank(item), time_key(item, sort), name_of(item))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, updated: Option<&str>) -> Arc<FolioItem> {
        Arc::new(FolioItem {
            note_path: path.into(),
            title: path.trim_end_matches(".md").into(),
            preview: String::new(),
            updated: updated.map(Into::into),
            created: None,
            tags: Vec::new(),
            people: Vec::new(),
            status: None,
            is_markdown: true,
        })
    }

    fn sorted(sort: FileTreeSortMode, pinned: &[&str]) -> Vec<String> {
        let mut items = vec![
            item("beta.md", Some("2026-03-01T10:00:00Z")),
            item("Alpha.md", Some("2026-01-01T10:00:00Z")),
            item("gamma.md", None),
            item("Delta.md", Some("2026-02-01T10:00:00Z")),
        ];
        let pinned: Vec<String> = pinned.iter().map(ToString::to_string).collect();
        sort_items(&mut items, sort, &pinned);
        items.iter().map(|item| item.title.clone()).collect()
    }

    #[test]
    fn names_ignore_case_and_run_both_ways() {
        let names = sorted(FileTreeSortMode::NameAsc, &[]);
        assert_eq!(names, ["Alpha", "beta", "Delta", "gamma"]);
        let names = sorted(FileTreeSortMode::NameDesc, &[]);
        assert_eq!(names, ["gamma", "Delta", "beta", "Alpha"]);
    }

    #[test]
    fn notes_without_a_date_come_last() {
        let newest = sorted(FileTreeSortMode::ModifiedDesc, &[]);
        assert_eq!(newest, ["beta", "Delta", "Alpha", "gamma"]);
        let oldest = sorted(FileTreeSortMode::ModifiedAsc, &[]);
        assert_eq!(oldest, ["Alpha", "Delta", "beta", "gamma"]);
    }

    #[test]
    fn pinned_notes_keep_their_own_order_on_top() {
        let names = sorted(FileTreeSortMode::NameAsc, &["gamma.md", "beta.md"]);
        assert_eq!(names, ["gamma", "beta", "Alpha", "Delta"]);
    }
}
