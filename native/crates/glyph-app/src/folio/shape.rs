use glyph_core::{
    folio::FolioItem,
    settings::{FolioArea, FolioDetail, FolioVisibility},
};

use super::source::Source;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RowShape {
    Full,
    Text { has_meta: bool },
    Meta,
    Line,
}

impl RowShape {
    pub fn of(item: &FolioItem, source: &Source, visibility: &FolioVisibility) -> Self {
        if !item.is_markdown {
            return Self::Line;
        }
        let shows = |detail| visibility.shows(FolioArea::List, detail);
        let shows_date = shows(FolioDetail::Date);
        let has_meta = shows_date
            || shows(FolioDetail::Tags) && !item.tags.is_empty()
            || shows(FolioDetail::Folder) && source.shows_folder_of(&item.note_path);
        match (shows(FolioDetail::Preview), has_meta) {
            (true, _) if shows_date => Self::Full,
            (true, has_meta) => Self::Text { has_meta },
            (false, true) => Self::Meta,
            (false, false) => Self::Line,
        }
    }

    pub fn has_meta(self) -> bool {
        match self {
            Self::Full | Self::Meta => true,
            Self::Text { has_meta } => has_meta,
            Self::Line => false,
        }
    }

    pub fn has_preview(self) -> bool {
        matches!(self, Self::Full | Self::Text { .. })
    }

    pub fn cover_rems(self) -> f32 {
        match self {
            Self::Full | Self::Text { .. } => 3.5,
            Self::Meta => 2.5,
            Self::Line => 1.375,
        }
    }
}
