use serde_json::Value;

use super::app_settings::*;
use super::editor_settings::*;
use super::model::*;
use super::recent::{recent_files_from, CURRENT_SPACE_PATH, RECENT_FILES, RECENT_SPACES};
use super::scope::SettingsScope;
use super::setting::Setting;
use super::shortcut_bindings::{sanitize_shortcut_bindings, SHORTCUT_BINDINGS};
use super::space_settings::*;
use super::store::SettingsEntries;
use crate::themes::{custom_theme_id, is_custom_theme_id};
use crate::Core;

pub fn settings_load(core: &Core, scope: &SettingsScope) -> AppSettings {
    app_settings(&core.settings().entries(), scope)
}

pub fn settings_load_for_window(core: &Core, window: &str) -> AppSettings {
    settings_load(core, &SettingsScope::for_window(core, window))
}

fn existing_theme(setting: &Setting<String>, entries: &SettingsEntries) -> String {
    let id = setting.load(entries);
    let exists = !is_custom_theme_id(&id)
        || CUSTOM_THEMES
            .load(entries)
            .iter()
            .any(|theme| custom_theme_id(&theme.name) == id);
    if exists {
        id
    } else {
        (setting.default)()
    }
}

fn editor_font_family(entries: &SettingsEntries) -> String {
    match entries.get(EDITOR_FONT_FAMILY.key) {
        None | Some(Value::Null) => FONT_FAMILY.load(entries),
        Some(_) => EDITOR_FONT_FAMILY.load(entries),
    }
}

fn current_space_path(entries: &SettingsEntries, scope: &SettingsScope) -> Option<String> {
    scope
        .space_path()
        .or_else(|| entries.get(CURRENT_SPACE_PATH).and_then(Value::as_str))
        .map(str::to_string)
}

fn recent_spaces(entries: &SettingsEntries) -> Vec<String> {
    entries
        .get(RECENT_SPACES)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub(super) fn app_settings(entries: &SettingsEntries, scope: &SettingsScope) -> AppSettings {
    AppSettings {
        current_space_path: current_space_path(entries, scope),
        recent_spaces: recent_spaces(entries),
        recent_files: recent_files_from(entries.get(RECENT_FILES)),
        ui: UiSettings {
            ai_enabled: AI_ENABLED.load(entries),
            language: LANGUAGE.load(entries),
            date_display_format: DATE_DISPLAY_FORMAT.load(entries),
            ai_assistant_mode: AI_ASSISTANT_MODE.load(entries),
            theme: THEME.load(entries),
            release_channel: RELEASE_CHANNEL.load(entries),
            custom_themes: CUSTOM_THEMES.load(entries),
            light_theme_id: existing_theme(&LIGHT_THEME_ID, entries),
            dark_theme_id: existing_theme(&DARK_THEME_ID, entries),
            font_family: FONT_FAMILY.load(entries),
            editor_font_family: editor_font_family(entries),
            heading_font_enabled: HEADING_FONT_ENABLED.load(entries),
            heading_font_family: HEADING_FONT_FAMILY.load(entries),
            mono_font_family: MONO_FONT_FAMILY.load(entries),
            font_size: FONT_SIZE.load(entries),
            editor_font_size: EDITOR_FONT_SIZE.load(entries),
            app_icon: APP_ICON.load(entries),
            translucent_app: TRANSLUCENT_APP.load(entries),
            corner_radius_style: CORNER_RADIUS_STYLE.load(entries),
            window_frame: WINDOW_FRAME.load(entries),
            show_toc: SHOW_TOC.load(entries),
            sidebar_visibility: SIDEBAR_VISIBILITY.load(entries),
            sidebar_order: SIDEBAR_ORDER.load(entries),
            sidebar_calendar: SIDEBAR_CALENDAR.load(entries),
            show_file_tree_folder_counts: SHOW_FILE_TREE_FOLDER_COUNTS.load(entries),
            file_tree_sort_mode: FILE_TREE_SORT_MODE.load(entries),
            folio_mode: FOLIO_MODE.load(entries),
            folio_sort_mode: FOLIO_SORT_MODE.load(entries),
            folio_visibility: FOLIO_VISIBILITY.load(entries),
            show_task_progress_rings: SHOW_TASK_PROGRESS_RINGS.load(entries),
            folio_notes_width: FOLIO_NOTES_WIDTH.load(entries),
            note_side_peek: NOTE_SIDE_PEEK.load(entries),
            developer_mode: DEVELOPER_MODE.load(entries),
            diagnostic_logging: DIAGNOSTIC_LOGGING.load(entries),
            community_invite: COMMUNITY_INVITE.load(entries),
            resume_last_session: RESUME_LAST_SESSION.load(entries),
            show_non_markdown_files: scope.read(entries, &SHOW_NON_MARKDOWN_FILES),
            sidebar_folder_tabs: scope.read(entries, &SIDEBAR_FOLDER_TABS),
        },
        editor: EditorSettings {
            show_collapsible_headings: EDITOR_SHOW_COLLAPSIBLE_HEADINGS.load(entries),
            show_collapsible_lists: EDITOR_SHOW_COLLAPSIBLE_LISTS.load(entries),
            show_frontmatter_in_editor: EDITOR_SHOW_FRONTMATTER_IN_EDITOR.load(entries),
            show_heading_prefixes: EDITOR_SHOW_HEADING_PREFIXES.load(entries),
            colorful_headings: EDITOR_COLORFUL_HEADINGS.load(entries),
            heading_palette_id: EDITOR_HEADING_PALETTE_ID.load(entries),
            beautiful_tags: EDITOR_BEAUTIFUL_TAGS.load(entries),
            editor_width_mode: EDITOR_WIDTH_MODE.load(entries),
            default_editor_mode: EDITOR_DEFAULT_EDITOR_MODE.load(entries),
            enable_people_mentions_as_tags: EDITOR_ENABLE_PEOPLE_MENTIONS_AS_TAGS.load(entries),
            raw_markdown_vim_mode: EDITOR_RAW_MARKDOWN_VIM_MODE.load(entries),
            raw_markdown_live_preview: EDITOR_RAW_MARKDOWN_LIVE_PREVIEW.load(entries),
            spell_check: EDITOR_SPELL_CHECK.load(entries),
            show_format_bar: EDITOR_SHOW_FORMAT_BAR.load(entries),
            zen_mode: EDITOR_ZEN_MODE.load(entries),
            focus_mode: EDITOR_FOCUS_MODE.load(entries),
            attachment_storage_mode: scope.read(entries, &ATTACHMENT_STORAGE_MODE),
            attachment_folder: scope.read(entries, &ATTACHMENT_FOLDER),
        },
        archive: ArchiveSettings {
            enabled: scope.read(entries, &ARCHIVE_ENABLED),
        },
        daily_notes: DailyNotesSettings {
            folder: scope.read(entries, &DAILY_NOTES_FOLDER),
            weekly_notes: scope.read(entries, &DAILY_NOTES_WEEKLY_NOTES),
            monthly_notes: scope.read(entries, &DAILY_NOTES_MONTHLY_NOTES),
            quarterly_notes: scope.read(entries, &DAILY_NOTES_QUARTERLY_NOTES),
        },
        quick_notes: QuickNotesSettings {
            folder: scope.read(entries, &QUICK_NOTES_FOLDER),
        },
        note_creation: NoteCreationSettings {
            default_folder: scope.read(entries, &NOTE_CREATION_DEFAULT_FOLDER),
        },
        templates: TemplateSettings {
            folder: scope.templates_folder(entries),
            daily_note_template: scope.read(entries, &TEMPLATES_DAILY_NOTE_TEMPLATE),
            weekly_note_template: scope.read(entries, &TEMPLATES_WEEKLY_NOTE_TEMPLATE),
            monthly_note_template: scope.read(entries, &TEMPLATES_MONTHLY_NOTE_TEMPLATE),
            quarterly_note_template: scope.read(entries, &TEMPLATES_QUARTERLY_NOTE_TEMPLATE),
        },
        shortcuts: sanitize_shortcut_bindings(entries.get(SHORTCUT_BINDINGS)),
        connections_graph: scope.read(entries, &CONNECTIONS_GRAPH),
    }
}
