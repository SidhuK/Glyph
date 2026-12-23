use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, LazyLock},
};

use glyph_core::{
    Core,
    activity::DaySpan,
    api::all_docs_activity,
    file_tree_appearance::types::FileTreeAppearance,
    folio::{FolioItem, FolioScope},
    home::{
        HomeActivity, HomeActivityInput, HomeCardsInput, HomeView, home_activity, home_cards,
        measure_preview,
    },
    index::types::NoteActivityItem,
};
use gpui::SharedString;
use regex::Regex;

pub(super) const SHEETS: usize = 2;

static PAPER_MARKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[#>\-*\s]+|\[[ xX]\]\s").expect("the paper pattern compiles")
});

pub(super) type Appearance = Arc<BTreeMap<String, FileTreeAppearance>>;
type Records = Arc<Vec<NoteActivityItem>>;
type RecordKey = (Option<String>, Option<String>, Option<String>);

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Request {
    pub scope: FolioScope,
    pub span: Option<DaySpan>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Setup {
    pub templates_folder: Option<String>,
    pub daily_notes_folder: Option<String>,
    pub appearance: Appearance,
    pub shows_folders: bool,
}

#[derive(Clone, Default)]
pub(super) struct Dated {
    by_filter: Vec<(RecordKey, Records)>,
}

#[derive(Clone, Default)]
pub(super) struct NewestNotes {
    pub notes: Vec<Arc<FolioItem>>,
    pub files: Vec<Arc<FolioItem>>,
}

#[derive(Default)]
pub(super) struct Cards {
    pub notes: Vec<Arc<FolioItem>>,
    pub lengths: Vec<Vec<usize>>,
    pub sheets: HashMap<String, SharedString>,
    pub has_more: bool,
}

pub(super) struct Scene {
    pub request: Request,
    pub view: HomeView,
    pub activity: Arc<HomeActivity>,
    pub cards: Arc<Cards>,
}

pub(super) struct Listed {
    pub notes: Vec<Arc<FolioItem>>,
    pub has_more: bool,
}

fn paper_text(preview: &str) -> SharedString {
    PAPER_MARKS.replace_all(preview, "").into_owned().into()
}

impl Dated {
    fn read(&mut self, core: &Core, window: &str, key: RecordKey) -> Result<Records, String> {
        if let Some((_, known)) = self.by_filter.iter().find(|(known, _)| *known == key) {
            return Ok(known.clone());
        }
        let (tag, person, hidden) = key.clone();
        let records = Arc::new(all_docs_activity(core, window, tag, person, hidden)?);
        self.by_filter.push((key, records.clone()));
        Ok(records)
    }
}

pub(super) struct ActivityRead {
    pub request: Request,
    pub glance: Option<String>,
    pub setup: Setup,
    pub newest: NewestNotes,
    pub dated: Dated,
}

impl ActivityRead {
    pub fn run(mut self, core: &Core, window: &str) -> Result<(Dated, HomeActivity), String> {
        let view = HomeView::of(&self.request.scope);
        let templates = self.setup.templates_folder.as_deref();
        let whole = (None, None, templates.map(str::to_owned));
        let hidden = view.hidden_templates(templates).map(str::to_owned);
        let found = (view.tag.clone(), view.person.clone(), hidden);
        let all_notes = self.dated.read(core, window, whole.clone())?;
        let found_notes = self.dated.read(core, window, found.clone())?;
        self.dated
            .by_filter
            .retain(|(key, _)| *key == whole || *key == found);
        let activity = home_activity(HomeActivityInput {
            view: &view,
            span: self.request.span,
            glance: self.glance.as_deref(),
            all_notes: &all_notes,
            found_notes: &found_notes,
            files: &self.newest.files,
            appearance: &self.setup.appearance,
            daily_notes_folder: self.setup.daily_notes_folder.as_deref(),
            shows_folders: self.setup.shows_folders,
        });
        Ok((self.dated, activity))
    }
}

impl Cards {
    pub fn arrange(
        view: &HomeView,
        activity: &HomeActivity,
        newest: &NewestNotes,
        listed: Listed,
        templates_folder: Option<&str>,
    ) -> Self {
        let notes = home_cards(HomeCardsInput {
            view,
            span_paths: activity.span_paths.as_ref(),
            notes: &listed.notes,
            has_older_notes: listed.has_more,
            files: &newest.files,
            templates_folder,
        });
        let known: HashMap<&str, &str> = newest
            .notes
            .iter()
            .chain(&listed.notes)
            .map(|note| (note.note_path.as_str(), note.preview.as_str()))
            .collect();
        let sheets = activity
            .folders
            .iter()
            .flat_map(|folder| folder.note_paths.iter().take(SHEETS))
            .filter_map(|path| Some((path.clone(), paper_text(known.get(path.as_str())?))))
            .collect();
        Self {
            lengths: notes
                .iter()
                .map(|note| measure_preview(&note.preview))
                .collect(),
            notes,
            sheets,
            has_more: listed.has_more,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_shows_words_without_their_marks() {
        let text = paper_text("# Title\n- [ ] milk\n> quoted\nplain - text");
        assert_eq!(text, "Title\nmilk\nquoted\nplain - text");
    }
}
