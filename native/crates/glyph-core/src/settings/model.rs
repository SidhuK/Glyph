use serde::{Deserialize, Serialize};

use super::connections_graph::ConnectionsGraphOptions;
use super::folio_visibility::FolioVisibility;
use super::options::*;
use super::shortcut_bindings::ShortcutBindings;
use super::sidebar::{SidebarCalendarSettings, SidebarItem, SidebarVisibility};
use crate::ai_rig::types::AiAssistantMode;
use crate::dates::DateDisplayFormat;
use crate::language::AppLanguage;
use crate::themes::{CustomTheme, HeadingPaletteId};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub current_space_path: Option<String>,
    pub recent_spaces: Vec<String>,
    pub recent_files: Vec<RecentFile>,
    pub ui: UiSettings,
    pub editor: EditorSettings,
    pub archive: ArchiveSettings,
    pub daily_notes: DailyNotesSettings,
    pub quick_notes: QuickNotesSettings,
    pub note_creation: NoteCreationSettings,
    pub templates: TemplateSettings,
    pub shortcuts: ShortcutBindings,
    pub connections_graph: ConnectionsGraphOptions,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub path: String,
    pub space_path: String,
    pub opened_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    pub ai_enabled: bool,
    pub language: AppLanguage,
    pub date_display_format: DateDisplayFormat,
    pub ai_assistant_mode: AiAssistantMode,
    pub theme: ThemeMode,
    pub release_channel: ReleaseChannel,
    pub custom_themes: Vec<CustomTheme>,
    pub light_theme_id: String,
    pub dark_theme_id: String,
    pub font_family: String,
    pub editor_font_family: String,
    pub heading_font_enabled: bool,
    pub heading_font_family: String,
    pub mono_font_family: String,
    pub font_size: u32,
    pub editor_font_size: u32,
    pub app_icon: AppIcon,
    pub translucent_app: bool,
    pub corner_radius_style: CornerRadiusStyle,
    pub window_frame: WindowFrame,
    pub show_toc: bool,
    pub sidebar_visibility: SidebarVisibility,
    pub sidebar_order: Vec<SidebarItem>,
    pub sidebar_calendar: SidebarCalendarSettings,
    pub show_file_tree_folder_counts: bool,
    pub file_tree_sort_mode: FileTreeSortMode,
    pub folio_mode: bool,
    pub folio_sort_mode: FileTreeSortMode,
    pub folio_visibility: FolioVisibility,
    pub show_task_progress_rings: bool,
    pub folio_notes_width: u32,
    pub note_side_peek: bool,
    pub developer_mode: bool,
    pub diagnostic_logging: bool,
    pub community_invite: bool,
    pub resume_last_session: bool,
    pub show_non_markdown_files: bool,
    pub sidebar_folder_tabs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    pub show_collapsible_headings: bool,
    pub show_collapsible_lists: bool,
    pub show_frontmatter_in_editor: bool,
    pub show_heading_prefixes: bool,
    pub colorful_headings: bool,
    pub heading_palette_id: HeadingPaletteId,
    pub beautiful_tags: bool,
    pub editor_width_mode: EditorWidthMode,
    pub default_editor_mode: EditorViewMode,
    pub enable_people_mentions_as_tags: bool,
    pub raw_markdown_vim_mode: bool,
    pub raw_markdown_live_preview: bool,
    pub spell_check: bool,
    pub show_format_bar: bool,
    pub zen_mode: bool,
    pub focus_mode: FocusMode,
    pub attachment_storage_mode: AttachmentStorageMode,
    pub attachment_folder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveSettings {
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyNotesSettings {
    pub folder: Option<String>,
    pub weekly_notes: bool,
    pub monthly_notes: bool,
    pub quarterly_notes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickNotesSettings {
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteCreationSettings {
    pub default_folder: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateSettings {
    pub folder: Option<String>,
    pub daily_note_template: Option<String>,
    pub weekly_note_template: Option<String>,
    pub monthly_note_template: Option<String>,
    pub quarterly_note_template: Option<String>,
}
