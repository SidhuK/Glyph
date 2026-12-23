use std::path::PathBuf;

use glyph_core::{
    Core,
    api::{QuickNoteDraft, interface_state_load, interface_state_update},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::SharedString;

use crate::{
    editor::{DocumentHost, NoteSpace, StoredText, Version, WriteOutcome},
    shell::ShellContext,
};

const ID: &str = "quick-note-draft";

pub fn stored_draft(core: &Core) -> Result<QuickNoteDraft, String> {
    let state = interface_state_load(core)?;
    Ok(state.quick_note_draft.unwrap_or_default())
}

pub fn store_draft(core: &Core, change: impl FnOnce(&mut QuickNoteDraft)) -> Result<(), String> {
    interface_state_update(core, |state| {
        let mut draft = state.quick_note_draft.take().unwrap_or_default();
        change(&mut draft);
        state.quick_note_draft = (draft != QuickNoteDraft::default()).then_some(draft);
    })
}

pub struct DraftHost {
    core: Core,
    space: Option<NoteSpace>,
}

impl DraftHost {
    pub fn new(core: Core, context: Option<&ShellContext>, path: &str) -> Self {
        let space = context.map(|context| {
            NoteSpace::new(
                context.core.clone(),
                MAIN_WINDOW_LABEL,
                PathBuf::from(context.space.as_ref()),
                path.to_owned(),
            )
        });
        Self { core, space }
    }
}

impl DocumentHost for DraftHost {
    fn id(&self) -> SharedString {
        ID.into()
    }

    fn read(&self) -> Result<StoredText, String> {
        Ok(StoredText {
            text: stored_draft(&self.core)?.note,
            version: Version(0),
        })
    }

    fn write(&self, text: &str, _: Option<Version>) -> Result<WriteOutcome, String> {
        store_draft(&self.core, |draft| text.clone_into(&mut draft.note))?;
        Ok(WriteOutcome::Saved(Version(0)))
    }

    fn keep_copy(&self, text: &str) -> Result<String, String> {
        store_draft(&self.core, |draft| text.clone_into(&mut draft.note))?;
        Ok(ID.into())
    }

    fn picture(&self, source: &str) -> Result<Vec<u8>, String> {
        match &self.space {
            Some(space) => space.picture(source),
            None => Err(format!("{source} was not found")),
        }
    }

    fn space(&self) -> Option<&NoteSpace> {
        self.space.as_ref()
    }
}
