use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use super::{is_inside, HomeView};
use crate::folio::FolioItem;
use crate::templates::is_in_templates_folder;

pub struct HomeCardsInput<'a> {
    pub view: &'a HomeView,
    pub span_paths: Option<&'a HashSet<String>>,
    pub notes: &'a [Arc<FolioItem>],
    pub has_older_notes: bool,
    pub files: &'a [Arc<FolioItem>],
    pub templates_folder: Option<&'a str>,
}

pub fn home_cards(input: HomeCardsInput) -> Vec<Arc<FolioItem>> {
    let hidden = input.view.hidden_templates(input.templates_folder);
    let is_in_span = |path: &str| input.span_paths.is_none_or(|paths| paths.contains(path));
    let settled_after = input
        .notes
        .last()
        .filter(|_| input.has_older_notes)
        .map_or(0, |note| note.updated_ms());
    let mut cards: Vec<Arc<FolioItem>> = input
        .notes
        .iter()
        .filter(|note| {
            input.view.matches(note)
                && is_in_span(&note.note_path)
                && !is_in_templates_folder(&note.note_path, hidden)
        })
        .cloned()
        .collect();
    let note_count = cards.len();
    if !input.view.is_filtered() {
        cards.extend(
            input
                .files
                .iter()
                .filter(|file| {
                    is_inside(&file.note_path, input.view.place.as_deref())
                        && is_in_span(&file.note_path)
                        && file.updated_ms() >= settled_after
                })
                .cloned(),
        );
    }
    if cards.len() > note_count {
        cards.sort_by_cached_key(|card| Reverse(card.updated_ms()));
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, updated: &str) -> Arc<FolioItem> {
        Arc::new(FolioItem {
            note_path: path.to_string(),
            title: path.to_string(),
            preview: String::new(),
            updated: Some(format!("{updated}T12:00:00")),
            created: None,
            tags: Vec::new(),
            people: Vec::new(),
            status: None,
            is_markdown: path.ends_with(".md"),
        })
    }

    #[test]
    fn files_wait_until_the_notes_around_them_are_loaded() {
        let notes = [
            item("a.md", "2026-08-05"),
            item("Templates/t.md", "2026-08-04"),
            item("b.md", "2026-08-03"),
        ];
        let files = [
            item("new.excalidraw", "2026-08-04"),
            item("old.excalidraw", "2026-08-01"),
        ];
        let paths = |has_older_notes| -> Vec<String> {
            home_cards(HomeCardsInput {
                view: &HomeView::default(),
                span_paths: None,
                notes: &notes,
                has_older_notes,
                files: &files,
                templates_folder: Some("Templates"),
            })
            .iter()
            .map(|card| card.note_path.clone())
            .collect()
        };
        assert_eq!(paths(true), ["a.md", "new.excalidraw", "b.md"]);
        assert_eq!(
            paths(false),
            ["a.md", "new.excalidraw", "b.md", "old.excalidraw"]
        );
    }
}
