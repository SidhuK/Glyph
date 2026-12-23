mod cards;
mod dates;
mod folders;
mod layout;

pub use cards::{home_cards, HomeCardsInput};
pub use dates::{home_note_age, home_note_title, HomeNoteAge};
pub use folders::{
    child_folder_of, folder_color, folders_above, home_activity, home_folders, HomeActivity,
    HomeActivityInput, HomeFolder,
};
pub use layout::{
    layout_cards, layout_shelf, measure_preview, CardContent, CardLayout, CardSpot, ShelfLayout,
    Spot, FOLDER_HEIGHT, FOLDER_PEEK, FOLDER_WIDTH, MAX_CARD_LINES,
};

use std::cmp::Reverse;
use std::sync::Arc;

use crate::dates::parse_timestamp;
use crate::folio::{FolioItem, FolioScope};
use crate::index::types::NoteActivityItem;
use crate::templates::is_in_templates_folder;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HomeView {
    pub place: Option<String>,
    pub tag: Option<String>,
    pub person: Option<String>,
}

impl HomeView {
    pub fn of(scope: &FolioScope) -> Self {
        Self {
            place: scope.folder(),
            tag: scope.tag(),
            person: scope.person(),
        }
    }

    pub fn hidden_templates<'a>(&self, templates_folder: Option<&'a str>) -> Option<&'a str> {
        let is_browsing_templates = self
            .place
            .as_deref()
            .is_some_and(|place| is_in_templates_folder(&format!("{place}/_"), templates_folder));
        templates_folder.filter(|_| !is_browsing_templates)
    }

    pub fn is_filtered(&self) -> bool {
        self.tag.is_some() || self.person.is_some()
    }

    fn matches(&self, note: &FolioItem) -> bool {
        is_inside(&note.note_path, self.place.as_deref())
            && self.tag.as_ref().is_none_or(|tag| note.tags.contains(tag))
            && self
                .person
                .as_ref()
                .is_none_or(|person| note.people.contains(person))
    }
}

pub fn is_inside(path: &str, folder: Option<&str>) -> bool {
    folder.is_none_or(|folder| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

fn time_ms(timestamp: &str) -> i64 {
    parse_timestamp(timestamp).map_or(0, |time| time.timestamp_millis())
}

impl FolioItem {
    pub fn updated_ms(&self) -> i64 {
        self.updated.as_deref().map_or(0, time_ms)
    }
}

fn with_files(notes: &[NoteActivityItem], files: &[Arc<FolioItem>]) -> Vec<NoteActivityItem> {
    let mut items = notes.to_vec();
    if files.is_empty() {
        return items;
    }
    items.extend(files.iter().filter_map(|file| {
        Some(NoteActivityItem {
            note_path: file.note_path.clone(),
            created: file.created.clone()?,
            updated: file.updated.clone()?,
        })
    }));
    items.sort_by_cached_key(|item| Reverse(time_ms(&item.updated)));
    items
}
