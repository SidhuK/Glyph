use super::archive::{notes_archived_paths, notes_set_archived};
use crate::{
    file_tree::{file_tree_move, FileTreeMove},
    rel_path::normalize_rel_path,
    Core,
};

fn set_archived(
    core: &Core,
    window: &str,
    path: &str,
    archived: bool,
    space: &str,
) -> Result<(), String> {
    let result = notes_set_archived(
        core,
        window,
        vec![path.to_string()],
        archived,
        space.to_string(),
    )?;
    match result.failures.into_iter().next() {
        Some(failure) => Err(failure.error),
        None => Ok(()),
    }
}

pub fn note_send_to_inbox(
    core: &Core,
    window: &str,
    path: &str,
    inbox: &str,
    expected_space: &str,
) -> Result<FileTreeMove, String> {
    let path = normalize_rel_path(path);
    let was_archived = notes_archived_paths(core, window)?.contains(&path);
    if was_archived {
        set_archived(core, window, &path, false, expected_space)?;
    }
    let moved = file_tree_move(core, window, &path, inbox);
    match moved {
        Err(error) if was_archived => {
            match set_archived(core, window, &path, true, expected_space) {
                Ok(()) => Err(error),
                Err(restore) => Err(format!("{error}\n{restore}")),
            }
        }
        moved => moved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::space_write_text, test_support::TestCore};

    #[test]
    fn a_note_leaves_the_archive_only_when_it_reaches_the_inbox() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let space = root.to_string_lossy().into_owned();
        for path in ["Work/a.md", "Work/b.md", "Inbox/b.md"] {
            space_write_text(&core, "main", path.into(), "Text".into(), None).unwrap();
        }
        for path in ["Work/a.md", "Work/b.md"] {
            set_archived(&core, "main", path, true, &space).unwrap();
        }
        let is_archived = |path: &str| {
            let text = std::fs::read_to_string(root.join(path)).unwrap();
            text.contains("archived: true")
        };
        let send = |path| note_send_to_inbox(&core, "main", path, "Inbox", &space);
        assert_eq!(send("Work/a.md").unwrap().path, "Inbox/a.md");
        assert!(!is_archived("Inbox/a.md"));
        assert!(send("Work/b.md").is_err());
        assert!(is_archived("Work/b.md"));
    }
}
