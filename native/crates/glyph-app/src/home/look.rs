use glyph_core::{
    api::AppSettings,
    folio::FolioItem,
    rel_path::parent_dir,
    settings::{FolioArea, FolioDetail},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CardLook {
    pub shows_preview: bool,
    pub shows_age: bool,
    pub shows_status: bool,
    pub shows_tasks: bool,
    shows_folder: bool,
}

impl CardLook {
    pub fn of(settings: &AppSettings) -> Self {
        let shown = |detail| {
            let visibility = &settings.ui.folio_visibility;
            visibility.shows(FolioArea::Card, detail)
        };
        Self {
            shows_preview: shown(FolioDetail::Preview),
            shows_age: shown(FolioDetail::Date),
            shows_status: shown(FolioDetail::Status),
            shows_tasks: shown(FolioDetail::TaskProgress) && settings.ui.show_task_progress_rings,
            shows_folder: shown(FolioDetail::Folder),
        }
    }

    pub fn folder_of<'a>(self, note: &'a FolioItem, place: Option<&str>) -> Option<&'a str> {
        let parent = parent_dir(&note.note_path);
        (self.shows_folder && !parent.is_empty() && Some(parent) != place).then_some(parent)
    }

    pub fn has_foot(self, note: &FolioItem, place: Option<&str>) -> bool {
        self.shows_age
            || self.folder_of(note, place).is_some()
            || self.shows_tasks && note.is_markdown
    }
}
