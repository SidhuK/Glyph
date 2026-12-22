use super::connections_graph::ConnectionsGraphOptions;
use super::options::AttachmentStorageMode;
use super::parse::{boolean, folder_tabs, optional_rel_path, rel_path};
use super::setting::{accept, off, on, SpaceSetting};
use crate::rel_path::validate_rel_folder_path;

pub const DEFAULT_QUICK_NOTES_FOLDER: &str = "Quick Notes";
pub const DEFAULT_ATTACHMENT_FOLDER: &str = "assets";

fn no_path() -> Option<String> {
    None
}

fn default_quick_notes_folder() -> String {
    DEFAULT_QUICK_NOTES_FOLDER.to_string()
}

fn default_attachment_folder() -> String {
    DEFAULT_ATTACHMENT_FOLDER.to_string()
}

fn validate_folder(folder: &String) -> Result<(), &'static str> {
    validate_rel_folder_path(folder)
}

fn validate_optional_folder(folder: &Option<String>) -> Result<(), &'static str> {
    folder.as_deref().map_or(Ok(()), validate_rel_folder_path)
}

pub const ARCHIVE_ENABLED: SpaceSetting<bool> = SpaceSetting {
    key: "archive.enabled",
    field: "archiveEnabled",
    search_id: Some("space-archive-enabled"),
    default: off,
    parse: boolean,
    validate: accept,
};

pub const SHOW_NON_MARKDOWN_FILES: SpaceSetting<bool> = SpaceSetting {
    key: "ui.fileTree.showNonMarkdownFiles",
    field: "showNonMarkdownFiles",
    search_id: Some("space-show-non-markdown-files"),
    default: on,
    parse: boolean,
    validate: accept,
};

pub const DAILY_NOTES_FOLDER: SpaceSetting<Option<String>> = SpaceSetting {
    key: "dailyNotes.folder",
    field: "dailyNotesFolder",
    search_id: Some("space-daily-notes-folder"),
    default: no_path,
    parse: optional_rel_path,
    validate: accept,
};

pub const DAILY_NOTES_WEEKLY_NOTES: SpaceSetting<bool> = SpaceSetting {
    key: "dailyNotes.weeklyNotes",
    field: "dailyNotesWeeklyNotes",
    search_id: Some("space-weekly-notes"),
    default: off,
    parse: boolean,
    validate: accept,
};

pub const DAILY_NOTES_MONTHLY_NOTES: SpaceSetting<bool> = SpaceSetting {
    key: "dailyNotes.monthlyNotes",
    field: "dailyNotesMonthlyNotes",
    search_id: Some("space-monthly-notes"),
    default: off,
    parse: boolean,
    validate: accept,
};

pub const DAILY_NOTES_QUARTERLY_NOTES: SpaceSetting<bool> = SpaceSetting {
    key: "dailyNotes.quarterlyNotes",
    field: "dailyNotesQuarterlyNotes",
    search_id: Some("space-quarterly-notes"),
    default: off,
    parse: boolean,
    validate: accept,
};

pub const QUICK_NOTES_FOLDER: SpaceSetting<String> = SpaceSetting {
    key: "quickNotes.folder",
    field: "quickNotesFolder",
    search_id: Some("space-quick-notes-folder"),
    default: default_quick_notes_folder,
    parse: rel_path,
    validate: accept,
};

pub const SIDEBAR_FOLDER_TABS: SpaceSetting<Vec<String>> = SpaceSetting {
    key: "ui.sidebarFolderTabs",
    field: "sidebarFolderTabs",
    search_id: None,
    default: Vec::new,
    parse: folder_tabs,
    validate: accept,
};

pub const NOTE_CREATION_DEFAULT_FOLDER: SpaceSetting<Option<String>> = SpaceSetting {
    key: "noteCreation.defaultFolder",
    field: "noteCreationDefaultFolder",
    search_id: Some("space-default-new-note-folder"),
    default: no_path,
    parse: optional_rel_path,
    validate: validate_optional_folder,
};

pub const TEMPLATES_DAILY_NOTE_TEMPLATE: SpaceSetting<Option<String>> = SpaceSetting {
    key: "templates.dailyNoteTemplate",
    field: "templatesDailyNoteTemplate",
    search_id: Some("space-default-daily-template"),
    default: no_path,
    parse: optional_rel_path,
    validate: accept,
};

pub const TEMPLATES_WEEKLY_NOTE_TEMPLATE: SpaceSetting<Option<String>> = SpaceSetting {
    key: "templates.weeklyNoteTemplate",
    field: "templatesWeeklyNoteTemplate",
    search_id: Some("space-default-weekly-template"),
    default: no_path,
    parse: optional_rel_path,
    validate: accept,
};

pub const TEMPLATES_MONTHLY_NOTE_TEMPLATE: SpaceSetting<Option<String>> = SpaceSetting {
    key: "templates.monthlyNoteTemplate",
    field: "templatesMonthlyNoteTemplate",
    search_id: Some("space-default-monthly-template"),
    default: no_path,
    parse: optional_rel_path,
    validate: accept,
};

pub const TEMPLATES_QUARTERLY_NOTE_TEMPLATE: SpaceSetting<Option<String>> = SpaceSetting {
    key: "templates.quarterlyNoteTemplate",
    field: "templatesQuarterlyNoteTemplate",
    search_id: Some("space-default-quarterly-template"),
    default: no_path,
    parse: optional_rel_path,
    validate: accept,
};

pub const ATTACHMENT_STORAGE_MODE: SpaceSetting<AttachmentStorageMode> = SpaceSetting {
    key: "editor.attachmentStorageMode",
    field: "attachmentStorageMode",
    search_id: Some("space-attachments-location"),
    default: AttachmentStorageMode::default,
    parse: |value| value.as_str().and_then(AttachmentStorageMode::parse),
    validate: accept,
};

pub const ATTACHMENT_FOLDER: SpaceSetting<String> = SpaceSetting {
    key: "editor.attachmentFolder",
    field: "attachmentFolder",
    search_id: None,
    default: default_attachment_folder,
    parse: rel_path,
    validate: validate_folder,
};

pub const CONNECTIONS_GRAPH: SpaceSetting<ConnectionsGraphOptions> = SpaceSetting {
    key: "connections.graph",
    field: "connectionsGraph",
    search_id: Some("space-connections-graph"),
    default: ConnectionsGraphOptions::default,
    parse: ConnectionsGraphOptions::from_value,
    validate: accept,
};
