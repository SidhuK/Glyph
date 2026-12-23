use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDate;
use indexmap::IndexMap;

use super::{is_inside, with_files, HomeView};
use crate::activity::{activity_days, ActivityDays, DaySpan};
use crate::file_tree_appearance::types::FileTreeAppearance;
use crate::folio::FolioItem;
use crate::index::types::NoteActivityItem;
use crate::rel_path::{basename, parent_dir};
use crate::text_color::TextColor;

type Appearance = BTreeMap<String, FileTreeAppearance>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeFolder {
    pub path: String,
    pub name: String,
    pub color: Option<TextColor>,
    pub icon: Option<String>,
    pub note_paths: Vec<String>,
}

pub struct HomeActivityInput<'a> {
    pub view: &'a HomeView,
    pub span: Option<DaySpan>,
    pub glance: Option<&'a str>,
    pub all_notes: &'a [NoteActivityItem],
    pub found_notes: &'a [NoteActivityItem],
    pub files: &'a [Arc<FolioItem>],
    pub appearance: &'a Appearance,
    pub daily_notes_folder: Option<&'a str>,
    pub shows_folders: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HomeActivity {
    pub folders: Vec<HomeFolder>,
    pub folder_counts: HashMap<String, usize>,
    pub count: usize,
    pub span_paths: Option<HashSet<String>>,
    pub focus: Option<String>,
    pub tray_days: ActivityDays,
}

pub fn child_folder_of<'a>(path: &'a str, parent: Option<&str>) -> Option<&'a str> {
    if !is_inside(path, parent) {
        return None;
    }
    let start = parent.map_or(0, |parent| parent.len() + 1);
    path[start..].find('/').map(|slash| &path[..start + slash])
}

pub fn folders_above(place: &str) -> Vec<&str> {
    let mut folders = Vec::new();
    let mut parent = parent_dir(place);
    while !parent.is_empty() {
        folders.push(parent);
        parent = parent_dir(parent);
    }
    folders.reverse();
    folders
}

pub fn folder_color(path: &str, appearance: &Appearance) -> Option<TextColor> {
    let mut folders = folders_above(path);
    folders.push(path);
    folders.into_iter().rev().find_map(|folder| {
        let color = appearance.get(folder)?.color.as_deref()?;
        TextColor::parse(color)
    })
}

pub fn home_folders<'a>(
    note_paths: impl IntoIterator<Item = &'a str>,
    appearance: &Appearance,
    parent: Option<&str>,
) -> Vec<HomeFolder> {
    let mut by_path: IndexMap<&str, Vec<String>> = IndexMap::new();
    for note_path in note_paths {
        if let Some(folder) = child_folder_of(note_path, parent) {
            by_path
                .entry(folder)
                .or_default()
                .push(note_path.to_string());
        }
    }
    by_path
        .into_iter()
        .map(|(path, note_paths)| HomeFolder {
            path: path.to_string(),
            name: basename(path).to_string(),
            color: folder_color(path, appearance),
            icon: appearance.get(path).and_then(|entry| entry.icon.clone()),
            note_paths,
        })
        .collect()
}

pub fn home_activity(input: HomeActivityInput) -> HomeActivity {
    let place = input.view.place.as_deref();
    let files = if input.view.is_filtered() {
        &[]
    } else {
        input.files
    };
    let found = with_files(input.found_notes, files);
    let folders = if !input.shows_folders {
        Vec::new()
    } else if place.is_none() {
        let all = with_files(input.all_notes, input.files);
        let paths = all.iter().map(|item| item.note_path.as_str());
        home_folders(paths, input.appearance, None)
    } else {
        let paths = found.iter().map(|item| item.note_path.as_str());
        home_folders(paths, input.appearance, place)
    };
    let days = activity_days(&found, input.daily_notes_folder);
    let span_paths: Option<HashSet<String>> = input
        .span
        .map(|span| span.note_paths(&days).into_iter().collect());
    let mut folder_counts = HashMap::new();
    let mut count = 0;
    for item in &found {
        let path = item.note_path.as_str();
        if span_paths
            .as_ref()
            .is_some_and(|paths| !paths.contains(path))
        {
            continue;
        }
        count += usize::from(is_inside(path, place));
        if let Some(folder) = child_folder_of(path, place) {
            *folder_counts.entry(folder.to_string()).or_default() += 1;
        }
    }
    let focus = input
        .glance
        .filter(|glance| folders.iter().any(|folder| folder.path == *glance))
        .or(place)
        .map(str::to_string);
    let tray_days = match focus.as_deref() {
        None => days,
        focus => activity_days(
            found
                .iter()
                .filter(|item| is_inside(&item.note_path, focus)),
            input.daily_notes_folder,
        ),
    };
    HomeActivity {
        folders,
        folder_counts,
        count,
        span_paths,
        focus,
        tray_days,
    }
}

impl HomeActivity {
    pub fn has_activity_on(&self, date: NaiveDate) -> bool {
        self.tray_days.contains_key(&date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, day: &str) -> NoteActivityItem {
        NoteActivityItem {
            note_path: path.to_string(),
            created: format!("{day}T12:00:00"),
            updated: format!("{day}T12:00:00"),
        }
    }

    #[test]
    fn groups_notes_into_the_folders_of_a_place() {
        let notes = [
            item("Work/Plans/a.md", "2026-08-03"),
            item("Work/b.md", "2026-08-02"),
            item("Home/c.md", "2026-08-01"),
            item("d.md", "2026-08-01"),
        ];
        let appearance = Appearance::from([(
            "Work".to_string(),
            FileTreeAppearance {
                color: Some("blue".to_string()),
                icon: Some("briefcase".to_string()),
            },
        )]);
        let view = HomeView {
            place: Some("Work".to_string()),
            ..HomeView::default()
        };
        let input = |view| HomeActivityInput {
            view,
            span: None,
            glance: Some("Home"),
            all_notes: &notes,
            found_notes: &notes,
            files: &[],
            appearance: &appearance,
            daily_notes_folder: None,
            shows_folders: true,
        };
        let whole_space = HomeView::default();
        let everything = home_activity(input(&whole_space));
        let names: Vec<&str> = everything
            .folders
            .iter()
            .map(|folder| folder.name.as_str())
            .collect();
        assert_eq!(names, ["Work", "Home"]);
        assert_eq!(everything.count, 4);
        assert_eq!(everything.folder_counts["Work"], 2);
        assert_eq!(everything.focus.as_deref(), Some("Home"));
        assert_eq!(everything.tray_days.len(), 1);

        let work = home_activity(input(&view));
        assert_eq!(work.folders[0].path, "Work/Plans");
        assert_eq!(work.folders[0].color, Some(TextColor::Blue));
        assert_eq!(work.folders[0].icon, None);
        assert_eq!((work.count, work.focus.as_deref()), (2, Some("Work")));
        assert_eq!(folders_above("A/B/C"), ["A", "A/B"]);
    }

    #[test]
    fn a_day_span_limits_the_counts() {
        let notes = [
            item("Work/a.md", "2026-08-03"),
            item("Work/b.md", "2026-07-02"),
        ];
        let day = crate::dates::parse_iso_date("2026-08-03").unwrap();
        let activity = home_activity(HomeActivityInput {
            view: &HomeView::default(),
            span: Some(DaySpan::month_of(day)),
            glance: None,
            all_notes: &notes,
            found_notes: &notes,
            files: &[],
            appearance: &Appearance::new(),
            daily_notes_folder: None,
            shows_folders: true,
        });
        assert_eq!(activity.count, 1);
        assert_eq!(activity.folders[0].note_paths.len(), 2);
        assert!(activity.has_activity_on(day));
    }
}
