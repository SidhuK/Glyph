use crate::rel_path::{join_rel_path, normalize_rel_path, parent_dir, validate_rel_folder_path};
use crate::settings::space_settings::DEFAULT_ATTACHMENT_FOLDER;
use crate::settings::AttachmentStorageMode;

impl AttachmentStorageMode {
    pub fn requires_folder(self) -> bool {
        matches!(self, Self::SpecificFolder | Self::NoteSubfolder)
    }

    pub fn reads_folder_differently_from(self, other: Self) -> bool {
        self != other && self.requires_folder() && other.requires_folder()
    }
}

fn usable_folder(folder: Option<&str>) -> String {
    folder
        .map(str::trim)
        .filter(|folder| validate_rel_folder_path(folder).is_ok())
        .map_or_else(|| DEFAULT_ATTACHMENT_FOLDER.to_string(), normalize_rel_path)
}

pub fn attachment_target_dir(
    mode: AttachmentStorageMode,
    folder: Option<&str>,
    note_path: &str,
) -> String {
    match mode {
        AttachmentStorageMode::SpaceRoot => String::new(),
        AttachmentStorageMode::SpecificFolder => usable_folder(folder),
        AttachmentStorageMode::NoteFolder => parent_dir(note_path).to_string(),
        AttachmentStorageMode::NoteSubfolder => {
            join_rel_path(&[parent_dir(note_path), &usable_folder(folder)])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AttachmentStorageMode::*;
    use super::*;

    #[test]
    fn resolves_each_attachment_storage_mode() {
        let target = |mode, folder| attachment_target_dir(mode, Some(folder), "notes/test.md");
        assert_eq!(target(SpaceRoot, "assets"), "");
        assert_eq!(target(SpecificFolder, "assets/uploads"), "assets/uploads");
        assert_eq!(target(NoteFolder, "assets"), "notes");
        assert_eq!(target(NoteSubfolder, "attachments"), "notes/attachments");
    }

    #[test]
    fn saves_root_level_notes_into_the_subfolder_at_the_space_root() {
        let target = attachment_target_dir(NoteSubfolder, Some("attachments"), "Plan.md");
        assert_eq!(target, "attachments");
    }

    #[test]
    fn falls_back_to_the_default_folder_when_missing_or_invalid() {
        for folder in [None, Some("  "), Some("../secret")] {
            assert_eq!(
                attachment_target_dir(SpecificFolder, folder, "notes/test.md"),
                "assets"
            );
            assert_eq!(
                attachment_target_dir(NoteSubfolder, folder, "notes/test.md"),
                "notes/assets"
            );
        }
    }

    #[test]
    fn detects_folder_meaning_changes_between_modes() {
        assert!(SpecificFolder.reads_folder_differently_from(NoteSubfolder));
        assert!(NoteSubfolder.reads_folder_differently_from(SpecificFolder));
        assert!(!NoteFolder.reads_folder_differently_from(NoteSubfolder));
    }

    #[test]
    fn identifies_modes_that_need_a_folder() {
        assert!(SpecificFolder.requires_folder());
        assert!(NoteSubfolder.requires_folder());
        assert!(!NoteFolder.requires_folder());
    }
}
