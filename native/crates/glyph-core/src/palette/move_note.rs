use std::collections::BTreeMap;

use super::{PaletteResult, PaletteResultKind, PaletteTarget};
use crate::rel_path::{basename, display_folder_from_path, parent_dir};
use crate::space_fs::types::FsEntry;
use crate::text_order::compare_alphabetic;
use crate::ui_text::UiText;

const MOVE_RESULT_LIMIT: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveFolder {
    pub path: String,
    pub note_count: usize,
}

pub fn move_folders(entries: &[FsEntry]) -> Vec<MoveFolder> {
    let mut counts = BTreeMap::from([("", 0)]);
    for entry in entries {
        if entry.kind == "dir" {
            counts.entry(&entry.rel_path).or_default();
        } else if entry.is_markdown {
            *counts.entry(parent_dir(&entry.rel_path)).or_default() += 1;
        }
    }
    let mut folders: Vec<MoveFolder> = counts
        .into_iter()
        .map(|(path, note_count)| MoveFolder {
            path: path.to_string(),
            note_count,
        })
        .collect();
    folders.sort_by(|left, right| {
        right
            .path
            .is_empty()
            .cmp(&left.path.is_empty())
            .then_with(|| compare_alphabetic(&left.path, &right.path))
    });
    folders
}

pub fn move_results(
    query: &str,
    source_path: &str,
    folders: &[MoveFolder],
    space_path: Option<&str>,
    text: &dyn UiText,
) -> Vec<PaletteResult> {
    let current_folder = parent_dir(source_path);
    let query = query.to_lowercase();
    let space_name = space_path.map(basename).unwrap_or_default();
    let label = |key: &str| text.text(&format!("shell:commandPalette.{key}"), &[]);
    let move_to = label("moveTo");
    let mut destinations = Vec::new();
    let mut current = Vec::new();
    for MoveFolder { path, note_count } in folders {
        let name = if path.is_empty() {
            label("spaceRoot")
        } else {
            basename(path).to_string()
        };
        let searchable = format!("{name} {path}").to_lowercase();
        if !query
            .split_whitespace()
            .all(|word| searchable.contains(word))
        {
            continue;
        }
        let parent = if path.is_empty() {
            space_name.to_string()
        } else {
            display_folder_from_path(path)
        };
        let mut row = PaletteResult::new(
            format!("destination:folder:{path}"),
            PaletteResultKind::Destination,
            PaletteTarget::MoveTo(path.clone()),
            name,
            move_to.clone(),
        );
        let full_folder = if path.is_empty() { space_name } else { path };
        row.full_folder = Some(full_folder.to_string()).filter(|folder| !folder.is_empty());
        if path == current_folder {
            row.is_enabled = false;
            row.description = Some(parent);
            row.group = Some(label("currentLocation"));
            row.trailing = Some(label("current"));
            current.push(row);
        } else if destinations.len() < MOVE_RESULT_LIMIT {
            let notes = text.text(
                "shell:commandPalette.noteCount",
                &[("count", note_count.to_string())],
            );
            row.description = Some(if parent.is_empty() {
                notes
            } else {
                format!("{parent} · {notes}")
            });
            row.group = Some(move_to.clone());
            destinations.push(row);
        }
    }
    let mut new_folder = PaletteResult::new(
        "destination:action:create-folder".to_string(),
        PaletteResultKind::Destination,
        PaletteTarget::CreateFolder,
        label("newFolder"),
        move_to.clone(),
    );
    new_folder.group = Some(move_to);
    destinations.push(new_folder);
    destinations.append(&mut current);
    destinations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_text::EnglishText;

    #[test]
    fn lists_destinations_then_the_current_folder() {
        let folder = |path: &str, note_count| MoveFolder {
            path: path.to_string(),
            note_count,
        };
        let folders = [folder("", 1), folder("Work", 2), folder("Work/Plans", 0)];
        let results =
            |query| move_results(query, "Work/a.md", &folders, Some("/x/Notes"), &EnglishText);
        let ids: Vec<String> = results("").into_iter().map(|row| row.id).collect();
        assert_eq!(
            ids,
            [
                "destination:folder:",
                "destination:folder:Work/Plans",
                "destination:action:create-folder",
                "destination:folder:Work",
            ]
        );
        let plans = &results("plans")[0];
        assert!(plans.description.as_deref().unwrap().starts_with("Work · "));
        assert!(!results("")[3].is_enabled);
    }
}
