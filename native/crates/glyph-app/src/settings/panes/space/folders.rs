use glyph_core::{
    Core,
    settings::{
        SettingsScope, settings_set_templates_folder, space_setting_write,
        space_settings::{
            ATTACHMENT_FOLDER, DAILY_NOTES_FOLDER, DEFAULT_ATTACHMENT_FOLDER,
            DEFAULT_QUICK_NOTES_FOLDER, NOTE_CREATION_DEFAULT_FOLDER, QUICK_NOTES_FOLDER,
            TEMPLATES_DAILY_NOTE_TEMPLATE, TEMPLATES_MONTHLY_NOTE_TEMPLATE,
            TEMPLATES_QUARTERLY_NOTE_TEMPLATE, TEMPLATES_WEEKLY_NOTE_TEMPLATE,
        },
    },
};

use super::folder_field::{Clearing, FolderSetting};

pub(super) const INBOX: FolderSetting = FolderSetting {
    read: |settings| settings.note_creation.default_folder.clone(),
    save: |core, scope, folder| {
        let folder = folder.filter(|folder| !folder.is_empty());
        space_setting_write(core, &NOTE_CREATION_DEFAULT_FOLDER, &folder, scope)
    },
    clearing: Clearing::ToNothing,
    clear_hint: "settings.general:newNotes.clear",
};

pub(super) const DAILY_NOTES: FolderSetting = FolderSetting {
    read: |settings| settings.daily_notes.folder.clone(),
    save: |core, scope, folder| {
        let folder = folder.filter(|folder| !folder.is_empty());
        space_setting_write(core, &DAILY_NOTES_FOLDER, &folder, scope)
    },
    clearing: Clearing::ToNothing,
    clear_hint: "settings.general:space.dailyNotes.clear",
};

pub(super) const QUICK_NOTES: FolderSetting = FolderSetting {
    read: |settings| Some(settings.quick_notes.folder.clone()),
    save: |core, scope, folder| {
        let folder = folder.filter(|folder| !folder.is_empty());
        let folder = folder.unwrap_or_else(|| DEFAULT_QUICK_NOTES_FOLDER.to_owned());
        space_setting_write(core, &QUICK_NOTES_FOLDER, &folder, scope)
    },
    clearing: Clearing::ToDefault,
    clear_hint: "settings.general:space.quickNotes.reset",
};

pub(super) const ATTACHMENTS: FolderSetting = FolderSetting {
    read: |settings| Some(settings.editor.attachment_folder.clone()),
    save: |core, scope, folder| {
        let folder = folder.filter(|folder| !folder.is_empty());
        let folder = folder.unwrap_or_else(|| DEFAULT_ATTACHMENT_FOLDER.to_owned());
        space_setting_write(core, &ATTACHMENT_FOLDER, &folder, scope)
    },
    clearing: Clearing::ToDefault,
    clear_hint: "settings.general:space.attachments.resetFolder",
};

fn save_templates_folder(
    core: &Core,
    scope: &SettingsScope,
    folder: Option<String>,
) -> Result<(), String> {
    settings_set_templates_folder(core, folder.as_deref(), scope)?;
    if folder.is_none() {
        return Ok(());
    }
    [
        &TEMPLATES_DAILY_NOTE_TEMPLATE,
        &TEMPLATES_WEEKLY_NOTE_TEMPLATE,
        &TEMPLATES_MONTHLY_NOTE_TEMPLATE,
        &TEMPLATES_QUARTERLY_NOTE_TEMPLATE,
    ]
    .into_iter()
    .try_for_each(|template| space_setting_write(core, template, &None, scope))
}

pub(super) const TEMPLATES: FolderSetting = FolderSetting {
    read: |settings| settings.templates.folder.clone(),
    save: save_templates_folder,
    clearing: Clearing::ToNothing,
    clear_hint: "settings.general:templates.folder.clear",
};
