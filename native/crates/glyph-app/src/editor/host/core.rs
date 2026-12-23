use std::sync::Arc;

use futures::StreamExt as _;
use glyph_core::{
    api::{
        SpaceChange, space_open_or_create_text, space_read_text, space_write_text,
        unsaved_copy_create,
    },
    events::CoreEvent,
};
use gpui::SharedString;

use super::{
    DiskHost, DocumentHost, HostEvent, HostEvents, HostResult, SharedHost, StoredText, Version,
    WriteOutcome,
};
use crate::editor::space::NoteSpace;

const CONFLICT: &str = "conflict:";

pub struct CoreHost {
    space: NoteSpace,
}

impl CoreHost {
    pub fn new(space: NoteSpace) -> Self {
        Self { space }
    }

    fn disk(&self) -> DiskHost {
        DiskHost::new(self.space.absolute())
    }
}

fn folder_holds(folder: &str, path: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn relevant(change: &SpaceChange, note: &str) -> Vec<HostEvent> {
    match change {
        SpaceChange::Content { rel_path, .. } if rel_path == note => vec![HostEvent::Changed],
        SpaceChange::Content { .. } => Vec::new(),
        SpaceChange::Create { rel_path, .. } if rel_path == note => {
            vec![HostEvent::Changed, HostEvent::LinksChanged]
        }
        SpaceChange::Create { .. } => vec![HostEvent::LinksChanged],
        SpaceChange::Remove {
            rel_path,
            recursive,
            ..
        } => {
            let gone = rel_path == note || *recursive && folder_holds(rel_path, note);
            gone.then_some(HostEvent::Removed)
                .into_iter()
                .chain([HostEvent::LinksChanged])
                .collect()
        }
        SpaceChange::Rename { .. } => vec![HostEvent::Changed, HostEvent::LinksChanged],
        SpaceChange::Batch { changes, .. } => {
            let mut events = Vec::new();
            for event in changes.iter().flat_map(|change| relevant(change, note)) {
                if !events.contains(&event) {
                    events.push(event);
                }
            }
            events
        }
    }
}

impl DocumentHost for CoreHost {
    fn id(&self) -> SharedString {
        self.space.absolute().to_string_lossy().into_owned().into()
    }

    fn read(&self) -> HostResult<StoredText> {
        let space = &self.space;
        if !space.is_open() {
            return self.disk().read();
        }
        let doc = space_read_text(space.core(), space.window(), space.path().to_owned())?;
        Ok(StoredText {
            text: doc.text,
            version: Version(doc.mtime_ms),
        })
    }

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome> {
        let space = &self.space;
        if !space.is_open() {
            return self.disk().write(text, expected);
        }
        let written = space_write_text(
            space.core(),
            space.window(),
            space.path().to_owned(),
            text.to_owned(),
            expected.map(|version| version.0),
        );
        match written {
            Ok(result) => Ok(WriteOutcome::Saved(Version(result.mtime_ms))),
            Err(error) if error.starts_with(CONFLICT) => Ok(WriteOutcome::Conflict),
            Err(error) => Err(error),
        }
    }

    fn is_gone(&self) -> bool {
        let space = &self.space;
        space.is_open() && space.root().exists() && !space.absolute().exists()
    }

    fn write_again(&self, text: &str) -> HostResult<WriteOutcome> {
        let space = &self.space;
        if !space.is_open() {
            return self.disk().write(text, None);
        }
        let path = space.path().to_owned();
        let made =
            space_open_or_create_text(space.core(), space.window(), path, text.to_owned(), None)?;
        Ok(match made.created {
            true => WriteOutcome::Saved(Version(made.mtime_ms)),
            false => WriteOutcome::Conflict,
        })
    }

    fn on_disk(&self) -> Option<SharedHost> {
        Some(Arc::new(self.disk()))
    }

    fn keep_copy(&self, text: &str) -> HostResult<String> {
        let space = &self.space;
        if !space.is_open() {
            return self.disk().keep_copy(text);
        }
        unsaved_copy_create(space.core(), space.window(), space.path(), text)
    }

    fn picture(&self, source: &str) -> HostResult<Vec<u8>> {
        self.space.picture(source)
    }

    fn events(&self) -> Option<HostEvents> {
        let window = self.space.window().to_owned();
        let note = self.space.path().to_owned();
        let changes = self.space.core().subscribe().flat_map(move |envelope| {
            let events = match envelope.event {
                CoreEvent::SpaceChanged(change) if envelope.target.reaches(&window) => {
                    relevant(&change, &note)
                }
                _ => Vec::new(),
            };
            futures::stream::iter(events)
        });
        Some(changes.boxed())
    }

    fn space(&self) -> Option<&NoteSpace> {
        Some(&self.space)
    }
}
