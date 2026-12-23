use std::sync::Arc;

use glyph_core::{
    Core,
    api::{databases_status_colors_get, folio_files, folio_note_count, folio_notes_page},
    folio::{FolioFiles, FolioItem, FolioQuery, folio_items},
    templates::is_in_templates_folder,
};

use super::{order::sort_items, status_colors::StatusColors};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListedFiles {
    #[default]
    None,
    Canvases,
    All,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteQuery {
    pub notes: FolioQuery,
    pub files: ListedFiles,
    pub templates_folder: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NoteItems {
    pub query: NoteQuery,
    pub notes: Vec<Arc<FolioItem>>,
    pub files: Arc<FolioFiles>,
    pub items: Vec<Arc<FolioItem>>,
    pub count: Option<u32>,
    pub read_at: i64,
    pub status_colors: StatusColors,
    pages: usize,
    next_offset: Option<usize>,
}

impl NoteQuery {
    fn hidden_templates(&self) -> Option<&str> {
        self.notes
            .scope
            .hidden_templates(self.templates_folder.as_deref())
    }

    fn read_files(&self, core: &Core, window: &str) -> Result<FolioFiles, String> {
        match self.files {
            ListedFiles::None => Ok(FolioFiles::default()),
            ListedFiles::Canvases => folio_files(core, window, &self.notes.scope, false),
            ListedFiles::All => folio_files(core, window, &self.notes.scope, true),
        }
    }

    pub fn has_same_files(&self, other: &Self) -> bool {
        self.files == other.files && self.notes.scope == other.notes.scope
    }
}

impl NoteItems {
    pub fn has_more(&self) -> bool {
        self.next_offset.is_some()
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    fn read_page(&mut self, core: &Core, window: &str, offset: usize) -> Result<(), String> {
        let page = folio_notes_page(core, window, &self.query.notes, offset)?;
        self.notes.extend(page.items);
        self.next_offset = page.next_offset;
        self.pages += 1;
        Ok(())
    }

    fn arrange(mut self) -> Self {
        let query = &self.query;
        let hidden = query.hidden_templates();
        let text = &query.notes.text;
        let mut items = folio_items(&self.notes, &self.files.items, text, hidden);
        sort_items(&mut items, query.notes.sort, &query.notes.pinned_paths);
        self.items = items;
        self.read_at = chrono::Utc::now().timestamp_millis();
        self
    }

    pub fn read(
        core: &Core,
        window: &str,
        query: NoteQuery,
        pages: usize,
        files: Option<Arc<FolioFiles>>,
    ) -> Result<Self, String> {
        let files = match files {
            Some(files) => files,
            None => Arc::new(query.read_files(core, window)?),
        };
        let hidden = query.hidden_templates();
        let visible_files = files
            .items
            .iter()
            .filter(|file| !is_in_templates_folder(&file.note_path, hidden))
            .count();
        let templates = query.templates_folder.as_deref();
        let notes = folio_note_count(core, window, &query.notes.scope, templates)?;
        let count = (!files.truncated).then_some(notes + visible_files as u32);
        let mut items = Self {
            query,
            files,
            count,
            status_colors: StatusColors(databases_status_colors_get(core, window)?),
            ..Self::default()
        };
        items.read_page(core, window, 0)?;
        while items.pages < pages {
            let Some(offset) = items.next_offset else {
                break;
            };
            items.read_page(core, window, offset)?;
        }
        Ok(items.arrange())
    }

    pub fn read_more(mut self, core: &Core, window: &str) -> Result<Self, String> {
        if let Some(offset) = self.next_offset {
            self.read_page(core, window, offset)?;
        }
        Ok(self.arrange())
    }
}
