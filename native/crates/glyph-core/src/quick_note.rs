use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;

use crate::app_core::Core;
use crate::file_tree::names::note_file_stem;
use crate::file_tree::{note_create_at, note_create_with_text};
use crate::rel_path::join_rel_path;
use crate::space_fs::read_write::paths::space_existing_files;
use crate::space_fs::read_write::text::{space_read_text, space_write_text};

const MAX_TITLE_LENGTH: usize = 80;

static LINE_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:#{1,6}\s+|[-*+]\s+(?:\[[ xX]\]\s+)?|>\s*|\d+[.)]\s+)")
        .expect("line marker pattern compiles")
});

fn dated_title(today: NaiveDate) -> String {
    format!("{today} - Quick Note")
}

pub fn quick_note_path(folder: &str, today: NaiveDate) -> String {
    join_rel_path(&[folder, &format!("{}.md", dated_title(today))])
}

fn title_from(draft: &str) -> Option<String> {
    let line = draft.lines().find(|line| !line.trim().is_empty())?;
    let stem = note_file_stem(&LINE_MARKER.replace(line, ""))?;
    let title: String = stem.chars().take(MAX_TITLE_LENGTH).collect();
    Some(title.trim().to_string())
}

pub fn quick_note_append(core: &Core, window: &str, path: &str, draft: &str) -> Result<(), String> {
    let entry = draft.trim();
    if space_existing_files(core, window, vec![path.to_string()])?.is_empty() {
        return note_create_at(core, window, path, &format!("{entry}\n")).map(|_| ());
    }
    let note = space_read_text(core, window, path.to_string())?;
    let text = match note.text.trim_end() {
        "" => format!("{entry}\n"),
        existing => format!("{existing}\n\n{entry}\n"),
    };
    space_write_text(core, window, path.to_string(), text, Some(note.mtime_ms)).map(|_| ())
}

pub fn quick_note_create(
    core: &Core,
    window: &str,
    folder: &str,
    draft: &str,
    today: NaiveDate,
) -> Result<String, String> {
    let title = title_from(draft).unwrap_or_else(|| dated_title(today));
    let text = format!("{}\n", draft.trim());
    note_create_with_text(core, window, folder, &title, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, 5).unwrap()
    }

    #[test]
    fn names_a_note_after_its_first_line() {
        assert_eq!(
            title_from("\n- [ ] Call: Ada/Bo").as_deref(),
            Some("Call- Ada-Bo")
        );
        assert_eq!(title_from("## .hidden.md").as_deref(), Some("hidden"));
        assert_eq!(title_from(" \n"), None);
        assert_eq!(
            quick_note_path("Inbox", today()),
            "Inbox/2026-08-05 - Quick Note.md"
        );
    }

    #[test]
    fn appends_or_creates_without_losing_text() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
        quick_note_append(&core, "main", "Inbox/log.md", " first ").unwrap();
        quick_note_append(&core, "main", "Inbox/log.md", "second").unwrap();
        assert_eq!(read("Inbox/log.md"), "first\n\nsecond\n");
        let create = || quick_note_create(&core, "main", "New", "# Idea\nbody", today());
        assert_eq!(create().as_deref(), Ok("New/Idea.md"));
        assert_eq!(create().as_deref(), Ok("New/Idea 2.md"));
        assert_eq!(read("New/Idea 2.md"), "# Idea\nbody\n");
    }
}
