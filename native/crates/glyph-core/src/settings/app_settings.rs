use serde_json::Value;

use super::folio_visibility::FolioVisibility;
use super::options::*;
use super::parse::{boolean, font_family, rounded_between};
use super::setting::{off, on, Setting};
use super::sidebar::*;
use crate::ai_rig::types::AiAssistantMode;
use crate::dates::DateDisplayFormat;
use crate::language::AppLanguage;
use crate::themes::{
    is_dark_theme_id, is_light_theme_id, normalize_custom_themes, CustomTheme,
    DEFAULT_DARK_THEME_ID, DEFAULT_LIGHT_THEME_ID,
};

pub const MIN_UI_FONT_SIZE: u32 = 7;
pub const MAX_UI_FONT_SIZE: u32 = 40;
pub const MIN_FOLIO_NOTES_WIDTH: u32 = 260;
pub const MAX_FOLIO_NOTES_WIDTH: u32 = 420;

fn ai_assistant_mode(value: &Value) -> Option<AiAssistantMode> {
    match value.as_str()? {
        "chat" => Some(AiAssistantMode::Chat),
        "create" => Some(AiAssistantMode::Create),
        _ => None,
    }
}

fn custom_themes(value: &Value) -> Option<Vec<CustomTheme>> {
    Some(normalize_custom_themes(Some(value)))
}

fn light_theme_id(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|id| is_light_theme_id(id))
        .map(str::to_string)
}

fn dark_theme_id(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|id| is_dark_theme_id(id))
        .map(str::to_string)
}

fn default_light_theme() -> String {
    DEFAULT_LIGHT_THEME_ID.to_string()
}

fn default_dark_theme() -> String {
    DEFAULT_DARK_THEME_ID.to_string()
}

fn default_font() -> String {
    "Geist".to_string()
}

fn default_mono_font() -> String {
    "JetBrains Mono".to_string()
}

fn default_ui_font_size() -> u32 {
    14
}

fn ui_font_size(value: &Value) -> Option<u32> {
    match value.as_str() {
        Some("small") => Some(12),
        Some("large") => Some(16),
        _ => rounded_between(value, MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE),
    }
}

fn default_editor_font_size() -> u32 {
    16
}

pub const MIN_EDITOR_FONT_SIZE: u32 = 10;
pub const MAX_EDITOR_FONT_SIZE: u32 = 40;

fn editor_font_size(value: &Value) -> Option<u32> {
    rounded_between(value, MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE)
}

fn default_folio_notes_width() -> u32 {
    320
}

fn folio_notes_width(value: &Value) -> Option<u32> {
    rounded_between(value, MIN_FOLIO_NOTES_WIDTH, MAX_FOLIO_NOTES_WIDTH)
}

pub const AI_ENABLED: Setting<bool> = Setting {
    key: "ui.aiEnabled",
    search_id: Some("ai-features"),
    default: on,
    parse: boolean,
};

pub const LANGUAGE: Setting<AppLanguage> = Setting {
    key: "ui.language",
    search_id: Some("general-language"),
    default: AppLanguage::default,
    parse: |value| value.as_str().and_then(AppLanguage::parse),
};

pub const DATE_DISPLAY_FORMAT: Setting<DateDisplayFormat> = Setting {
    key: "ui.dateDisplayFormat",
    search_id: Some("general-date-format"),
    default: DateDisplayFormat::default,
    parse: |value| value.as_str().and_then(DateDisplayFormat::parse),
};

pub const AI_ASSISTANT_MODE: Setting<AiAssistantMode> = Setting {
    key: "ui.aiAssistantMode",
    search_id: Some("ai-assistant-behavior-tools"),
    default: AiAssistantMode::default,
    parse: ai_assistant_mode,
};

pub const THEME: Setting<ThemeMode> = Setting {
    key: "ui.theme",
    search_id: Some("appearance-theme-mode"),
    default: ThemeMode::default,
    parse: |value| value.as_str().and_then(ThemeMode::parse),
};

pub const RELEASE_CHANNEL: Setting<ReleaseChannel> = Setting {
    key: "updates.releaseChannel",
    search_id: Some("about-alpha-releases"),
    default: ReleaseChannel::default,
    parse: |value| value.as_str().and_then(ReleaseChannel::parse),
};

pub const CUSTOM_THEMES: Setting<Vec<CustomTheme>> = Setting {
    key: "ui.customThemes",
    search_id: Some("appearance-custom-themes"),
    default: Vec::new,
    parse: custom_themes,
};

pub const LIGHT_THEME_ID: Setting<String> = Setting {
    key: "ui.lightThemeId",
    search_id: Some("appearance-light-theme"),
    default: default_light_theme,
    parse: light_theme_id,
};

pub const DARK_THEME_ID: Setting<String> = Setting {
    key: "ui.darkThemeId",
    search_id: Some("appearance-dark-theme"),
    default: default_dark_theme,
    parse: dark_theme_id,
};

pub const FONT_FAMILY: Setting<String> = Setting {
    key: "ui.fontFamily",
    search_id: Some("typography-interface-font"),
    default: default_font,
    parse: font_family,
};

pub const EDITOR_FONT_FAMILY: Setting<String> = Setting {
    key: "ui.editorFontFamily",
    search_id: Some("typography-editor-font"),
    default: default_font,
    parse: font_family,
};

pub const HEADING_FONT_ENABLED: Setting<bool> = Setting {
    key: "ui.headingFontEnabled",
    search_id: Some("typography-heading-font-enabled"),
    default: off,
    parse: boolean,
};

pub const HEADING_FONT_FAMILY: Setting<String> = Setting {
    key: "ui.headingFontFamily",
    search_id: Some("typography-heading-font"),
    default: default_font,
    parse: font_family,
};

pub const MONO_FONT_FAMILY: Setting<String> = Setting {
    key: "ui.monoFontFamily",
    search_id: Some("typography-monospace-font"),
    default: default_mono_font,
    parse: font_family,
};

pub const FONT_SIZE: Setting<u32> = Setting {
    key: "ui.fontSize",
    search_id: Some("typography-ui-font-size"),
    default: default_ui_font_size,
    parse: ui_font_size,
};

pub const EDITOR_FONT_SIZE: Setting<u32> = Setting {
    key: "ui.editorFontSize",
    search_id: Some("typography-editor-font-size"),
    default: default_editor_font_size,
    parse: editor_font_size,
};

pub const APP_ICON: Setting<AppIcon> = Setting {
    key: "ui.appIcon",
    search_id: Some("appearance-app-icon"),
    default: AppIcon::default,
    parse: |value| value.as_str().and_then(AppIcon::parse),
};

pub const TRANSLUCENT_APP: Setting<bool> = Setting {
    key: "ui.translucentApp",
    search_id: Some("appearance-translucent-app"),
    default: off,
    parse: boolean,
};

pub const CORNER_RADIUS_STYLE: Setting<CornerRadiusStyle> = Setting {
    key: "ui.cornerRadiusStyle",
    search_id: None,
    default: CornerRadiusStyle::default,
    parse: |value| value.as_str().and_then(CornerRadiusStyle::parse),
};

pub const WINDOW_FRAME: Setting<WindowFrame> = Setting {
    key: "ui.windowFrame",
    search_id: Some("appearance-window-frame"),
    default: WindowFrame::default,
    parse: |value| value.as_str().and_then(WindowFrame::parse),
};

pub const SHOW_TOC: Setting<bool> = Setting {
    key: "ui.showToc",
    search_id: Some("general-editor-table-of-contents"),
    default: on,
    parse: boolean,
};

pub const SIDEBAR_VISIBILITY: Setting<SidebarVisibility> = Setting {
    key: "ui.sidebarVisibility",
    search_id: Some("sidebar-layout"),
    default: SidebarVisibility::default,
    parse: SidebarVisibility::from_value,
};

pub const SIDEBAR_ORDER: Setting<Vec<SidebarItem>> = Setting {
    key: "ui.sidebarOrder",
    search_id: Some("sidebar-layout"),
    default: default_sidebar_order,
    parse: sidebar_order_from_value,
};

pub const SIDEBAR_CALENDAR: Setting<SidebarCalendarSettings> = Setting {
    key: "ui.sidebarCalendar",
    search_id: Some("sidebar-calendar"),
    default: SidebarCalendarSettings::default,
    parse: SidebarCalendarSettings::from_value,
};

pub const SHOW_FILE_TREE_FOLDER_COUNTS: Setting<bool> = Setting {
    key: "ui.fileTree.showFolderFileCounts",
    search_id: Some("general-file-tree-folder-counts"),
    default: off,
    parse: boolean,
};

pub const FILE_TREE_SORT_MODE: Setting<FileTreeSortMode> = Setting {
    key: "ui.fileTree.sortMode",
    search_id: Some("general-file-tree-sort"),
    default: FileTreeSortMode::default,
    parse: |value| value.as_str().and_then(FileTreeSortMode::parse),
};

pub const FOLIO_MODE: Setting<bool> = Setting {
    key: "ui.folioMode",
    search_id: Some("appearance-layout-folio-mode"),
    default: on,
    parse: boolean,
};

pub const FOLIO_SORT_MODE: Setting<FileTreeSortMode> = Setting {
    key: "ui.folio.sortMode",
    search_id: Some("appearance-layout-folio-sort"),
    default: FileTreeSortMode::default,
    parse: |value| value.as_str().and_then(FileTreeSortMode::parse),
};

pub const FOLIO_VISIBILITY: Setting<FolioVisibility> = Setting {
    key: "ui.folio.visibility",
    search_id: Some("folio-notes-list"),
    default: FolioVisibility::default,
    parse: FolioVisibility::from_value,
};

pub const SHOW_TASK_PROGRESS_RINGS: Setting<bool> = Setting {
    key: "ui.showTaskProgressRings",
    search_id: Some("appearance-layout-task-progress-rings"),
    default: on,
    parse: boolean,
};

pub const FOLIO_NOTES_WIDTH: Setting<u32> = Setting {
    key: "ui.folio.notesWidth",
    search_id: None,
    default: default_folio_notes_width,
    parse: folio_notes_width,
};

pub const NOTE_SIDE_PEEK: Setting<bool> = Setting {
    key: "ui.noteSidePeek",
    search_id: Some("appearance-layout-note-side-peek"),
    default: off,
    parse: boolean,
};

pub const DEVELOPER_MODE: Setting<bool> = Setting {
    key: "ui.developerMode",
    search_id: Some("about-developer-mode"),
    default: off,
    parse: boolean,
};

pub const DIAGNOSTIC_LOGGING: Setting<bool> = Setting {
    key: "ui.diagnosticLogging",
    search_id: Some("developer-diagnostic-logging"),
    default: off,
    parse: boolean,
};

pub const COMMUNITY_INVITE: Setting<bool> = Setting {
    key: "ui.communityInvite",
    search_id: Some("about-community-invite"),
    default: on,
    parse: boolean,
};

pub const RESUME_LAST_SESSION: Setting<bool> = Setting {
    key: "ui.resumeLastSession",
    search_id: Some("general-resume-last-session"),
    default: off,
    parse: boolean,
};
