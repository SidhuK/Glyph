use std::fmt;
use std::sync::LazyLock;

use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use super::app_settings::*;
use super::editable_choices::*;
use super::editor_settings::*;
use super::model::AppSettings;
use super::options::ReleaseChannel;
use super::people_mentions::people_mentions_as_tags_set;
use super::scope::SettingsScope;
use super::search::{settings_tab_of, SettingsTab};
use super::space_settings::*;
use super::write::{setting_write, settings_set_templates_folder, space_setting_write};
use crate::index::commands::index_rebuild;
use crate::Core;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditableScope {
    Application,
    Space,
}

#[derive(Clone, Copy)]
pub enum SettingControl {
    Toggle,
    Choice(fn(&AppSettings) -> Vec<SettingChoice>),
    Number { min: u32, max: u32 },
    Text,
    Path,
    Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingEditError {
    InvalidValue,
    SpaceRequired,
    Failed(String),
}

impl fmt::Display for SettingEditError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidValue => "the value is not valid for this setting",
            Self::SpaceRequired => "open a space to change this setting",
            Self::Failed(error) => error,
        })
    }
}

impl std::error::Error for SettingEditError {}

type Written = Result<(), SettingEditError>;

pub struct EditableSetting {
    pub id: &'static str,
    pub scope: EditableScope,
    pub control: SettingControl,
    read: fn(&AppSettings) -> Value,
    write: fn(&Core, &str, &Value) -> Written,
}

fn saved(result: Result<(), String>) -> Written {
    result.map_err(SettingEditError::Failed)
}

fn parsed<T: DeserializeOwned>(value: &Value) -> Result<T, SettingEditError> {
    serde_json::from_value(value.clone()).map_err(|_| SettingEditError::InvalidValue)
}

macro_rules! app_setting {
    ($setting:ident, $control:expr, $($field:ident).+) => {
        EditableSetting {
            id: $setting.search_id.expect("an editable setting is searchable"),
            scope: EditableScope::Application,
            control: $control,
            read: |settings| json!(settings.$($field).+),
            write: |core, _, value| {
                let value = ($setting.parse)(value).ok_or(SettingEditError::InvalidValue)?;
                saved(setting_write(core, &$setting, &value))
            },
        }
    };
}

macro_rules! space_setting {
    ($setting:ident, $control:expr, $($field:ident).+) => {
        EditableSetting {
            id: $setting.search_id.expect("an editable setting is searchable"),
            scope: EditableScope::Space,
            control: $control,
            read: |settings| json!(settings.$($field).+),
            write: |core, window, value| {
                let value = ($setting.parse)(value).ok_or(SettingEditError::InvalidValue)?;
                let scope = SettingsScope::for_window(core, window);
                saved(space_setting_write(core, &$setting, &value, &scope))
            },
        }
    };
}

static EDITABLE_SETTINGS: LazyLock<Vec<EditableSetting>> = LazyLock::new(|| {
    vec![
        app_setting!(LANGUAGE, SettingControl::Choice(languages), ui.language),
        app_setting!(
            DATE_DISPLAY_FORMAT,
            SettingControl::Choice(date_formats),
            ui.date_display_format
        ),
        app_setting!(
            RESUME_LAST_SESSION,
            SettingControl::Toggle,
            ui.resume_last_session
        ),
        app_setting!(THEME, SettingControl::Choice(theme_modes), ui.theme),
        app_setting!(
            LIGHT_THEME_ID,
            SettingControl::Choice(light_themes),
            ui.light_theme_id
        ),
        app_setting!(
            DARK_THEME_ID,
            SettingControl::Choice(dark_themes),
            ui.dark_theme_id
        ),
        app_setting!(TRANSLUCENT_APP, SettingControl::Toggle, ui.translucent_app),
        app_setting!(
            WINDOW_FRAME,
            SettingControl::Choice(window_frames),
            ui.window_frame
        ),
        app_setting!(FONT_FAMILY, SettingControl::Text, ui.font_family),
        app_setting!(
            EDITOR_FONT_FAMILY,
            SettingControl::Text,
            ui.editor_font_family
        ),
        app_setting!(
            HEADING_FONT_ENABLED,
            SettingControl::Toggle,
            ui.heading_font_enabled
        ),
        app_setting!(
            HEADING_FONT_FAMILY,
            SettingControl::Text,
            ui.heading_font_family
        ),
        app_setting!(MONO_FONT_FAMILY, SettingControl::Text, ui.mono_font_family),
        app_setting!(
            FONT_SIZE,
            SettingControl::Number {
                min: MIN_UI_FONT_SIZE,
                max: MAX_UI_FONT_SIZE
            },
            ui.font_size
        ),
        app_setting!(
            EDITOR_FONT_SIZE,
            SettingControl::Number {
                min: MIN_EDITOR_FONT_SIZE,
                max: MAX_EDITOR_FONT_SIZE
            },
            ui.editor_font_size
        ),
        app_setting!(AI_ENABLED, SettingControl::Toggle, ui.ai_enabled),
        app_setting!(
            AI_ASSISTANT_MODE,
            SettingControl::Choice(ai_modes),
            ui.ai_assistant_mode
        ),
        space_setting!(ARCHIVE_ENABLED, SettingControl::Toggle, archive.enabled),
        space_setting!(
            SHOW_NON_MARKDOWN_FILES,
            SettingControl::Toggle,
            ui.show_non_markdown_files
        ),
        space_setting!(DAILY_NOTES_FOLDER, SettingControl::Path, daily_notes.folder),
        space_setting!(
            DAILY_NOTES_WEEKLY_NOTES,
            SettingControl::Toggle,
            daily_notes.weekly_notes
        ),
        space_setting!(
            DAILY_NOTES_MONTHLY_NOTES,
            SettingControl::Toggle,
            daily_notes.monthly_notes
        ),
        space_setting!(
            DAILY_NOTES_QUARTERLY_NOTES,
            SettingControl::Toggle,
            daily_notes.quarterly_notes
        ),
        space_setting!(QUICK_NOTES_FOLDER, SettingControl::Path, quick_notes.folder),
        space_setting!(
            ATTACHMENT_STORAGE_MODE,
            SettingControl::Choice(attachment_modes),
            editor.attachment_storage_mode
        ),
        EditableSetting {
            id: "space-template-folder",
            scope: EditableScope::Space,
            control: SettingControl::Path,
            read: |settings| json!(settings.templates.folder),
            write: |core, window, value| {
                let folder: Option<String> = parsed(value)?;
                let scope = SettingsScope::for_window(core, window);
                saved(settings_set_templates_folder(
                    core,
                    folder.as_deref(),
                    &scope,
                ))
            },
        },
        EditableSetting {
            id: "space-search-index-status",
            scope: EditableScope::Space,
            control: SettingControl::Action,
            read: |_| Value::Null,
            write: |core, window, _| saved(index_rebuild(core, window).map(|_| ())),
        },
        app_setting!(SHOW_TOC, SettingControl::Toggle, ui.show_toc),
        app_setting!(
            EDITOR_SHOW_FRONTMATTER_IN_EDITOR,
            SettingControl::Toggle,
            editor.show_frontmatter_in_editor
        ),
        app_setting!(
            EDITOR_SHOW_HEADING_PREFIXES,
            SettingControl::Toggle,
            editor.show_heading_prefixes
        ),
        app_setting!(
            EDITOR_COLORFUL_HEADINGS,
            SettingControl::Toggle,
            editor.colorful_headings
        ),
        app_setting!(
            EDITOR_HEADING_PALETTE_ID,
            SettingControl::Choice(heading_palettes),
            editor.heading_palette_id
        ),
        app_setting!(
            EDITOR_BEAUTIFUL_TAGS,
            SettingControl::Toggle,
            editor.beautiful_tags
        ),
        app_setting!(
            EDITOR_WIDTH_MODE,
            SettingControl::Choice(width_modes),
            editor.editor_width_mode
        ),
        app_setting!(
            EDITOR_SHOW_COLLAPSIBLE_HEADINGS,
            SettingControl::Toggle,
            editor.show_collapsible_headings
        ),
        app_setting!(
            EDITOR_SHOW_COLLAPSIBLE_LISTS,
            SettingControl::Toggle,
            editor.show_collapsible_lists
        ),
        app_setting!(
            EDITOR_SPELL_CHECK,
            SettingControl::Toggle,
            editor.spell_check
        ),
        app_setting!(
            EDITOR_DEFAULT_EDITOR_MODE,
            SettingControl::Choice(editor_modes),
            editor.default_editor_mode
        ),
        app_setting!(
            EDITOR_RAW_MARKDOWN_VIM_MODE,
            SettingControl::Toggle,
            editor.raw_markdown_vim_mode
        ),
        app_setting!(
            EDITOR_SHOW_FORMAT_BAR,
            SettingControl::Toggle,
            editor.show_format_bar
        ),
        app_setting!(EDITOR_ZEN_MODE, SettingControl::Toggle, editor.zen_mode),
        app_setting!(
            EDITOR_FOCUS_MODE,
            SettingControl::Choice(focus_modes),
            editor.focus_mode
        ),
        app_setting!(FOLIO_MODE, SettingControl::Toggle, ui.folio_mode),
        app_setting!(
            FOLIO_SORT_MODE,
            SettingControl::Choice(sort_modes),
            ui.folio_sort_mode
        ),
        app_setting!(
            SHOW_TASK_PROGRESS_RINGS,
            SettingControl::Toggle,
            ui.show_task_progress_rings
        ),
        app_setting!(NOTE_SIDE_PEEK, SettingControl::Toggle, ui.note_side_peek),
        app_setting!(
            SHOW_FILE_TREE_FOLDER_COUNTS,
            SettingControl::Toggle,
            ui.show_file_tree_folder_counts
        ),
        app_setting!(
            FILE_TREE_SORT_MODE,
            SettingControl::Choice(sort_modes),
            ui.file_tree_sort_mode
        ),
        EditableSetting {
            id: "space-search-index-people-tags",
            scope: EditableScope::Application,
            control: SettingControl::Toggle,
            read: |settings| json!(settings.editor.enable_people_mentions_as_tags),
            write: |core, window, value| {
                saved(people_mentions_as_tags_set(core, window, parsed(value)?))
            },
        },
        EditableSetting {
            id: "about-alpha-releases",
            scope: EditableScope::Application,
            control: SettingControl::Toggle,
            read: |settings| json!(settings.ui.release_channel == ReleaseChannel::Alpha),
            write: |core, _, value| {
                let channel = if parsed(value)? {
                    ReleaseChannel::Alpha
                } else {
                    ReleaseChannel::Stable
                };
                saved(setting_write(core, &RELEASE_CHANNEL, &channel))
            },
        },
    ]
});

pub fn editable_settings() -> &'static [EditableSetting] {
    &EDITABLE_SETTINGS
}

pub fn editable_setting(id: &str) -> Option<&'static EditableSetting> {
    EDITABLE_SETTINGS.iter().find(|setting| setting.id == id)
}

impl EditableSetting {
    pub fn tab(&self) -> SettingsTab {
        settings_tab_of(self.id).unwrap_or_default()
    }

    pub fn value(&self, settings: &AppSettings) -> Value {
        (self.read)(settings)
    }

    pub fn choices(&self, settings: &AppSettings) -> Vec<SettingChoice> {
        match self.control {
            SettingControl::Choice(choices) => choices(settings),
            _ => Vec::new(),
        }
    }
}

pub fn editable_setting_write(core: &Core, window: &str, id: &str, value: &Value) -> Written {
    let setting = editable_setting(id).ok_or(SettingEditError::InvalidValue)?;
    if setting.scope == EditableScope::Space && core.space().root_for_window(window).is_err() {
        return Err(SettingEditError::SpaceRequired);
    }
    (setting.write)(core, window, value)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::settings::settings_load_for_window;
    use crate::test_support::TestCore;

    #[test]
    fn editable_settings_are_unique_and_searchable() {
        let ids: HashSet<&str> = editable_settings()
            .iter()
            .map(|setting| setting.id)
            .collect();
        assert_eq!(ids.len(), editable_settings().len());
        assert!(ids.iter().all(|id| settings_tab_of(id).is_some()));
    }

    #[test]
    fn every_choice_can_be_written_and_read_back() {
        let core = TestCore::new();
        core.open_space("main");
        let settings = settings_load_for_window(&core, "main");
        for setting in editable_settings() {
            for choice in setting.choices(&settings) {
                let value = json!(choice.value);
                editable_setting_write(&core, "main", setting.id, &value).unwrap();
                let after = settings_load_for_window(&core, "main");
                assert_eq!(setting.value(&after), value, "{}", setting.id);
            }
        }
    }

    #[test]
    fn rejects_values_that_do_not_fit() {
        let core = TestCore::new();
        let write = |id, value| editable_setting_write(&core, "main", id, &value);
        assert_eq!(
            write("appearance-theme-mode", json!("neon")),
            Err(SettingEditError::InvalidValue)
        );
        assert_eq!(
            write("space-weekly-notes", json!(true)),
            Err(SettingEditError::SpaceRequired)
        );
        write("about-alpha-releases", json!(true)).unwrap();
        let settings = settings_load_for_window(&core, "main");
        assert_eq!(settings.ui.release_channel, ReleaseChannel::Alpha);
    }
}
