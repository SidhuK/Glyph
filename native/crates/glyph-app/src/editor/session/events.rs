use crate::editor::host::StoredText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveState {
    Loading,
    Saved,
    Unsaved,
    Saving,
    Conflict,
    Failed(String),
    Unreadable(String),
}

#[derive(Clone, Debug)]
pub enum SessionEvent {
    Opened,
    Reloaded,
    FrontMatterChanged,
    Saved,
    Conflict(StoredText),
    SaveFailed(String),
    LinksChanged,
}
