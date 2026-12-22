use std::collections::{BTreeSet, HashMap};

use glyph_core::{
    Core,
    api::{space_dir_children_summary, space_list_dir},
    rel_path::parent_dir,
    text_order::compare_alphabetic,
};

const FOLDER_LIMIT: u32 = 5000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectionFolder {
    pub path: String,
    pub note_count: u32,
}

pub fn load_folders(core: &Core, window: &str) -> Result<Vec<CollectionFolder>, String> {
    let dirs = space_list_dir(
        core,
        window,
        None,
        Some(true),
        Some(true),
        Some(FOLDER_LIMIT),
    )?;
    if dirs.is_empty() {
        return Ok(Vec::new());
    }
    let parents: BTreeSet<String> = dirs
        .iter()
        .map(|dir| parent_dir(&dir.rel_path).to_owned())
        .collect();
    let summaries = space_dir_children_summary(core, window, parents.into_iter().collect())?;
    let counts: HashMap<String, u32> = summaries
        .into_iter()
        .map(|summary| (summary.dir_rel_path, summary.total_files_recursive))
        .collect();
    let mut folders: Vec<_> = dirs
        .into_iter()
        .map(|dir| CollectionFolder {
            note_count: counts.get(&dir.rel_path).copied().unwrap_or_default(),
            path: dir.rel_path,
        })
        .collect();
    folders.sort_by(|left, right| compare_alphabetic(&left.path, &right.path));
    Ok(folders)
}

pub fn busiest_folder(folders: &[CollectionFolder]) -> Option<&str> {
    let mut busiest: Option<&CollectionFolder> = None;
    for folder in folders {
        if busiest.is_none_or(|known| folder.note_count > known.note_count) {
            busiest = Some(folder);
        }
    }
    busiest.map(|folder| folder.path.as_str())
}

pub fn folder_label(path: &str) -> String {
    let parts: Vec<_> = path.split('/').filter(|part| !part.is_empty()).collect();
    parts.join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_the_busiest_folders_is_suggested() {
        let folder = |path: &str, note_count| CollectionFolder {
            path: path.to_owned(),
            note_count,
        };
        let folders = [folder("a", 2), folder("a/b", 5), folder("c", 5)];
        assert_eq!(busiest_folder(&folders), Some("a/b"));
        assert_eq!(busiest_folder(&[]), None);
        assert_eq!(folder_label("a/b"), "a / b");
    }
}
