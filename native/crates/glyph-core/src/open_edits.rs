use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_channel::{mpsc, oneshot};

use crate::io_atomic;

const MOST_UNSAVED_COPIES: u32 = 1000;
const LONGEST_SAVE: Duration = Duration::from_secs(20);

pub type SaveReply = oneshot::Sender<Result<(), String>>;

#[derive(Default)]
pub struct OpenEdits(Mutex<Option<mpsc::UnboundedSender<SaveReply>>>);

impl OpenEdits {
    pub(crate) fn requests(&self) -> mpsc::UnboundedReceiver<SaveReply> {
        let (sender, requests) = mpsc::unbounded();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
        requests
    }

    fn ask(&self) -> Option<oneshot::Receiver<Result<(), String>>> {
        let sender = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (reply, answer) = oneshot::channel();
        sender.as_ref()?.unbounded_send(reply).ok()?;
        Some(answer)
    }

    pub(crate) async fn save(&self) -> Result<(), String> {
        let Some(answer) = self.ask() else {
            return Ok(());
        };
        match tokio::time::timeout(LONGEST_SAVE, answer).await {
            Ok(Ok(saved)) => saved,
            Ok(Err(_)) => Err("the open notes could not be saved".to_string()),
            Err(_) => Err("the open notes are still being saved".to_string()),
        }
    }
}

pub fn unsaved_copy_names(name: &str) -> impl Iterator<Item = String> + use<'_> {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "md"));
    (1..=MOST_UNSAVED_COPIES).map(move |number| match number {
        1 => format!("{stem} (unsaved edits).{extension}"),
        _ => format!("{stem} (unsaved edits {number}).{extension}"),
    })
}

pub fn unsaved_copy_beside(original: &Path, content: &[u8]) -> Result<PathBuf, String> {
    let name = original.file_name().unwrap_or_default().to_string_lossy();
    for copy in unsaved_copy_names(&name) {
        let copy = original.with_file_name(copy);
        let made = io_atomic::write_atomic_create_new(&copy, content);
        if made.map_err(|error| error.to_string())? {
            return Ok(copy);
        }
    }
    Err(format!("Too many unsaved copies of {name}"))
}

pub fn file_copy_write(path: &Path, content: &[u8]) -> Result<(), String> {
    io_atomic::write_atomic(path, content).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::TempSpace;

    #[test]
    fn unsaved_copies_never_replace_a_file() {
        let space = TempSpace::new();
        let note = space.path().join("a.b.md");
        for name in ["a.b (unsaved edits).md", "a.b (unsaved edits 2).md"] {
            let copy = unsaved_copy_beside(&note, name.as_bytes()).unwrap();
            assert_eq!(copy, space.path().join(name));
        }
        let first = std::fs::read_to_string(space.path().join("a.b (unsaved edits).md"));
        assert_eq!(first.unwrap(), "a.b (unsaved edits).md");
    }
}
