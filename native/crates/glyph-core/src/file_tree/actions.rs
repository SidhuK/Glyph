use super::names::{note_file_stem, unique_sibling_file_name, validate_folder_name};
use crate::file_tree_appearance::commands::{
    file_tree_appearance_delete_path, file_tree_appearance_rename_path,
};
use crate::open_edits::unsaved_copy_names;
use crate::rel_path::{
    basename, is_markdown_path, is_same_or_inside, join_rel_path, normalize_rel_path, parent_dir,
};
use crate::space_fs::link_rewrite::LinkRewriteResult;
use crate::space_fs::list::space_list_dir;
use crate::space_fs::read_write::paths::{space_create_dir, space_delete_path, space_rename_path};
use crate::space_fs::read_write::text::space_open_or_create_text;
use crate::Core;

const UNTITLED_NOTE: &str = "Untitled";
const UNTITLED_CANVAS: &str = "Untitled canvas";
pub const EMPTY_CANVAS: &str = r##"{
  "type": "excalidraw",
  "version": 2,
  "source": "glyph",
  "elements": [],
  "appState": {
    "gridSize": null,
    "viewBackgroundColor": "#ffffff"
  },
  "files": {}
}
"##;

#[derive(Clone, Debug)]
pub struct FileTreeMove {
    pub path: String,
    pub links: LinkRewriteResult,
    pub appearance_error: Option<String>,
}

fn sibling_names(core: &Core, window: &str, dir: &str) -> Result<Vec<String>, String> {
    let root = core.space().root_for_window(window)?;
    if !crate::paths::join_under(&root, dir.as_ref())?.exists() {
        return Ok(Vec::new());
    }
    let dir = (!dir.is_empty()).then(|| dir.to_string());
    let entries = space_list_dir(core, window, dir, None, None, None)?;
    Ok(entries.into_iter().map(|entry| entry.name).collect())
}

fn free_path(
    core: &Core,
    window: &str,
    dir: &str,
    stem: &str,
    extension: &str,
) -> Result<String, String> {
    let siblings = sibling_names(core, window, dir)?;
    let name = unique_sibling_file_name(siblings.iter().map(String::as_str), stem, extension);
    Ok(join_rel_path(&[dir, &name]))
}

fn create_file(core: &Core, window: &str, path: &str, text: &str) -> Result<(), String> {
    let made = space_open_or_create_text(core, window, path.into(), text.into(), None)?;
    if made.created {
        Ok(())
    } else {
        Err(format!("File already exists: {path}"))
    }
}

fn create_in_free_place(
    core: &Core,
    window: &str,
    dir: &str,
    (stem, extension): (&str, &str),
    text: &str,
) -> Result<String, String> {
    let mut path = free_path(core, window, dir, stem, extension)?;
    loop {
        let made = space_open_or_create_text(core, window, path.clone(), text.into(), None)?;
        if made.created {
            return Ok(path);
        }
        let next = free_path(core, window, dir, stem, extension)?;
        if next == path {
            return Err(format!("File already exists: {path}"));
        }
        path = next;
    }
}

pub fn unsaved_copy_create(
    core: &Core,
    window: &str,
    path: &str,
    text: &str,
) -> Result<String, String> {
    for name in unsaved_copy_names(basename(path)) {
        let copy = join_rel_path(&[parent_dir(path), &name]);
        let text = text.to_string();
        if space_open_or_create_text(core, window, copy.clone(), text, None)?.created {
            return Ok(copy);
        }
    }
    Err(format!("Too many unsaved copies of {path}"))
}

pub fn note_create_at(core: &Core, window: &str, path: &str, text: &str) -> Result<String, String> {
    let path = if is_markdown_path(path) {
        path.to_string()
    } else {
        format!("{path}.md")
    };
    create_file(core, window, &path, text)?;
    Ok(path)
}

pub fn note_create(
    core: &Core,
    window: &str,
    dir: &str,
    title: Option<&str>,
) -> Result<String, String> {
    let stem = title
        .and_then(note_file_stem)
        .unwrap_or_else(|| UNTITLED_NOTE.to_string());
    note_create_with_text(core, window, dir, &stem, "")
}

pub fn note_create_with_text(
    core: &Core,
    window: &str,
    dir: &str,
    stem: &str,
    text: &str,
) -> Result<String, String> {
    create_in_free_place(core, window, dir, (stem, "md"), text)
}

pub fn canvas_create(core: &Core, window: &str, dir: &str) -> Result<String, String> {
    let name = (UNTITLED_CANVAS, "excalidraw");
    create_in_free_place(core, window, dir, name, EMPTY_CANVAS)
}

pub fn folder_create(core: &Core, window: &str, dir: &str, name: &str) -> Result<String, String> {
    let siblings = sibling_names(core, window, dir)?;
    validate_folder_name(name, siblings.iter().map(String::as_str))
        .map_err(|error| error.to_string())?;
    let path = join_rel_path(&[dir, name]);
    space_create_dir(core, window, path.clone())?;
    Ok(path)
}

fn relocate(core: &Core, window: &str, from: &str, to: String) -> Result<FileTreeMove, String> {
    if from == to {
        return Ok(FileTreeMove {
            path: to,
            links: LinkRewriteResult::default(),
            appearance_error: None,
        });
    }
    let links = space_rename_path(core, window, from.to_string(), to.clone(), None)?;
    let appearance_error =
        file_tree_appearance_rename_path(core, window, from.to_string(), to.clone()).err();
    Ok(FileTreeMove {
        path: to,
        links,
        appearance_error,
    })
}

pub fn file_tree_rename(
    core: &Core,
    window: &str,
    path: &str,
    new_name: &str,
) -> Result<FileTreeMove, String> {
    let name = new_name.trim();
    if matches!(name, "" | "." | "..") || name.contains(['/', '\\']) {
        return Err("Name cannot be empty or contain path separators".to_string());
    }
    let path = normalize_rel_path(path);
    let renamed = join_rel_path(&[parent_dir(&path), name]);
    relocate(core, window, &path, renamed)
}

pub fn file_tree_move(
    core: &Core,
    window: &str,
    path: &str,
    target_dir: &str,
) -> Result<FileTreeMove, String> {
    let path = normalize_rel_path(path);
    let target_dir = normalize_rel_path(target_dir);
    if is_same_or_inside(&target_dir, &path) {
        return Err("Cannot move a folder into itself".to_string());
    }
    let moved = join_rel_path(&[&target_dir, basename(&path)]);
    relocate(core, window, &path, moved)
}

pub fn file_tree_delete(
    core: &Core,
    window: &str,
    path: &str,
    is_folder: bool,
) -> Result<Option<String>, String> {
    let path = normalize_rel_path(path);
    space_delete_path(core, window, path.clone(), Some(is_folder))?;
    Ok(file_tree_appearance_delete_path(core, window, path).err())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_tree_appearance::commands::{
        file_tree_appearance_list, file_tree_appearance_set,
    };
    use crate::test_support::TestCore;

    #[test]
    fn notes_made_at_the_same_time_all_get_a_name() {
        let core = TestCore::new();
        core.open_space("main");
        let core: &Core = &core;
        let mut made = std::thread::scope(|scope| {
            let makers: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| note_create(core, "main", "", None).unwrap()))
                .collect();
            makers
                .into_iter()
                .map(|maker| maker.join().unwrap())
                .collect::<Vec<_>>()
        });
        made.sort();
        made.dedup();
        assert_eq!(made.len(), 8);
    }

    #[test]
    fn creates_notes_canvases_and_folders_with_free_names() {
        let core = TestCore::new();
        let root = core.open_space("main");
        assert_eq!(folder_create(&core, "main", "", "Work").unwrap(), "Work");
        assert!(folder_create(&core, "main", "", "work").is_err());
        assert_eq!(
            note_create(&core, "main", "Work", None).unwrap(),
            "Work/Untitled.md"
        );
        assert_eq!(
            note_create(&core, "main", "Work", None).unwrap(),
            "Work/Untitled 2.md"
        );
        assert_eq!(
            note_create(&core, "main", "", Some("A/B.md")).unwrap(),
            "A-B.md"
        );
        assert!(note_create_at(&core, "main", "A-B", "x").is_err());
        let canvas = canvas_create(&core, "main", "Work").unwrap();
        assert_eq!(canvas, "Work/Untitled canvas.excalidraw");
        let saved = std::fs::read_to_string(root.join(canvas)).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&saved).is_ok());
    }

    #[test]
    fn moves_carry_the_folder_appearance() {
        let core = TestCore::new();
        core.open_space("main");
        folder_create(&core, "main", "", "Work").unwrap();
        folder_create(&core, "main", "", "Home").unwrap();
        file_tree_appearance_set(&core, "main", "Work".into(), Some("blue".into()), None).unwrap();
        assert!(file_tree_move(&core, "main", "Work", "Work").is_err());
        let moved = file_tree_move(&core, "main", "Work", "Home").unwrap();
        assert_eq!(moved.path, "Home/Work");
        assert_eq!(moved.appearance_error, None);
        let renamed = file_tree_rename(&core, "main", "Home/Work", "Jobs").unwrap();
        assert_eq!(renamed.path, "Home/Jobs");
        let appearance = file_tree_appearance_list(&core, "main").unwrap();
        assert_eq!(appearance.keys().collect::<Vec<_>>(), ["Home/Jobs"]);
    }

    #[test]
    fn two_notes_made_at_once_never_replace_each_other() {
        let core = TestCore::new();
        let root = core.open_space("main");
        for number in 0..40 {
            let path = format!("{number}.md");
            let (core, path) = (&*core, path.as_str());
            let made = std::thread::scope(|scope| {
                let create = |text| scope.spawn(move || note_create_at(core, "main", path, text));
                let (one, two) = (create("one"), create("two"));
                [one.join().unwrap(), two.join().unwrap()]
            });
            let expected = match &made {
                [Ok(_), Err(_)] => "one",
                [Err(_), Ok(_)] => "two",
                _ => panic!("{made:?}"),
            };
            assert_eq!(std::fs::read_to_string(root.join(path)).unwrap(), expected);
        }
    }
}
