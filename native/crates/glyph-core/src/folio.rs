use std::sync::Arc;

use indexmap::IndexMap;

use crate::index::commands::{all_docs_count, all_docs_list, AllDocsItem, AllDocsRequest};
use crate::note_properties::tags::tag_label;
use crate::rel_path::{basename, display_name_from_path, is_excalidraw_path, normalize_rel_path};
use crate::settings::FileTreeSortMode;
use crate::space_fs::list::space_list_non_markdown_files;
use crate::space_fs::types::FsEntry;
use crate::templates::is_in_templates_folder;
use crate::workspace::{is_notes_home, ARCHIVE_TAB_ID, INBOX_TAB_ID};
use crate::Core;

pub const FOLIO_PAGE_SIZE: usize = 200;
pub const FOLIO_FILE_LIMIT: u32 = 5_000;
const COUNT_LABEL_LIMIT: u32 = 2_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FolioScope {
    #[default]
    All,
    Folder(String),
    Tag(String),
    Person(String),
    Archive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolioCollection {
    Inbox,
    Archive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolioItem {
    pub note_path: String,
    pub title: String,
    pub preview: String,
    pub updated: Option<String>,
    pub created: Option<String>,
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub status: Option<String>,
    pub is_markdown: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FolioPage {
    pub items: Vec<Arc<FolioItem>>,
    pub next_offset: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct FolioFiles {
    pub items: Vec<Arc<FolioItem>>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolioQuery {
    pub scope: FolioScope,
    pub sort: FileTreeSortMode,
    pub text: String,
    pub pinned_paths: Vec<String>,
    pub paths: Option<Vec<String>>,
}

impl FolioScope {
    pub fn name(&self) -> Option<String> {
        match self {
            Self::Folder(folder) if !folder.is_empty() => Some(basename(folder).to_string()),
            Self::Tag(tag) => Some(tag_label(tag)),
            Self::Person(handle) => {
                Some(format!("@{}", handle.strip_prefix('@').unwrap_or(handle)))
            }
            Self::All | Self::Folder(_) | Self::Archive => None,
        }
    }

    pub fn folder(&self) -> Option<String> {
        match self {
            Self::Folder(folder) => {
                Some(normalize_rel_path(folder)).filter(|folder| !folder.is_empty())
            }
            _ => None,
        }
    }

    pub fn tag(&self) -> Option<String> {
        match self {
            Self::Tag(tag) => Some(tag.trim().trim_start_matches('#').to_lowercase()),
            _ => None,
        }
    }

    pub fn person(&self) -> Option<String> {
        match self {
            Self::Person(handle) => Some(handle.trim().trim_start_matches('@').to_lowercase()),
            _ => None,
        }
    }

    pub fn lists_files(&self) -> bool {
        matches!(self, Self::All | Self::Folder(_))
    }

    pub fn hidden_templates<'a>(&self, templates_folder: Option<&'a str>) -> Option<&'a str> {
        templates_folder.filter(|_| !matches!(self, Self::Folder(_)))
    }

    fn is_archive(&self) -> Option<bool> {
        matches!(self, Self::Archive).then_some(true)
    }
}

impl From<AllDocsItem> for FolioItem {
    fn from(note: AllDocsItem) -> Self {
        Self {
            note_path: normalize_rel_path(&note.note_path),
            title: note.title,
            preview: note.preview,
            updated: Some(note.updated).filter(|time| !time.is_empty()),
            created: Some(note.created).filter(|time| !time.is_empty()),
            tags: note.tags,
            people: note.people,
            status: note.status,
            is_markdown: true,
        }
    }
}

impl From<FsEntry> for FolioItem {
    fn from(entry: FsEntry) -> Self {
        let title = if entry.is_markdown {
            display_name_from_path(&entry.rel_path)
        } else {
            basename(&entry.rel_path)
        };
        Self {
            title: title.to_string(),
            note_path: normalize_rel_path(&entry.rel_path),
            preview: String::new(),
            updated: entry.updated,
            created: entry.created,
            tags: Vec::new(),
            people: Vec::new(),
            status: None,
            is_markdown: entry.is_markdown,
        }
    }
}

impl FolioItem {
    fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || format!("{} {}", self.title, self.note_path)
                .to_lowercase()
                .contains(query)
    }
}

pub fn folio_notes_page(
    core: &Core,
    window: &str,
    query: &FolioQuery,
    offset: usize,
) -> Result<FolioPage, String> {
    let text = query.text.trim();
    let request = AllDocsRequest {
        limit: Some(FOLIO_PAGE_SIZE as u32 + 1),
        offset: Some(offset as u32),
        folder_prefix: query.scope.folder(),
        tag: query.scope.tag(),
        person: query.scope.person(),
        sort: Some(query.sort),
        query: (!text.is_empty()).then(|| text.to_string()),
        pinned_paths: query.pinned_paths.clone(),
        paths: query.paths.clone(),
        archived: query.scope.is_archive(),
    };
    let mut notes = all_docs_list(core, window, request)?;
    let has_more = notes.len() > FOLIO_PAGE_SIZE;
    notes.truncate(FOLIO_PAGE_SIZE);
    Ok(FolioPage {
        next_offset: has_more.then_some(offset + notes.len()),
        items: notes
            .into_iter()
            .map(FolioItem::from)
            .map(Arc::new)
            .collect(),
    })
}

pub fn folio_files(
    core: &Core,
    window: &str,
    scope: &FolioScope,
    show_non_markdown_files: bool,
) -> Result<FolioFiles, String> {
    if !scope.lists_files() {
        return Ok(FolioFiles::default());
    }
    let list = space_list_non_markdown_files(core, window, scope.folder(), Some(FOLIO_FILE_LIMIT))?;
    Ok(FolioFiles {
        items: list
            .files
            .into_iter()
            .filter(|file| show_non_markdown_files || is_excalidraw_path(&file.rel_path))
            .map(FolioItem::from)
            .map(Arc::new)
            .collect(),
        truncated: list.truncated,
    })
}

pub fn folio_note_count(
    core: &Core,
    window: &str,
    scope: &FolioScope,
    templates_folder: Option<&str>,
) -> Result<u32, String> {
    all_docs_count(
        core,
        window,
        scope.folder(),
        scope.hidden_templates(templates_folder).map(str::to_string),
        scope.tag(),
        scope.person(),
        scope.is_archive(),
    )
}

pub fn folio_items(
    notes: &[Arc<FolioItem>],
    files: &[Arc<FolioItem>],
    query: &str,
    hidden_templates: Option<&str>,
) -> Vec<Arc<FolioItem>> {
    let query = query.trim().to_lowercase();
    let mut items: IndexMap<&str, &Arc<FolioItem>> = IndexMap::new();
    for note in notes {
        items.insert(&note.note_path, note);
    }
    for file in files.iter().filter(|file| file.matches(&query)) {
        items.entry(&file.note_path).or_insert(file);
    }
    items
        .into_values()
        .filter(|item| {
            !item.note_path.is_empty() && !is_in_templates_folder(&item.note_path, hidden_templates)
        })
        .cloned()
        .collect()
}

pub fn note_count_label(count: u32) -> Option<String> {
    match count {
        0 => None,
        count if count > COUNT_LABEL_LIMIT => Some(format!("{COUNT_LABEL_LIMIT}+")),
        count => Some(count.to_string()),
    }
}

pub fn folio_collection_for_tab(
    tab_target: Option<&str>,
    previous: Option<FolioCollection>,
) -> Option<FolioCollection> {
    match tab_target {
        Some(INBOX_TAB_ID) => Some(FolioCollection::Inbox),
        Some(ARCHIVE_TAB_ID) => Some(FolioCollection::Archive),
        target if is_notes_home(target, true) => None,
        _ => previous,
    }
}

pub fn folio_list_scope(
    scope: &FolioScope,
    collection: Option<FolioCollection>,
    default_note_folder: Option<&str>,
    is_archive_enabled: bool,
) -> FolioScope {
    match (collection, default_note_folder) {
        (Some(FolioCollection::Inbox), Some(folder)) if !folder.is_empty() => {
            FolioScope::Folder(folder.to_string())
        }
        (Some(FolioCollection::Archive), _) if is_archive_enabled => FolioScope::Archive,
        _ => scope.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{index_rebuild, space_write_text};
    use crate::test_support::TestCore;

    #[test]
    fn names_scopes_and_picks_the_browsed_collection() {
        assert_eq!(FolioScope::Folder("A/B".into()).name(), Some("B".into()));
        assert_eq!(
            FolioScope::Person("@ada".into()).name(),
            Some("@ada".into())
        );
        assert_eq!(FolioScope::Tag("work".into()).name(), Some("#work".into()));
        assert_eq!(FolioScope::All.name(), None);
        let inbox = folio_collection_for_tab(Some(INBOX_TAB_ID), None);
        assert_eq!(folio_collection_for_tab(Some("a.md"), inbox), inbox);
        assert_eq!(folio_collection_for_tab(None, inbox), None);
        let scope = |collection, enabled| {
            folio_list_scope(&FolioScope::All, collection, Some("Inbox"), enabled)
        };
        assert_eq!(scope(inbox, false), FolioScope::Folder("Inbox".into()));
        let archive = Some(FolioCollection::Archive);
        assert_eq!(scope(archive, true), FolioScope::Archive);
        assert_eq!(scope(archive, false), FolioScope::All);
        assert_eq!(note_count_label(2_001), Some("2000+".into()));
    }

    #[test]
    fn lists_notes_and_files_together_without_templates() {
        let core = TestCore::new();
        let root = core.open_space("main");
        for (path, text) in [
            ("Work/plan.md", "Plan #work"),
            ("Templates/t.md", "Template #work"),
        ] {
            space_write_text(&core, "main", path.into(), text.into(), None).unwrap();
        }
        std::fs::write(root.join("Work/board.excalidraw"), "{}").unwrap();
        std::fs::write(root.join("Work/data.csv"), "a").unwrap();
        index_rebuild(&core, "main").unwrap();
        let scope = FolioScope::Folder("Work".into());
        let query = FolioQuery {
            scope: scope.clone(),
            ..FolioQuery::default()
        };
        let page = folio_notes_page(&core, "main", &query, 0).unwrap();
        assert_eq!(page.next_offset, None);
        let files = folio_files(&core, "main", &scope, false).unwrap();
        let paths = |items: Vec<Arc<FolioItem>>| -> Vec<String> {
            items.iter().map(|item| item.note_path.clone()).collect()
        };
        assert_eq!(
            paths(folio_items(&page.items, &files.items, "", None)),
            ["Work/plan.md", "Work/board.excalidraw"]
        );
        assert_eq!(
            paths(folio_items(&[], &files.items, "BOARD", None)),
            ["Work/board.excalidraw"]
        );
        let tag = FolioScope::Tag("#Work".into());
        assert_eq!(folio_note_count(&core, "main", &tag, None).unwrap(), 2);
        assert_eq!(
            folio_note_count(&core, "main", &tag, Some("Templates")).unwrap(),
            1
        );
    }
}
