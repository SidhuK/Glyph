mod ai_claude_code;
mod ai_codex;
mod ai_cursor;
mod ai_grok;
mod ai_opencode;
mod ai_pi;
mod ai_rig;
mod app_exit;
mod app_icon;
mod apple_calendar;
mod custom_theme;
mod daily_note_rollover;
mod databases;
mod deeplink;
mod diagnostics;
mod external_markdown;
mod file_tree_appearance;
mod floating_window;
mod git_sync;
mod glyph_paths;
mod index;
mod io_atomic;
mod license;
mod list_collapse_state;
#[cfg(target_os = "macos")]
mod macos_clipboard;
#[cfg(target_os = "macos")]
mod macos_webkit_defaults;
mod menu_manifest;
mod native_prompt;
mod net;
mod note_mutation;
mod notes;
mod paths;
mod pinned_files;
mod print;
mod quick_search;
mod release_channels;
mod space;
mod space_asset_protocol;
mod space_fs;
mod system_fonts;
mod tag_appearance;
mod tag_refactor;
pub(crate) mod utils;
mod window_geometry;

use serde::Serialize;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Mutex,
};
use std::time::Duration;
use tauri::menu::{
    Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu, SubmenuBuilder, HELP_SUBMENU_ID,
    WINDOW_SUBMENU_ID,
};
use tauri::{Emitter, Manager, RunEvent, State, Theme, WindowEvent};
use tracing::{error, warn};

#[cfg(target_os = "macos")]
use window_vibrancy::{apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial};

use floating_window::{
    apply_floating_window_vibrancy, is_floating_window_label, QUICK_NOTE_WINDOW_LABEL,
    QUICK_SEARCH_WINDOW_LABEL,
};
use tauri::WebviewWindowBuilder;

static RECENT_SPACES_MENU_REVISION: AtomicU64 = AtomicU64::new(0);
static MAIN_WINDOW_LOCK: Mutex<()> = Mutex::new(());
const SPACE_MENU_ID: &str = "space.menu";
const RECENT_SPACES_MENU_ID: &str = "space.recent.menu";

fn space_is_open(state: &space::SpaceState) -> bool {
    state
        .root_for_window_label(window_geometry::MAIN_WINDOW_LABEL)
        .is_ok()
}

fn set_menu_item_enabled<R: tauri::Runtime>(
    item: &MenuItemKind<R>,
    id: &str,
    enabled: bool,
) -> tauri::Result<bool> {
    if item.id().as_ref() == id {
        if let Some(menu_item) = item.as_menuitem() {
            menu_item.set_enabled(enabled)?;
            return Ok(true);
        }
        return Ok(false);
    }

    if let Some(submenu) = item.as_submenu() {
        for child in submenu.items()? {
            if set_menu_item_enabled(&child, id, enabled)? {
                return Ok(true);
            }
        }
    }

    Ok(false)
}

fn period_note_menu_flags<R: tauri::Runtime, M: Manager<R>>(app: &M) -> (bool, bool, bool) {
    let Some(state) = app.try_state::<MenuState>() else {
        return (false, false, false);
    };
    let weekly = state
        .weekly_notes
        .lock()
        .map(|guard| *guard)
        .unwrap_or(false);
    let monthly = state
        .monthly_notes
        .lock()
        .map(|guard| *guard)
        .unwrap_or(false);
    let quarterly = state
        .quarterly_notes
        .lock()
        .map(|guard| *guard)
        .unwrap_or(false);
    (weekly, monthly, quarterly)
}

pub(crate) fn set_space_close_menu_enabled<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    enabled: bool,
) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };

    for item in menu.items().map_err(|error| error.to_string())? {
        if set_menu_item_enabled(&item, "space.close", enabled)
            .map_err(|error| error.to_string())?
        {
            break;
        }
    }

    Ok(())
}

pub(crate) fn apply_period_note_menu_enabled<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let space_open = app
        .try_state::<space::SpaceState>()
        .map(|state| space_is_open(&state))
        .unwrap_or(false);
    let (weekly, monthly, quarterly) = period_note_menu_flags(app);
    let flags = [
        ("file.open_weekly_note", space_open && weekly),
        ("file.open_monthly_note", space_open && monthly),
        ("file.open_quarterly_note", space_open && quarterly),
    ];
    for (id, enabled) in flags {
        for item in menu.items().map_err(|error| error.to_string())? {
            if set_menu_item_enabled(&item, id, enabled).map_err(|error| error.to_string())? {
                break;
            }
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct AppInfo {
    name: String,
    version: String,
    identifier: String,
}

#[derive(Clone, Serialize)]
struct AppCommandPayload {
    command_id: String,
}

#[derive(Default)]
struct PendingMenuCommands {
    commands: Vec<AppCommandPayload>,
    collections: Vec<String>,
    shell_ready: bool,
}

#[derive(Default)]
struct MenuState {
    recent_spaces: Mutex<Vec<String>>,
    show_markdown_menu: Mutex<bool>,
    menu_shortcuts: Mutex<HashMap<String, Option<String>>>,
    menu_labels: Mutex<HashMap<String, String>>,
    pending_commands: Mutex<PendingMenuCommands>,
    weekly_notes: Mutex<bool>,
    monthly_notes: Mutex<bool>,
    quarterly_notes: Mutex<bool>,
}

fn default_menu_label(id: &str) -> String {
    match id {
        "app.about" => "About Glyph".to_string(),
        "app.settings" => "Settings…".to_string(),
        "menu.file" => "File".to_string(),
        "menu.edit" => "Edit".to_string(),
        "menu.markdown" => "Markdown".to_string(),
        "editor.text_color.menu" => "Text Color".to_string(),
        "editor.text_highlight.menu" => "Text Highlight".to_string(),
        "menu.ai" => "AI".to_string(),
        "menu.space" => "Space".to_string(),
        "space.recent.menu" => "Spaces".to_string(),
        "space.recent.empty" => "No Spaces".to_string(),
        "menu.window" => "Window".to_string(),
        "menu.help" => "Help".to_string(),
        _ => menu_manifest::command_for_menu_id(id)
            .map(|command| command.label.clone())
            .unwrap_or_else(|| id.to_string()),
    }
}

fn menu_label(menu_labels: &HashMap<String, String>, id: &str) -> String {
    menu_labels
        .get(id)
        .cloned()
        .unwrap_or_else(|| default_menu_label(id))
}

fn menu_item_with_shortcut<R: tauri::Runtime, M: Manager<R>>(
    app: &M,
    menu_labels: &HashMap<String, String>,
    menu_shortcuts: &HashMap<String, Option<String>>,
    id: &str,
    enabled: bool,
    default_accelerator: Option<&str>,
) -> tauri::Result<MenuItem<R>> {
    let manifest_command = menu_manifest::command_for_menu_id(id);
    let manifest_accelerator = manifest_command
        .and_then(|command| command.default_binding.as_ref())
        .map(menu_manifest::accelerator_for_shortcut);
    let accelerator = match menu_shortcuts.get(id) {
        Some(override_val) => override_val.clone(),
        None => manifest_accelerator.or_else(|| default_accelerator.map(str::to_string)),
    };
    let label = menu_label(menu_labels, id);
    MenuItem::with_id(app, id, label, enabled, accelerator.as_deref())
}

#[derive(Clone, Serialize)]
struct OpenRecentSpacePayload {
    path: String,
}

fn format_recent_space_label(path: &str) -> String {
    let normalized = path.replace('\\', "/").trim_end_matches('/').to_string();
    let name = normalized
        .rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
        .unwrap_or(path);
    if name == path {
        name.to_string()
    } else {
        format!("{name} — {path}")
    }
}

fn next_recent_spaces_menu_revision() -> u64 {
    RECENT_SPACES_MENU_REVISION.fetch_add(1, Ordering::Relaxed) + 1
}

fn recent_space_item_id(revision: u64, index: usize) -> String {
    format!("space.recent.{revision}.{index}")
}

fn recent_space_none_item_id(revision: u64) -> String {
    format!("space.recent.{revision}.none")
}

fn parse_recent_space_index(id: &str) -> Option<usize> {
    let (_, index) = id.strip_prefix("space.recent.")?.rsplit_once('.')?;
    index.parse::<usize>().ok()
}

#[cfg(test)]
mod tests {
    use super::parse_recent_space_index;

    #[test]
    fn parse_recent_space_index_supports_revisioned_ids() {
        assert_eq!(parse_recent_space_index("space.recent.42.3"), Some(3));
    }

    #[test]
    fn parse_recent_space_index_ignores_non_space_items() {
        assert_eq!(parse_recent_space_index("space.recent.42.none"), None);
        assert_eq!(parse_recent_space_index("space.recent.menu"), None);
        assert_eq!(parse_recent_space_index("space.open"), None);
    }
}

fn build_recent_spaces_submenu<R: tauri::Runtime, M: Manager<R>>(
    app: &M,
    recent_spaces: &[String],
    menu_labels: &HashMap<String, String>,
) -> tauri::Result<Submenu<R>> {
    let revision = next_recent_spaces_menu_revision();
    let mut builder = SubmenuBuilder::with_id(
        app,
        RECENT_SPACES_MENU_ID,
        menu_label(menu_labels, "space.recent.menu"),
    );
    if recent_spaces.is_empty() {
        let none = MenuItem::with_id(
            app,
            recent_space_none_item_id(revision),
            menu_label(menu_labels, "space.recent.empty"),
            false,
            None::<&str>,
        )?;
        builder = builder.item(&none);
        return builder.build();
    }

    for (index, path) in recent_spaces.iter().enumerate() {
        builder = builder.text(
            recent_space_item_id(revision, index),
            format_recent_space_label(path),
        );
    }
    builder.build()
}

fn find_submenu_by_id<R: tauri::Runtime>(item: &MenuItemKind<R>, id: &str) -> Option<Submenu<R>> {
    if item.id().as_ref() == id {
        return item.as_submenu().cloned();
    }

    let submenu = item.as_submenu()?;
    for child in submenu.items().ok()? {
        if let Some(found) = find_submenu_by_id(&child, id) {
            return Some(found);
        }
    }
    None
}

fn try_update_recent_spaces_submenu<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    recent_spaces: &[String],
    menu_labels: &HashMap<String, String>,
) -> Result<bool, String> {
    let Some(menu) = app.menu() else {
        return Ok(false);
    };

    let mut target: Option<Submenu<R>> = None;
    for item in menu.items().map_err(|error| error.to_string())? {
        if let Some(found) = find_submenu_by_id(&item, RECENT_SPACES_MENU_ID) {
            target = Some(found);
            break;
        }
    }

    let Some(submenu) = target else {
        return Ok(false);
    };
    let revision = next_recent_spaces_menu_revision();

    submenu
        .set_text(menu_label(menu_labels, "space.recent.menu"))
        .map_err(|error| error.to_string())?;

    while submenu
        .remove_at(0)
        .map_err(|error| error.to_string())?
        .is_some()
    {}

    if recent_spaces.is_empty() {
        let none = MenuItem::with_id(
            app,
            recent_space_none_item_id(revision),
            menu_label(menu_labels, "space.recent.empty"),
            false,
            None::<&str>,
        )
        .map_err(|error| error.to_string())?;
        submenu.append(&none).map_err(|error| error.to_string())?;
        return Ok(true);
    }

    for (index, path) in recent_spaces.iter().enumerate() {
        let item = MenuItem::with_id(
            app,
            recent_space_item_id(revision, index),
            format_recent_space_label(path),
            true,
            None::<&str>,
        )
        .map_err(|error| error.to_string())?;
        submenu.append(&item).map_err(|error| error.to_string())?;
    }

    Ok(true)
}

fn build_main_menu<R: tauri::Runtime, M: Manager<R>>(
    app: &M,
    show_markdown_menu: bool,
    space_open: bool,
    recent_spaces: &[String],
    menu_shortcuts: &HashMap<String, Option<String>>,
    menu_labels: &HashMap<String, String>,
) -> tauri::Result<Menu<R>> {
    #[cfg(target_os = "macos")]
    let app_about = MenuItem::with_id(
        app,
        "app.about",
        menu_label(menu_labels, "app.about"),
        true,
        None::<&str>,
    )?;
    #[cfg(target_os = "macos")]
    let app_settings = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "app.settings",
        true,
        Some("CmdOrCtrl+,"),
    )?;

    #[cfg(target_os = "macos")]
    let app_menu = Submenu::with_items(
        app,
        app.package_info().name.clone(),
        true,
        &[
            &app_about,
            &app_settings,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;

    let open_space = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.open",
        true,
        Some("CmdOrCtrl+O"),
    )?;
    let create_space = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.create",
        true,
        Some("CmdOrCtrl+Shift+N"),
    )?;
    let close_space = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.close",
        space_open,
        None,
    )?;
    let reveal_space =
        menu_item_with_shortcut(app, menu_labels, menu_shortcuts, "space.reveal", true, None)?;
    let open_space_settings = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.settings",
        true,
        None,
    )?;
    let sync_now = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.git_sync_now",
        true,
        None,
    )?;
    let open_git_settings = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "space.git_settings",
        true,
        None,
    )?;
    let new_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.new_note",
        true,
        Some("CmdOrCtrl+N"),
    )?;
    let create_from_template = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.create_from_template",
        true,
        Some("CmdOrCtrl+Shift+M"),
    )?;
    let import_files = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.import_files",
        space_open,
        None,
    )?;
    let import_folder = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.import_folder",
        space_open,
        None,
    )?;
    let (weekly_notes, monthly_notes, quarterly_notes) = period_note_menu_flags(app);
    let open_daily_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.open_daily_note",
        true,
        Some("CmdOrCtrl+Shift+D"),
    )?;
    let open_weekly_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.open_weekly_note",
        space_open && weekly_notes,
        None,
    )?;
    let open_monthly_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.open_monthly_note",
        space_open && monthly_notes,
        None,
    )?;
    let open_quarterly_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.open_quarterly_note",
        space_open && quarterly_notes,
        None,
    )?;
    let save_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.save_note",
        true,
        Some("CmdOrCtrl+S"),
    )?;
    let print_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.print_note",
        show_markdown_menu,
        None,
    )?;
    let export_note_docx = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.export_note_docx",
        show_markdown_menu,
        None,
    )?;
    let close_tab = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "file.close_tab",
        true,
        Some("CmdOrCtrl+W"),
    )?;
    let toggle_ai = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "ai.toggle",
        true,
        Some("CmdOrCtrl+Shift+A"),
    )?;
    let editor_bold =
        menu_item_with_shortcut(app, menu_labels, menu_shortcuts, "editor.bold", true, None)?;
    let editor_italic = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.italic",
        true,
        None,
    )?;
    let editor_underline = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.underline",
        true,
        None,
    )?;
    let editor_strikethrough = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.strikethrough",
        true,
        None,
    )?;
    let editor_link_set = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.link_set",
        true,
        None,
    )?;
    let editor_link_clear = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.link_clear",
        true,
        None,
    )?;
    let editor_heading_1 = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.heading_1",
        true,
        None,
    )?;
    let editor_heading_2 = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.heading_2",
        true,
        None,
    )?;
    let editor_heading_3 = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.heading_3",
        true,
        None,
    )?;
    let editor_collapse_all_headings = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.collapse_all_headings",
        true,
        None,
    )?;
    let editor_expand_all_headings = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.expand_all_headings",
        true,
        None,
    )?;
    let editor_bullet_list = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.bullet_list",
        true,
        None,
    )?;
    let editor_numbered_list = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.numbered_list",
        true,
        None,
    )?;
    let editor_todo_list = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.todo_list",
        true,
        None,
    )?;
    let editor_quote =
        menu_item_with_shortcut(app, menu_labels, menu_shortcuts, "editor.quote", true, None)?;
    let editor_code_block = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.code_block",
        true,
        None,
    )?;
    let editor_mermaid_chart = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.mermaid_chart",
        true,
        None,
    )?;
    let editor_table =
        menu_item_with_shortcut(app, menu_labels, menu_shortcuts, "editor.table", true, None)?;
    let editor_insert_image = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.insert_image",
        true,
        None,
    )?;
    let editor_divider = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.divider",
        true,
        None,
    )?;
    let editor_details_block = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.details_block",
        true,
        None,
    )?;
    let editor_callout_info = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.callout_info",
        true,
        None,
    )?;
    let editor_callout_warning = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.callout_warning",
        true,
        None,
    )?;
    let editor_callout_error = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.callout_error",
        true,
        None,
    )?;
    let editor_callout_success = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.callout_success",
        true,
        None,
    )?;
    let editor_callout_tip = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.callout_tip",
        true,
        None,
    )?;
    let editor_color_gray = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_gray",
        true,
        None,
    )?;
    let editor_color_brown = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_brown",
        true,
        None,
    )?;
    let editor_color_orange = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_orange",
        true,
        None,
    )?;
    let editor_color_yellow = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_yellow",
        true,
        None,
    )?;
    let editor_color_green = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_green",
        true,
        None,
    )?;
    let editor_color_blue = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_blue",
        true,
        None,
    )?;
    let editor_color_purple = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_purple",
        true,
        None,
    )?;
    let editor_color_red = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_red",
        true,
        None,
    )?;
    let editor_color_clear = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.color_clear",
        true,
        None,
    )?;
    let editor_highlight_yellow = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.highlight_yellow",
        true,
        None,
    )?;
    let editor_highlight_blue = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.highlight_blue",
        true,
        None,
    )?;
    let editor_highlight_green = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.highlight_green",
        true,
        None,
    )?;
    let editor_highlight_red = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.highlight_red",
        true,
        None,
    )?;
    let editor_highlight_clear = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "editor.highlight_clear",
        true,
        None,
    )?;
    let attach_current_note = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "ai.attach_current_note",
        true,
        Some("CmdOrCtrl+Alt+A"),
    )?;
    let attach_all_open_notes = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "ai.attach_all_open_notes",
        true,
        Some("CmdOrCtrl+Alt+Shift+A"),
    )?;
    let open_ai_settings =
        menu_item_with_shortcut(app, menu_labels, menu_shortcuts, "ai.settings", true, None)?;
    #[cfg(target_os = "macos")]
    let paste_without_formatting = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "edit.paste_without_formatting",
        true,
        Some("CmdOrCtrl+Alt+Shift+V"),
    )?;
    let recent_spaces_menu = build_recent_spaces_submenu(app, recent_spaces, menu_labels)?;

    let file_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "menu.file"),
        true,
        &[
            &new_note,
            &create_from_template,
            &open_daily_note,
            &open_weekly_note,
            &open_monthly_note,
            &open_quarterly_note,
            &PredefinedMenuItem::separator(app)?,
            &import_files,
            &import_folder,
            &PredefinedMenuItem::separator(app)?,
            &save_note,
            &print_note,
            &export_note_docx,
            &PredefinedMenuItem::separator(app)?,
            &close_tab,
        ],
    )?;

    let ai_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "menu.ai"),
        true,
        &[
            &toggle_ai,
            &PredefinedMenuItem::separator(app)?,
            &attach_current_note,
            &attach_all_open_notes,
            &PredefinedMenuItem::separator(app)?,
            &open_ai_settings,
        ],
    )?;
    let markdown_text_color_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "editor.text_color.menu"),
        true,
        &[
            &editor_color_gray,
            &editor_color_brown,
            &editor_color_orange,
            &editor_color_yellow,
            &editor_color_green,
            &editor_color_blue,
            &editor_color_purple,
            &editor_color_red,
            &PredefinedMenuItem::separator(app)?,
            &editor_color_clear,
        ],
    )?;
    let markdown_text_highlight_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "editor.text_highlight.menu"),
        true,
        &[
            &editor_highlight_yellow,
            &editor_highlight_blue,
            &editor_highlight_green,
            &editor_highlight_red,
            &PredefinedMenuItem::separator(app)?,
            &editor_highlight_clear,
        ],
    )?;
    let markdown_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "menu.markdown"),
        true,
        &[
            &editor_bold,
            &editor_italic,
            &editor_underline,
            &editor_strikethrough,
            &PredefinedMenuItem::separator(app)?,
            &editor_link_set,
            &editor_link_clear,
            &PredefinedMenuItem::separator(app)?,
            &editor_heading_1,
            &editor_heading_2,
            &editor_heading_3,
            &editor_collapse_all_headings,
            &editor_expand_all_headings,
            &PredefinedMenuItem::separator(app)?,
            &editor_bullet_list,
            &editor_numbered_list,
            &editor_todo_list,
            &PredefinedMenuItem::separator(app)?,
            &editor_quote,
            &editor_code_block,
            &editor_mermaid_chart,
            &editor_table,
            &editor_insert_image,
            &editor_divider,
            &editor_details_block,
            &PredefinedMenuItem::separator(app)?,
            &editor_callout_info,
            &editor_callout_warning,
            &editor_callout_error,
            &editor_callout_success,
            &editor_callout_tip,
            &PredefinedMenuItem::separator(app)?,
            &markdown_text_color_menu,
            &markdown_text_highlight_menu,
        ],
    )?;

    let space_menu = Submenu::with_id_and_items(
        app,
        SPACE_MENU_ID,
        menu_label(menu_labels, "menu.space"),
        true,
        &[
            &create_space,
            &open_space,
            &recent_spaces_menu,
            &PredefinedMenuItem::separator(app)?,
            &close_space,
            &reveal_space,
            &PredefinedMenuItem::separator(app)?,
            &open_space_settings,
            &sync_now,
            &open_git_settings,
        ],
    )?;

    let edit_menu = Submenu::with_items(
        app,
        menu_label(menu_labels, "menu.edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            #[cfg(target_os = "macos")]
            &paste_without_formatting,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;

    let window_menu = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        menu_label(menu_labels, "menu.window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;

    let help_shortcuts = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "help.shortcuts",
        true,
        None,
    )?;
    let help_onboarding = menu_item_with_shortcut(
        app,
        menu_labels,
        menu_shortcuts,
        "help.onboarding",
        true,
        None,
    )?;
    const HELP_LINK_GROUPS: &[&[&str]] = &[
        &[
            "help.website",
            "help.changelog",
            "help.privacy",
            "help.terms",
        ],
        &["help.discord", "help.github", "help.x"],
    ];
    let help_menu = {
        let builder =
            SubmenuBuilder::with_id(app, HELP_SUBMENU_ID, menu_label(menu_labels, "menu.help"));
        #[cfg(not(target_os = "macos"))]
        let builder = builder
            .item(&PredefinedMenuItem::about(app, None, None)?)
            .separator();
        let builder = builder
            .item(&help_shortcuts)
            .item(&help_onboarding)
            .separator();
        let mut builder = builder;
        for (group_index, group) in HELP_LINK_GROUPS.iter().enumerate() {
            if group_index > 0 {
                builder = builder.separator();
            }
            for id in *group {
                let item =
                    menu_item_with_shortcut(app, menu_labels, menu_shortcuts, id, true, None)?;
                builder = builder.item(&item);
            }
        }
        builder.build()?
    };

    if show_markdown_menu {
        Menu::with_items(
            app,
            &[
                #[cfg(target_os = "macos")]
                &app_menu,
                &file_menu,
                &edit_menu,
                &markdown_menu,
                &ai_menu,
                &space_menu,
                &window_menu,
                &help_menu,
            ],
        )
    } else {
        Menu::with_items(
            app,
            &[
                #[cfg(target_os = "macos")]
                &app_menu,
                &file_menu,
                &edit_menu,
                &ai_menu,
                &space_menu,
                &window_menu,
                &help_menu,
            ],
        )
    }
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    let package = app.package_info();
    let config = app.config();
    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        identifier: config.identifier.clone(),
    }
}

#[tauri::command]
async fn system_fonts_list() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(system_fonts::list_system_font_families)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn system_monospace_fonts_list() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(system_fonts::list_monospace_font_families)
        .await
        .map_err(|error| error.to_string())?
}

fn is_main_window_label(label: &str) -> bool {
    label == window_geometry::MAIN_WINDOW_LABEL
}

fn focused_editor_window(app: &tauri::AppHandle) -> Option<(String, tauri::WebviewWindow)> {
    app.webview_windows().into_iter().find(|(label, window)| {
        (is_main_window_label(label)
            || label == QUICK_NOTE_WINDOW_LABEL
            || external_markdown::is_external_markdown_window(label))
            && window.is_focused().unwrap_or(false)
    })
}

fn main_window(app: &tauri::AppHandle) -> Result<(tauri::WebviewWindow, bool), String> {
    let _guard = MAIN_WINDOW_LOCK
        .lock()
        .map_err(|_| "failed to lock main window state".to_string())?;

    if let Some(window) = app.get_webview_window(window_geometry::MAIN_WINDOW_LABEL) {
        return Ok((window, false));
    }

    if let Some(state) = app.try_state::<MenuState>() {
        if let Ok(mut pending) = state.pending_commands.lock() {
            pending.shell_ready = false;
        }
    }

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == window_geometry::MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window configuration not found".to_string())?;
    let window = WebviewWindowBuilder::from_config(app, config)
        .map_err(|error| error.to_string())?
        .build()
        .map_err(|error| error.to_string())?;

    window_geometry::install_host_window_persistence(&window);

    #[cfg(target_os = "macos")]
    if let Err(error) = apply_main_window_vibrancy(&window, None) {
        warn!("Failed to apply vibrancy to main window: {error}");
    }

    #[cfg(target_os = "macos")]
    if let Err(error) = disable_window_open_animation(&window) {
        warn!("Failed to disable the main window open animation: {error}");
    }

    Ok((window, true))
}

#[cfg(target_os = "macos")]
fn disable_window_open_animation(window: &tauri::WebviewWindow) -> Result<(), String> {
    let target = window.clone();
    window
        .run_on_main_thread(move || match target.ns_window() {
            Ok(ns_window) => {
                let ns_window = unsafe { &*ns_window.cast::<objc2_app_kit::NSWindow>() };
                ns_window.setAnimationBehavior(objc2_app_kit::NSWindowAnimationBehavior::None);
            }
            Err(error) => warn!("Failed to read the main NSWindow: {error}"),
        })
        .map_err(|error| error.to_string())
}

const MAIN_WINDOW_FIRST_PAINT_TIMEOUT: Duration = Duration::from_millis(1500);

static MAIN_WINDOW_REVEALED: AtomicBool = AtomicBool::new(false);

pub(crate) fn show_main_window_for_app(app: &tauri::AppHandle) -> Result<(), String> {
    let (window, created) = main_window(app)?;
    if created {
        MAIN_WINDOW_REVEALED.store(false, Ordering::SeqCst);
        std::thread::spawn(move || {
            std::thread::sleep(MAIN_WINDOW_FIRST_PAINT_TIMEOUT);
            if MAIN_WINDOW_REVEALED.swap(true, Ordering::SeqCst) {
                return;
            }
            warn!("Main window did not report first paint; showing anyway");
            if let Err(error) = window.show().and_then(|()| window.set_focus()) {
                warn!("Failed to show main window: {error}");
            }
        });
        return Ok(());
    }
    window.show().map_err(|error| error.to_string())?;
    MAIN_WINDOW_REVEALED.store(true, Ordering::SeqCst);
    window.unminimize().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
fn reveal_main_window_after_startup(window: tauri::WebviewWindow) -> Result<(), String> {
    if MAIN_WINDOW_REVEALED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    if let Err(error) = window.show() {
        MAIN_WINDOW_REVEALED.store(false, Ordering::SeqCst);
        return Err(error.to_string());
    }
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
fn read_clipboard_plain_text() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        macos_clipboard::read_plain_text()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn open_external_markdown_from_finder(app: &tauri::AppHandle, path: std::path::PathBuf) {
    let state = app.state::<external_markdown::ExternalMarkdownState>();
    if let Err(error) = external_markdown::open_external_markdown_window(app, &state, path, None) {
        warn!("Failed to open external markdown file: {error}");
    }
}

fn has_external_markdown_windows(app: &tauri::AppHandle) -> bool {
    app.webview_windows()
        .keys()
        .any(|label| external_markdown::is_external_markdown_window(label))
}

#[cfg(target_os = "macos")]
fn handle_opened_urls(app: &tauri::AppHandle, urls: Vec<url::Url>) -> bool {
    for url in urls {
        if url.scheme() != "file" {
            continue;
        }
        match url.to_file_path() {
            Ok(path) => open_external_markdown_from_finder(app, path),
            Err(()) => warn!("Failed to convert opened URL to file path: {url}"),
        }
    }
    has_external_markdown_windows(app)
}

fn emit_menu_command_to_main(app: &tauri::AppHandle, command_id: &str) {
    let _ = app.emit_to(
        window_geometry::MAIN_WINDOW_LABEL,
        "menu:app_command",
        AppCommandPayload {
            command_id: command_id.to_string(),
        },
    );
}

fn dispatch_menu_command_to_main(app: &tauri::AppHandle, command_id: &str) {
    let main_window_missing = app
        .get_webview_window(window_geometry::MAIN_WINDOW_LABEL)
        .is_none();
    let should_queue =
        app.try_state::<MenuState>()
            .is_some_and(|state| match state.pending_commands.lock() {
                Ok(mut pending) if main_window_missing || !pending.shell_ready => {
                    pending.commands.push(AppCommandPayload {
                        command_id: command_id.to_string(),
                    });
                    true
                }
                Ok(_) => false,
                Err(_) => {
                    warn!("Failed to lock pending menu commands");
                    false
                }
            });

    if should_queue {
        if main_window_missing {
            if let Err(error) = show_main_window_for_app(app) {
                warn!("Failed to show main window for menu command {command_id}: {error}");
            }
        }
        return;
    }

    emit_menu_command_to_main(app, command_id);
}

#[tauri::command]
fn set_markdown_menu_visible(app: tauri::AppHandle, visible: bool) -> Result<(), String> {
    let menu_state = app
        .try_state::<MenuState>()
        .ok_or_else(|| "menu state unavailable".to_string())?;
    let recent_spaces = menu_state
        .recent_spaces
        .lock()
        .map_err(|_| "failed to lock recent spaces state".to_string())?
        .clone();
    {
        let mut show_markdown_menu = menu_state
            .show_markdown_menu
            .lock()
            .map_err(|_| "failed to lock markdown menu state".to_string())?;
        if *show_markdown_menu == visible {
            return Ok(());
        }
        *show_markdown_menu = visible;
    }
    let menu_shortcuts = menu_state
        .menu_shortcuts
        .lock()
        .map_err(|_| "failed to lock menu shortcuts state".to_string())?
        .clone();
    let menu_labels = menu_state
        .menu_labels
        .lock()
        .map_err(|_| "failed to lock menu labels state".to_string())?
        .clone();
    let space_open = app
        .try_state::<space::SpaceState>()
        .map(|state| space_is_open(&state))
        .unwrap_or(false);
    let menu = build_main_menu(
        &app,
        visible,
        space_open,
        &recent_spaces,
        &menu_shortcuts,
        &menu_labels,
    )
    .map_err(|error| error.to_string())?;
    app.set_menu(menu).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn set_period_note_menu_enabled(
    app: tauri::AppHandle,
    menu_state: State<'_, MenuState>,
    weekly: bool,
    monthly: bool,
    quarterly: bool,
) -> Result<(), String> {
    *menu_state
        .weekly_notes
        .lock()
        .map_err(|_| "failed to lock weekly notes menu state".to_string())? = weekly;
    *menu_state
        .monthly_notes
        .lock()
        .map_err(|_| "failed to lock monthly notes menu state".to_string())? = monthly;
    *menu_state
        .quarterly_notes
        .lock()
        .map_err(|_| "failed to lock quarterly notes menu state".to_string())? = quarterly;

    apply_period_note_menu_enabled(&app)
}

#[tauri::command]
fn menu_take_pending_commands(
    app: tauri::AppHandle,
    state: State<'_, MenuState>,
) -> Vec<AppCommandPayload> {
    let (commands, collections) = state
        .pending_commands
        .lock()
        .map(|mut pending| {
            pending.shell_ready = true;
            (
                std::mem::take(&mut pending.commands),
                std::mem::take(&mut pending.collections),
            )
        })
        .unwrap_or_default();
    for id in collections {
        quick_search::emit_open_collection(&app, id);
    }
    commands
}

#[tauri::command(rename_all = "snake_case")]
fn set_recent_spaces_menu(
    app: tauri::AppHandle,
    menu_state: State<'_, MenuState>,
    recent_spaces: Vec<String>,
) -> Result<(), String> {
    let current_space_path = app.try_state::<space::SpaceState>().and_then(|state| {
        state
            .root_for_window_label(window_geometry::MAIN_WINDOW_LABEL)
            .ok()
            .map(|path| path.to_string_lossy().to_string())
    });
    let filtered: Vec<String> = recent_spaces
        .into_iter()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .filter(|path| current_space_path.as_deref() != Some(path.as_str()))
        .take(20)
        .collect();

    *menu_state
        .recent_spaces
        .lock()
        .map_err(|_| "failed to lock recent spaces state".to_string())? = filtered.clone();

    let menu_labels = menu_state
        .menu_labels
        .lock()
        .map_err(|_| "failed to lock menu labels state".to_string())?
        .clone();

    match try_update_recent_spaces_submenu(&app, &filtered, &menu_labels) {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        Err(error) => {
            warn!("Failed in-place recent spaces menu update, rebuilding menu instead: {error}");
        }
    }

    let show_markdown_menu = *menu_state
        .show_markdown_menu
        .lock()
        .map_err(|_| "failed to lock markdown menu state".to_string())?;
    let menu_shortcuts = menu_state
        .menu_shortcuts
        .lock()
        .map_err(|_| "failed to lock menu shortcuts state".to_string())?
        .clone();
    let space_open = app
        .try_state::<space::SpaceState>()
        .map(|state| space_is_open(&state))
        .unwrap_or(false);
    let menu = build_main_menu(
        &app,
        show_markdown_menu,
        space_open,
        &filtered,
        &menu_shortcuts,
        &menu_labels,
    )
    .map_err(|error| error.to_string())?;
    app.set_menu(menu).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn set_menu_shortcuts(
    app: tauri::AppHandle,
    menu_state: State<'_, MenuState>,
    accelerators: HashMap<String, Option<String>>,
) -> Result<(), String> {
    let unchanged = *menu_state
        .menu_shortcuts
        .lock()
        .map_err(|_| "failed to lock menu shortcuts state".to_string())?
        == accelerators;
    if unchanged {
        return Ok(());
    }
    let recent_spaces = menu_state
        .recent_spaces
        .lock()
        .map_err(|_| "failed to lock recent spaces state".to_string())?
        .clone();
    let show_markdown_menu = *menu_state
        .show_markdown_menu
        .lock()
        .map_err(|_| "failed to lock markdown menu state".to_string())?;
    let menu_labels = menu_state
        .menu_labels
        .lock()
        .map_err(|_| "failed to lock menu labels state".to_string())?
        .clone();
    let space_open = app
        .try_state::<space::SpaceState>()
        .map(|state| space_is_open(&state))
        .unwrap_or(false);
    let menu = build_main_menu(
        &app,
        show_markdown_menu,
        space_open,
        &recent_spaces,
        &accelerators,
        &menu_labels,
    )
    .map_err(|error| {
        error!("failed to build menu with shortcut accelerators: {error}");
        error.to_string()
    })?;
    app.set_menu(menu).map_err(|error| {
        error!("failed to install menu with shortcut accelerators: {error}");
        error.to_string()
    })?;
    *menu_state
        .menu_shortcuts
        .lock()
        .map_err(|_| "failed to lock menu shortcuts state".to_string())? = accelerators;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn set_menu_labels(
    app: tauri::AppHandle,
    menu_state: State<'_, MenuState>,
    labels: HashMap<String, String>,
) -> Result<(), String> {
    let unchanged = *menu_state
        .menu_labels
        .lock()
        .map_err(|_| "failed to lock menu labels state".to_string())?
        == labels;
    if unchanged {
        return Ok(());
    }
    let recent_spaces = menu_state
        .recent_spaces
        .lock()
        .map_err(|_| "failed to lock recent spaces state".to_string())?
        .clone();
    let show_markdown_menu = *menu_state
        .show_markdown_menu
        .lock()
        .map_err(|_| "failed to lock markdown menu state".to_string())?;
    let menu_shortcuts = menu_state
        .menu_shortcuts
        .lock()
        .map_err(|_| "failed to lock menu shortcuts state".to_string())?
        .clone();
    let space_open = app
        .try_state::<space::SpaceState>()
        .map(|state| space_is_open(&state))
        .unwrap_or(false);
    let menu = build_main_menu(
        &app,
        show_markdown_menu,
        space_open,
        &recent_spaces,
        &menu_shortcuts,
        &labels,
    )
    .map_err(|error| {
        error!("failed to build menu with labels: {error}");
        error.to_string()
    })?;
    app.set_menu(menu).map_err(|error| {
        error!("failed to install menu with labels: {error}");
        error.to_string()
    })?;
    *menu_state
        .menu_labels
        .lock()
        .map_err(|_| "failed to lock menu labels state".to_string())? = labels;
    if let Err(error) = app_icon::refresh_badge(&app) {
        warn!("Failed to refresh app icon badge: {error}");
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn apply_main_window_vibrancy(
    window: &tauri::WebviewWindow,
    theme: Option<&str>,
) -> Result<(), String> {
    let material = match theme {
        Some("dark") => NSVisualEffectMaterial::HudWindow,
        _ => NSVisualEffectMaterial::Sidebar,
    };
    clear_main_window_vibrancy(window)?;
    apply_vibrancy(window, material, None, Some(6.0)).map_err(|error| error.to_string())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn apply_main_window_vibrancy(
    _window: &tauri::WebviewWindow,
    _theme: Option<&str>,
) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn clear_main_window_vibrancy(window: &tauri::WebviewWindow) -> Result<(), String> {
    clear_vibrancy(window)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(not(target_os = "macos"))]
fn clear_main_window_vibrancy(_window: &tauri::WebviewWindow) -> Result<(), String> {
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn set_window_vibrancy_theme(window: tauri::WebviewWindow, theme: String) -> Result<(), String> {
    let normalized = theme.trim().to_ascii_lowercase();
    let is_floating = is_floating_window_label(window.label());
    let apply = |theme: Option<&str>| -> Result<(), String> {
        if is_floating {
            apply_floating_window_vibrancy(&window)
        } else {
            apply_main_window_vibrancy(&window, theme)
        }
    };
    match normalized.as_str() {
        "dark" => {
            window
                .set_theme(Some(Theme::Dark))
                .map_err(|error| error.to_string())?;
            apply(Some("dark"))
        }
        "light" => {
            window
                .set_theme(Some(Theme::Light))
                .map_err(|error| error.to_string())?;
            apply(Some("light"))
        }
        "system-dark" => {
            window.set_theme(None).map_err(|error| error.to_string())?;
            apply(Some("dark"))
        }
        "system-light" => {
            window.set_theme(None).map_err(|error| error.to_string())?;
            apply(Some("light"))
        }
        "none" | "" => {
            window.set_theme(None).map_err(|error| error.to_string())?;
            if is_floating {
                apply_floating_window_vibrancy(&window)
            } else {
                clear_main_window_vibrancy(&window)
            }
        }
        _ => Err(format!("unknown vibrancy theme: {normalized}")),
    }
}

pub fn run() {
    diagnostics::init_tracing();

    #[cfg(target_os = "macos")]
    macos_webkit_defaults::configure_continuous_spell_checking();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Err(error) = show_main_window_for_app(app) {
                warn!("Failed to focus main window for second instance: {error}");
            }
        }))
        .register_asynchronous_uri_scheme_protocol("glyphasset", |ctx, request, responder| {
            space_asset_protocol::handle(ctx, request, responder);
        })
        .menu(|app| build_main_menu(app, false, false, &[], &HashMap::new(), &HashMap::new()))
        .on_menu_event(|app, event| match event.id().as_ref() {
            id if id.starts_with("space.recent.") => {
                let Some(index) = parse_recent_space_index(id) else {
                    return;
                };
                let Some(menu_state) = app.try_state::<MenuState>() else {
                    return;
                };
                let Ok(recent_spaces) = menu_state.recent_spaces.lock() else {
                    return;
                };
                let Some(path) = recent_spaces.get(index).cloned() else {
                    return;
                };
                let Some(space_state) = app.try_state::<space::SpaceState>() else {
                    return;
                };
                let current_path = space_state
                    .root_for_window_label(window_geometry::MAIN_WINDOW_LABEL)
                    .ok()
                    .map(|path| path.to_string_lossy().to_string());
                if current_path.as_deref() == Some(path.as_str()) {
                    return;
                }
                let _ = app.emit_to(
                    window_geometry::MAIN_WINDOW_LABEL,
                    "menu:open_recent_space",
                    OpenRecentSpacePayload { path },
                );
            }
            "file.print_note" => {
                dispatch_menu_command_to_main(app, "print-note");
            }
            "file.export_note_docx" => {
                dispatch_menu_command_to_main(app, "export-note-docx");
            }
            "file.close_tab" => {
                if let Some((label, _window)) = focused_editor_window(app) {
                    if external_markdown::is_external_markdown_window(&label) {
                        let _ = app.emit_to(
                            label,
                            "menu:app_command",
                            AppCommandPayload {
                                command_id: "close-active-tab".to_string(),
                            },
                        );
                        return;
                    }
                }
                dispatch_menu_command_to_main(app, "close-active-tab");
            }
            #[cfg(target_os = "macos")]
            "edit.paste_without_formatting" => {
                if let Some((label, _window)) = focused_editor_window(app) {
                    let _ = app.emit_to(
                        label,
                        "menu:app_command",
                        AppCommandPayload {
                            command_id: "paste_without_formatting".to_string(),
                        },
                    );
                }
            }
            id => {
                let Some(command) = menu_manifest::command_for_menu_id(id) else {
                    return;
                };
                dispatch_menu_command_to_main(app, &command.id);
            }
        })
        .setup(|app| {
            if let Err(error) = diagnostics::init(app.handle()) {
                warn!("Failed to initialize diagnostic logging: {error}");
            }
            if let Err(error) = app_icon::restore(app.handle()) {
                warn!("Failed to restore app icon: {error}");
            }
            if let Err(error) = index::paths::init_index_root(app.handle()) {
                error!("Failed to initialize app-support index root: {error}");
                return Err(std::io::Error::other(error).into());
            }

            #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(error) = app.deep_link().register_all() {
                    warn!("Failed to register deeplink schemes: {error}");
                }
            }

            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        if url.scheme() == "glyph" {
                            deeplink::handle_url(
                                &handle,
                                url.as_str(),
                                deeplink::DeeplinkSource::Os,
                            );
                        }
                    }
                });
                deeplink::consume_startup_url(app.handle());
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }

            if is_floating_window_label(window.label()) {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    WindowEvent::Focused(false) if window.label() == QUICK_SEARCH_WINDOW_LABEL => {
                        if let Err(error) = window.hide() {
                            warn!("Failed to hide quick search on blur: {error}");
                        }
                    }
                    _ => {}
                }
            }

            if external_markdown::is_external_markdown_window(window.label()) {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.emit("external-markdown:close_requested", ());
                    }
                    WindowEvent::Destroyed => {
                        let state = window.state::<external_markdown::ExternalMarkdownState>();
                        if let Err(error) = external_markdown::forget_external_markdown_window(
                            &state,
                            window.label(),
                        ) {
                            warn!("Failed to forget external markdown window: {error}");
                        }
                    }
                    _ => {}
                }
            }

            if is_main_window_label(window.label()) {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        if let Err(error) = window.hide() {
                            warn!("Failed to hide main window on close: {error}");
                        }
                    }
                    WindowEvent::Destroyed => {
                        if let Some(state) = window.app_handle().try_state::<MenuState>() {
                            if let Ok(mut pending) = state.pending_commands.lock() {
                                pending.shell_ready = false;
                            }
                        }
                    }
                    _ => {}
                }
            }
        })
        .manage(ai_rig::AiState::default())
        .manage(ai_codex::state::CodexState::default())
        .manage(git_sync::GitSyncState::default())
        .manage(space::SpaceState::default())
        .manage(app_exit::AppExitState::default())
        .manage(external_markdown::ExternalMarkdownState::default())
        .manage(deeplink::DeeplinkState::default())
        .manage(MenuState::default())
        .manage(floating_window::FloatingShortcutState::default())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_deep_link::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            deeplink::deeplink_open,
            deeplink::deeplink_take_pending,
            release_channels::updater_check_release_channel,
            system_fonts_list,
            system_monospace_fonts_list,
            floating_window::show_quick_note_window,
            floating_window::hide_quick_note_window,
            floating_window::show_quick_search_window,
            floating_window::hide_quick_search_window,
            floating_window::fit_quick_search_window,
            quick_search::quick_search_open_in_main,
            reveal_main_window_after_startup,
            read_clipboard_plain_text,
            floating_window::set_quick_note_global_shortcut,
            floating_window::set_quick_search_global_shortcut,
            set_markdown_menu_visible,
            set_period_note_menu_enabled,
            set_recent_spaces_menu,
            set_menu_shortcuts,
            set_menu_labels,
            app_icon::app_set_icon,
            diagnostics::commands::diagnostics_sync_logging,
            diagnostics::commands::diagnostics_log_frontend,
            diagnostics::commands::diagnostics_clear_logs,
            diagnostics::commands::diagnostics_export_logs,
            menu_take_pending_commands,
            set_window_vibrancy_theme,
            external_markdown::open_external_markdown_path,
            external_markdown::external_markdown_window_path,
            external_markdown::external_markdown_window_rel_path,
            external_markdown::external_markdown_read,
            external_markdown::external_markdown_write,
            external_markdown::external_markdown_reveal,
            external_markdown::external_markdown_finish_close,
            custom_theme::custom_theme_read,
            custom_theme::custom_theme_write,
            print::document_print_current_window,
            print::document_write_docx,
            print::document_read_images_batch,
            license::commands::license_bootstrap_status,
            license::commands::license_activate,
            license::commands::license_clear_local,
            ai_rig::commands::ai_profiles_list,
            ai_rig::commands::ai_active_profile_get,
            ai_rig::commands::ai_active_profile_set,
            ai_rig::commands::ai_profile_upsert,
            ai_rig::commands::ai_secret_set,
            ai_rig::commands::ai_secret_clear,
            ai_rig::commands::ai_secret_status,
            ai_rig::commands::ai_chat_start,
            ai_rig::commands::ai_chat_cancel,
            ai_rig::commands::ai_chat_history_list,
            ai_rig::commands::ai_chat_history_get,
            ai_rig::context::ai_context_index,
            ai_rig::context::ai_context_build,
            ai_rig::models::ai_models_list,
            databases::commands::databases_list,
            databases::commands::databases_get,
            databases::commands::databases_create,
            databases::commands::databases_update,
            databases::commands::databases_set_pinned,
            databases::commands::databases_delete,
            databases::commands::databases_query_rows,
            databases::lanes::databases_lane_values,
            databases::lanes::databases_rename_lane,
            databases::status_replace::databases_status_usage,
            databases::status_replace::databases_replace_statuses,
            databases::status_replace::databases_restore_statuses,
            native_prompt::native_text_prompt,
            databases::commands::databases_update_cell,
            databases::commands::databases_create_row,
            databases::commands::databases_preview_context,
            databases::commands::databases_status_colors_get,
            databases::commands::databases_status_color_set,
            daily_note_rollover::commands::daily_note_rollover_candidates,
            daily_note_rollover::commands::daily_note_rollover_move,
            file_tree_appearance::commands::file_tree_appearance_list,
            file_tree_appearance::commands::file_tree_appearance_set,
            file_tree_appearance::commands::file_tree_appearance_rename_path,
            file_tree_appearance::commands::file_tree_appearance_delete_path,
            list_collapse_state::list_collapse_state_get,
            list_collapse_state::list_collapse_state_set,
            tag_appearance::commands::tag_appearance_list,
            tag_appearance::commands::tag_appearance_set,
            tag_refactor::commands::tag_refactor_plan,
            tag_refactor::commands::tag_refactor_apply,
            pinned_files::commands::pinned_files_list,
            pinned_files::commands::pinned_files_toggle,
            pinned_files::commands::pinned_files_rename_path,
            pinned_files::commands::pinned_files_delete_path,
            index::commands::index_rebuild,
            index::commands::index_sync,
            index::commands::search_advanced,
            index::commands::search_parse_and_run,
            index::commands::index_set_people_mentions_as_tags_enabled,
            notes::archive::archived_paths,
            notes::archive::notes_set_archived,
            notes::archived_folders::folder_set_archived,
            index::commands::all_docs_list,
            index::commands::all_docs_activity,
            index::commands::all_docs_count,
            index::calendar::index_calendar_activity,
            index::calendar::index_calendar_notes_for_date,
            apple_calendar::apple_calendar_access,
            apple_calendar::apple_calendar_request_access,
            apple_calendar::apple_calendar_list,
            apple_calendar::apple_calendar_events,
            apple_calendar::apple_calendar_event_notes,
            index::commands::tags_list,
            index::commands::people_list,
            index::commands::task_summaries_for_paths,
            index::checklists::commands::tasks_query,
            index::checklists::commands::tasks_update_batch,
            index::checklists::commands::tasks_create,
            index::commands::backlinks,
            index::commands::unlinked_mentions,
            index::commands::note_relationships,
            index::commands::note_local_connections,
            index::commands::space_connections,
            space_fs::list::space_list_dir,
            space_fs::list::space_list_markdown_files,
            space_fs::list::space_list_non_markdown_files,
            space_fs::link_ops::space_resolve_wikilink,
            space_fs::link_ops::space_read_wiki_embeds_batch,
            space_fs::link_ops::space_missing_wikilinks_batch,
            space_fs::link_ops::space_resolve_image_wikilink,
            space_fs::link_ops::space_resolve_markdown_link,
            space_fs::link_ops::space_resolve_image_sources_batch,
            space_fs::link_ops::space_suggest_links,
            space_fs::summary::space_dir_children_summary,
            space_fs::read_write::text::space_read_text,
            space_fs::read_write::preview::space_read_text_preview,
            space_fs::read_write::preview::space_read_text_previews_batch,
            space_fs::read_write::binary::space_save_pasted_image,
            space_fs::read_write::binary::space_import_images,
            space_fs::read_write::pdf::space_read_pdf,
            space_fs::read_write::pdf::space_write_pdf,
            space_fs::read_write::import::space_import_paths,
            space_fs::read_write::text::space_write_text,
            space_fs::read_write::text::space_link_unlinked_mentions,
            space_fs::read_write::text::space_open_or_create_text,
            space_fs::read_write::attachments::space_scan_attachments,
            space_fs::read_write::attachments::space_trash_unused_attachments,
            space_fs::read_write::paths::space_create_dir,
            space_fs::read_write::paths::space_duplicate_path,
            space_fs::read_write::paths::space_rename_path,
            space_fs::read_write::paths::space_delete_path,
            space_fs::read_write::paths::space_resolve_abs_path,
            space_fs::read_write::paths::space_existing_files,
            space_fs::read_write::paths::space_reveal_path,
            space_fs::read_write::paths::space_relativize_path,
            notes::properties::note_frontmatter_parse_properties,
            notes::property_edit::note_frontmatter_edit_property,
            git_sync::commands::git_sync_status_read,
            git_sync::commands::git_sync_config_read,
            git_sync::commands::git_sync_config_update,
            git_sync::commands::git_sync_run,
            git_sync::commands::git_sync_commit_message_prompt,
            git_sync::commands::git_history_list,
            git_sync::commands::git_history_diff,
            git_sync::commands::git_history_note_text,
            space::commands::space_create,
            space::commands::space_create_named,
            space::commands::space_open,
            space::commands::space_get_current,
            space::commands::space_get_current_info,
            space::commands::space_close,
            app_exit::app_confirm_exit,
            app_exit::app_register_exit_listener,
            app_exit::app_report_exit_listener_failure
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run({
            let mut initial_launch_pending = true;
            let mut initial_launch_received_file_open = false;
            move |app_handle, event| match event {
                RunEvent::ExitRequested { api, .. } => {
                    if !app_exit::handle_exit_requested(app_handle, &api) {
                        window_geometry::flush_host_window_geometry(app_handle);
                    }
                }
                RunEvent::Exit => {
                    window_geometry::flush_host_window_geometry(app_handle);
                }
                #[cfg(target_os = "macos")]
                RunEvent::Opened { urls } => {
                    let received_file_open = handle_opened_urls(app_handle, urls);
                    if initial_launch_pending {
                        initial_launch_received_file_open |= received_file_open;
                    }
                }
                RunEvent::MainEventsCleared if initial_launch_pending => {
                    initial_launch_pending = false;
                    let has_pending_deeplink = app_handle
                        .try_state::<deeplink::DeeplinkState>()
                        .is_some_and(|state| state.has_pending());
                    if !initial_launch_received_file_open || has_pending_deeplink {
                        if let Err(error) = show_main_window_for_app(app_handle) {
                            warn!("Failed to show main window: {error}");
                        }
                    }
                    if let Some(state) = app_handle.try_state::<deeplink::DeeplinkState>() {
                        state.mark_startup_complete();
                    }
                }
                #[cfg(target_os = "macos")]
                RunEvent::Reopen { .. } if !initial_launch_pending => {
                    if let Err(error) = show_main_window_for_app(app_handle) {
                        warn!("Failed to show main window: {error}");
                    }
                }
                _ => {}
            }
        });
}
