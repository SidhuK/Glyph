use std::sync::Arc;
use std::time::Duration;

use crate::app_core::Core;
use crate::space_fs::read_write::text::{space_read_text, space_write_text};
use crate::space_fs::types::TextFileDoc;

pub const NOTE_AUTOSAVE_DELAY: Duration = Duration::from_millis(900);
pub const DISK_RELOAD_DELAY: Duration = Duration::from_millis(180);
const DISK_CONFLICT: &str = "conflict: on-disk file changed since it was opened";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSave {
    pub path: String,
    pub text: Arc<str>,
    pub base_mtime_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum NoteSaveResult {
    Saved { mtime_ms: u64 },
    Conflict { on_disk: TextFileDoc },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterSave {
    UpToDate { reload: bool },
    SaveAgain,
    Conflict,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct NoteSession {
    path: String,
    text: Arc<str>,
    saved: Arc<str>,
    base_mtime_ms: Option<u64>,
    saving: Option<Arc<str>>,
    conflict: Option<TextFileDoc>,
    has_disk_change: bool,
}

pub fn is_disk_conflict(error: &str) -> bool {
    error.contains(DISK_CONFLICT)
}

pub fn note_save(core: &Core, window: &str, save: &NoteSave) -> Result<NoteSaveResult, String> {
    let written = space_write_text(
        core,
        window,
        save.path.clone(),
        save.text.to_string(),
        save.base_mtime_ms,
    );
    match written {
        Ok(written) => Ok(NoteSaveResult::Saved {
            mtime_ms: written.mtime_ms,
        }),
        Err(error) if is_disk_conflict(&error) => {
            let on_disk = space_read_text(core, window, save.path.clone())?;
            if *on_disk.text == *save.text {
                Ok(NoteSaveResult::Saved {
                    mtime_ms: on_disk.mtime_ms,
                })
            } else {
                Ok(NoteSaveResult::Conflict { on_disk })
            }
        }
        Err(error) => Err(error),
    }
}

impl NoteSession {
    pub fn open(document: TextFileDoc) -> Self {
        let text: Arc<str> = document.text.into();
        Self {
            path: document.rel_path,
            saved: text.clone(),
            text,
            base_mtime_ms: Some(document.mtime_ms),
            saving: None,
            conflict: None,
            has_disk_change: false,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn text(&self) -> &Arc<str> {
        &self.text
    }

    pub fn saved_at_ms(&self) -> Option<u64> {
        self.base_mtime_ms
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn has_conflict(&self) -> bool {
        self.conflict.is_some()
    }

    pub fn follow_rename(&mut self, path: impl Into<String>) {
        self.path = path.into();
    }

    pub fn edit(&mut self, text: impl Into<Arc<str>>) {
        self.text = text.into();
    }

    pub fn begin_save(&mut self) -> Option<NoteSave> {
        if !self.is_dirty() || self.is_saving() || self.has_conflict() {
            return None;
        }
        self.saving = Some(self.text.clone());
        Some(NoteSave {
            path: self.path.clone(),
            text: self.text.clone(),
            base_mtime_ms: self.base_mtime_ms,
        })
    }

    pub fn finish_save(&mut self, result: Result<NoteSaveResult, String>) -> AfterSave {
        let Some(written) = self.saving.take() else {
            return AfterSave::UpToDate { reload: false };
        };
        match result {
            Ok(NoteSaveResult::Saved { mtime_ms }) => {
                self.saved = written;
                self.base_mtime_ms = Some(mtime_ms);
                if self.is_dirty() {
                    AfterSave::SaveAgain
                } else {
                    AfterSave::UpToDate {
                        reload: std::mem::take(&mut self.has_disk_change),
                    }
                }
            }
            Ok(NoteSaveResult::Conflict { on_disk }) => {
                self.conflict = Some(on_disk);
                AfterSave::Conflict
            }
            Err(error) => AfterSave::Failed(error),
        }
    }

    pub fn overwrite_disk(&mut self) -> Option<NoteSave> {
        let on_disk = self.conflict.take()?;
        self.base_mtime_ms = Some(on_disk.mtime_ms);
        self.saved = on_disk.text.into();
        self.begin_save()
    }

    pub fn take_disk_version(&mut self) -> Option<Arc<str>> {
        let on_disk = self.conflict.take()?;
        self.show(on_disk);
        Some(self.text.clone())
    }

    pub fn keep_editing(&mut self) {
        self.conflict = None;
    }

    fn show(&mut self, document: TextFileDoc) {
        self.text = document.text.into();
        self.saved = self.text.clone();
        self.base_mtime_ms = Some(document.mtime_ms);
        self.has_disk_change = false;
    }

    pub fn disk_changed(&mut self) -> bool {
        let can_reload = !self.is_dirty() && !self.is_saving() && !self.has_conflict();
        self.has_disk_change = !can_reload;
        can_reload
    }

    pub fn disk_read(&mut self, document: TextFileDoc) -> Option<Arc<str>> {
        if !self.disk_changed() {
            return None;
        }
        let is_same = *document.text == *self.saved;
        self.show(document);
        (!is_same).then(|| self.text.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io_atomic::interruption::before_next_replace, test_support::TestCore};

    fn opened(core: &TestCore, path: &str) -> NoteSession {
        NoteSession::open(space_read_text(core, "main", path.to_string()).unwrap())
    }

    fn change_on_disk(core: &TestCore, text: &str) {
        let path = core.space().root_for_window("main").unwrap().join("a.md");
        std::fs::write(&path, text).unwrap();
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(later))
            .unwrap();
    }

    fn save(core: &TestCore, session: &mut NoteSession) -> AfterSave {
        let request = session.begin_save().unwrap();
        let result = note_save(core, "main", &request);
        session.finish_save(result)
    }

    #[test]
    fn typing_during_a_save_is_kept_and_saved_next() {
        let core = TestCore::new();
        std::fs::write(core.open_space("main").join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        assert!(session.begin_save().is_none());
        session.edit("one two");
        let request = session.begin_save().unwrap();
        session.edit("one two three");
        assert!(session.begin_save().is_none());
        assert!(!session.disk_changed());
        let result = note_save(&core, "main", &request);
        assert_eq!(session.finish_save(result), AfterSave::SaveAgain);
        let after = save(&core, &mut session);
        assert_eq!(after, AfterSave::UpToDate { reload: true });
        assert_eq!(&**opened(&core, "a.md").text(), "one two three");
    }

    #[test]
    fn a_changed_file_is_never_overwritten_silently() {
        let core = TestCore::new();
        std::fs::write(core.open_space("main").join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        session.edit("mine");
        change_on_disk(&core, "theirs");
        assert_eq!(save(&core, &mut session), AfterSave::Conflict);
        assert!(session.begin_save().is_none());
        assert_eq!(&**opened(&core, "a.md").text(), "theirs");

        let mut other = session.clone();
        assert_eq!(other.take_disk_version().as_deref(), Some("theirs"));
        assert!(!other.is_dirty());

        let request = session.overwrite_disk().unwrap();
        let result = note_save(&core, "main", &request);
        assert_eq!(
            session.finish_save(result),
            AfterSave::UpToDate { reload: false }
        );
        assert_eq!(&**opened(&core, "a.md").text(), "mine");
    }

    #[test]
    fn matching_text_on_disk_is_not_a_conflict() {
        let core = TestCore::new();
        std::fs::write(core.open_space("main").join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        session.edit("same");
        change_on_disk(&core, "same");
        let after = save(&core, &mut session);
        assert_eq!(after, AfterSave::UpToDate { reload: false });
    }

    #[test]
    fn a_failed_save_keeps_the_text() {
        let core = TestCore::new();
        std::fs::write(core.open_space("main").join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        session.edit("two");
        session.begin_save().unwrap();
        let after = session.finish_save(Err("disk full".to_string()));
        assert_eq!(after, AfterSave::Failed("disk full".to_string()));
        assert!(session.is_dirty());
        assert!(session.begin_save().is_some());
    }

    #[test]
    fn a_clean_note_follows_the_disk() {
        let core = TestCore::new();
        std::fs::write(core.open_space("main").join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        change_on_disk(&core, "two");
        assert!(session.disk_changed());
        let document = space_read_text(&core, "main", "a.md".to_string()).unwrap();
        assert_eq!(session.disk_read(document.clone()).as_deref(), Some("two"));
        assert_eq!(session.disk_read(document.clone()), None);
        session.edit("three");
        assert_eq!(session.disk_read(document), None);
        assert_eq!(&**session.text(), "three");
    }

    #[test]
    fn a_change_made_while_a_save_runs_is_not_overwritten() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let note = root.join("a.md");
        std::fs::write(&note, "one").unwrap();
        let mut session = opened(&core, "a.md");
        std::thread::sleep(Duration::from_millis(5));
        session.edit("mine");
        let changed = note.clone();
        before_next_replace(move || std::fs::write(changed, "theirs").unwrap());
        assert_eq!(save(&core, &mut session), AfterSave::Conflict);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "theirs");
    }

    #[test]
    fn a_change_made_right_after_a_save_is_noticed_by_the_next_one() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let note = root.join("a.md");
        std::fs::write(&note, "one").unwrap();
        let mut session = opened(&core, "a.md");
        let mine = "- [ ] mine #tag\n".repeat(20_000);
        session.edit(mine.as_str());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let length = mine.len() as u64;
                while std::fs::metadata(&note).unwrap().len() != length {
                    std::hint::spin_loop();
                }
                std::thread::sleep(Duration::from_millis(5));
                std::fs::write(&note, "theirs").unwrap();
            });
            save(&core, &mut session);
        });
        session.edit("mine again");
        assert_eq!(save(&core, &mut session), AfterSave::Conflict);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "theirs");
    }

    #[test]
    fn a_note_is_never_read_with_a_newer_version_than_its_text() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let put = |number: u64| {
            let next = root.join("next.txt");
            std::fs::write(&next, format!("{number}\n{}", "x".repeat(400_000))).unwrap();
            let changed = std::time::UNIX_EPOCH + Duration::from_secs(number);
            let file = std::fs::File::options().write(true).open(&next).unwrap();
            file.set_modified(changed).unwrap();
            std::fs::rename(&next, root.join("a.md")).unwrap();
        };
        put(1);
        let is_done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                (2..600).for_each(&put);
                is_done.store(true, std::sync::atomic::Ordering::SeqCst);
            });
            while !is_done.load(std::sync::atomic::Ordering::SeqCst) {
                let read = space_read_text(&core, "main", "a.md".to_string()).unwrap();
                let number: u64 = read.text.lines().next().unwrap().parse().unwrap();
                assert!(read.mtime_ms <= number * 1_000);
            }
        });
    }

    #[test]
    fn a_note_renamed_during_a_save_does_not_come_back() {
        let core = TestCore::new();
        let root = core.open_space("main");
        std::fs::write(root.join("a.md"), "one").unwrap();
        let mut session = opened(&core, "a.md");
        session.edit("two");
        let request = session.begin_save().unwrap();
        let (writes, is_writing) = std::sync::mpsc::channel();
        before_next_replace(move || {
            writes.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(100));
        });
        let shared = &core;
        std::thread::scope(|scope| {
            scope.spawn(move || {
                is_writing.recv().unwrap();
                crate::api::file_tree_rename(shared, "main", "a.md", "b.md").unwrap();
            });
            note_save(&core, "main", &request).unwrap();
        });
        assert!(!root.join("a.md").exists());
        assert_eq!(std::fs::read_to_string(root.join("b.md")).unwrap(), "two");
    }
}
