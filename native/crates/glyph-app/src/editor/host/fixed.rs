use gpui::SharedString;

use super::{DocumentHost, HostResult, StoredText, Version, WriteOutcome};
use crate::editor::space::NoteSpace;

const READ_ONLY: &str = "This text is read-only";

pub struct TextHost {
    pub path: SharedString,
    pub text: SharedString,
    pub space: Option<NoteSpace>,
}

impl DocumentHost for TextHost {
    fn id(&self) -> SharedString {
        self.path.clone()
    }

    fn read(&self) -> HostResult<StoredText> {
        Ok(StoredText {
            text: self.text.to_string(),
            version: Version(0),
        })
    }

    fn write(&self, _: &str, _: Option<Version>) -> HostResult<WriteOutcome> {
        Err(READ_ONLY.into())
    }

    fn keep_copy(&self, _: &str) -> HostResult<String> {
        Err(READ_ONLY.into())
    }

    fn picture(&self, source: &str) -> HostResult<Vec<u8>> {
        match &self.space {
            Some(space) => space.picture(source),
            None => Err(format!("{source} was not found")),
        }
    }

    fn space(&self) -> Option<&NoteSpace> {
        self.space.as_ref()
    }
}
