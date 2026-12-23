use serde::Serialize;
use serde_json::{json, Value};

use super::app_settings::*;
use super::editor_settings::*;
use super::shortcut_bindings::SHORTCUT_BINDINGS;
use super::space_settings::*;
use super::*;
use crate::events::CoreEvent;
use crate::language::AppLanguage;
use crate::shortcuts::Shortcut;
use crate::test_support::TestCore;
use crate::EventReceiver;

fn next_change(events: &mut EventReceiver) -> SettingsChange {
    match events.try_next().map(|envelope| envelope.event) {
        Some(CoreEvent::SettingsUpdated(change)) => change,
        other => panic!("expected a settings change, got {other:?}"),
    }
}

fn check<T: Serialize + PartialEq + std::fmt::Debug>(
    setting: &Setting<T>,
    default: T,
    written: &[T],
    invalid: Value,
) {
    let core = TestCore::new();
    assert_eq!(setting.load(&core.settings().entries()), default);
    let mut events = core.subscribe();
    for value in written {
        setting_write(&core, setting, value).unwrap();
        let entries = core.settings().entries();
        assert_eq!(entries[setting.key], serde_json::to_value(value).unwrap());
        assert_eq!(setting.load(&entries), *value);
        assert_eq!(next_change(&mut events).keys, [setting.key]);
    }
    core.store(setting.key, invalid);
    assert_eq!(setting.load(&core.settings().entries()), default);
}

#[test]
fn durable_settings_default_persist_and_announce() {
    check(&EDITOR_COLORFUL_HEADINGS, false, &[true], json!("yes"));
    check(&EDITOR_SPELL_CHECK, true, &[false], json!("yes"));
    check(&EDITOR_RAW_MARKDOWN_VIM_MODE, false, &[true], json!(1));
    check(&EDITOR_SHOW_FORMAT_BAR, true, &[false], json!(null));
    check(&NOTE_SIDE_PEEK, false, &[true], json!("yes"));
    check(&FOLIO_MODE, true, &[false], json!("yes"));
    check(&SHOW_TASK_PROGRESS_RINGS, true, &[false], json!("yes"));
    check(&RESUME_LAST_SESSION, false, &[true], json!("yes"));
    check(&COMMUNITY_INVITE, true, &[false], json!("yes"));
    check(&TRANSLUCENT_APP, false, &[true, false], json!("yes"));
    check(
        &EDITOR_SHOW_FRONTMATTER_IN_EDITOR,
        false,
        &[true],
        json!("yes"),
    );
    check(
        &CORNER_RADIUS_STYLE,
        CornerRadiusStyle::Default,
        &[CornerRadiusStyle::Sharp, CornerRadiusStyle::Round],
        json!("invalid"),
    );
    check(
        &WINDOW_FRAME,
        WindowFrame::Frameless,
        &[WindowFrame::Frame, WindowFrame::Frameless],
        json!("invalid"),
    );
    check(
        &EDITOR_WIDTH_MODE,
        EditorWidthMode::Compact,
        &[EditorWidthMode::Wide, EditorWidthMode::Comfortable],
        json!("invalid"),
    );
    check(
        &LANGUAGE,
        AppLanguage::En,
        &[AppLanguage::Ja, AppLanguage::PtBr],
        json!("system"),
    );
}

#[test]
fn numbers_and_fonts_are_normalized_when_written_and_read() {
    let core = TestCore::new();
    setting_write(&core, &FONT_SIZE, &90).unwrap();
    assert_eq!(core.settings().get("ui.fontSize"), Some(json!(40)));
    core.store("ui.fontSize", json!("large"));
    assert_eq!(FONT_SIZE.load(&core.settings().entries()), 16);
    core.store("ui.folio.notesWidth", json!(300.5));
    assert_eq!(FOLIO_NOTES_WIDTH.load(&core.settings().entries()), 301);
    setting_write(&core, &MONO_FONT_FAMILY, &"  ".to_string()).unwrap();
    assert_eq!(
        core.settings().get("ui.monoFontFamily"),
        Some(json!("JetBrains Mono"))
    );
}

#[test]
fn unknown_keys_and_changes_made_by_another_process_survive_a_write() {
    let core = TestCore::new();
    core.store("future.setting", json!({ "nested": [1, 2] }));
    core.store(
        "space.scopedSettings",
        json!({ "/spaces/work": { "futureField": 7 } }),
    );
    let path = core.dir.join("settings.json");
    let mut on_disk: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    on_disk["other.process"] = json!("kept");
    std::fs::write(&path, on_disk.to_string()).unwrap();

    let scope = SettingsScope::space("/spaces/work");
    space_setting_write(&core, &ARCHIVE_ENABLED, &true, &scope).unwrap();
    setting_write(&core, &SHOW_TOC, &false).unwrap();

    let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["future.setting"], json!({ "nested": [1, 2] }));
    assert_eq!(saved["other.process"], json!("kept"));
    assert_eq!(
        saved["space.scopedSettings"]["/spaces/work"],
        json!({ "futureField": 7, "archiveEnabled": true })
    );
}

#[test]
fn an_unreadable_settings_file_is_kept_as_a_copy() {
    let core = TestCore::new();
    let path = core.dir.join("settings.json");
    std::fs::write(&path, "{ not json").unwrap();
    setting_write(&core, &SHOW_TOC, &false).unwrap();
    let copy = std::fs::read_to_string(path.with_extension("unreadable.json")).unwrap();
    assert_eq!(copy, "{ not json");
}

#[test]
fn derives_the_editor_font_from_the_interface_font_when_unset() {
    let core = TestCore::new();
    core.store("ui.fontFamily", json!("Atkinson Hyperlegible"));
    let settings = settings_load(&core, &SettingsScope::Global);
    assert_eq!(settings.ui.editor_font_family, "Atkinson Hyperlegible");
    assert_eq!(core.settings().get("ui.editorFontFamily"), None);

    setting_write(&core, &EDITOR_FONT_FAMILY, &"Literata".to_string()).unwrap();
    let settings = settings_load(&core, &SettingsScope::Global);
    assert_eq!(settings.ui.font_family, "Atkinson Hyperlegible");
    assert_eq!(settings.ui.editor_font_family, "Literata");
}

#[test]
fn a_missing_custom_theme_falls_back_to_the_shipped_one() {
    let core = TestCore::new();
    core.store("ui.darkThemeId", json!("custom:my-theme"));
    let selected = || {
        settings_load(&core, &SettingsScope::Global)
            .ui
            .dark_theme_id
    };
    assert_eq!(selected(), "glyph-default-dark");
    setting_write(
        &core,
        &CUSTOM_THEMES,
        &vec![crate::themes::custom_theme_template()],
    )
    .unwrap();
    assert_eq!(selected(), "custom:my-theme");
}

#[test]
fn attachment_settings_default_persist_and_validate() {
    let core = TestCore::new();
    let editor = settings_load(&core, &SettingsScope::Global).editor;
    assert_eq!(
        editor.attachment_storage_mode,
        AttachmentStorageMode::NoteFolder
    );
    assert_eq!(editor.attachment_folder, "assets");

    let mut events = core.subscribe();
    let write_folder = |folder: &str| {
        space_setting_write(
            &core,
            &ATTACHMENT_FOLDER,
            &folder.to_string(),
            &SettingsScope::Global,
        )
    };
    write_folder("assets/uploads").unwrap();
    assert_eq!(
        core.settings().get("editor.attachmentFolder"),
        Some(json!("assets/uploads"))
    );
    assert_eq!(next_change(&mut events).keys, ["editor.attachmentFolder"]);
    assert!(write_folder("../secret").unwrap_err().contains(".."));
    assert!(write_folder(".hidden").unwrap_err().contains("hidden"));
}

#[test]
fn a_fresh_space_does_not_inherit_the_older_global_settings() {
    let core = TestCore::new();
    core.store("dailyNotes.folder", json!("Old Daily"));
    core.store("quickNotes.folder", json!("Old Quick"));
    core.store("templates.folder", json!("Old Templates"));
    core.store(
        "templates.dailyNoteTemplate",
        json!("Old Templates/Daily.md"),
    );
    core.store("editor.attachmentStorageMode", json!("specific-folder"));
    core.store("editor.attachmentFolder", json!("old-assets"));

    let settings = settings_load(&core, &SettingsScope::space("/spaces/fresh"));
    assert_eq!(
        settings.current_space_path.as_deref(),
        Some("/spaces/fresh")
    );
    assert_eq!(settings.daily_notes.folder, None);
    assert!(!settings.daily_notes.weekly_notes);
    assert_eq!(settings.quick_notes.folder, "Quick Notes");
    assert_eq!(settings.templates.folder, None);
    assert_eq!(settings.templates.daily_note_template, None);
    assert_eq!(settings.editor.attachment_folder, "assets");

    let global = settings_load(&core, &SettingsScope::Global);
    assert_eq!(global.daily_notes.folder.as_deref(), Some("Old Daily"));
    assert_eq!(global.templates.folder.as_deref(), Some("Old Templates"));
}

#[test]
fn space_settings_are_stored_under_the_space_path() {
    let core = TestCore::new();
    let scope = SettingsScope::space("/spaces/work");
    let folder = |name: &str| Some(name.to_string());
    space_setting_write(&core, &DAILY_NOTES_FOLDER, &folder("Daily"), &scope).unwrap();
    space_setting_write(&core, &QUICK_NOTES_FOLDER, &"Inbox".to_string(), &scope).unwrap();
    settings_set_templates_folder(&core, Some("Templates"), &scope).unwrap();
    space_setting_write(
        &core,
        &ATTACHMENT_STORAGE_MODE,
        &AttachmentStorageMode::SpecificFolder,
        &scope,
    )
    .unwrap();
    assert_eq!(
        core.settings().get("space.scopedSettings"),
        Some(json!({
            "/spaces/work": {
                "dailyNotesFolder": "Daily",
                "quickNotesFolder": "Inbox",
                "templatesFolder": "Templates",
                "attachmentStorageMode": "specific-folder",
            }
        }))
    );
    assert_eq!(core.settings().entries().len(), 1);

    let mut events = core.subscribe();
    settings_set_templates_folder(&core, None, &scope).unwrap();
    let change = next_change(&mut events);
    assert_eq!(change.space_path.as_deref(), Some("/spaces/work"));
    assert_eq!(change.keys.len(), 5);
    assert_eq!(settings_load(&core, &scope).templates.folder, None);
}

#[test]
fn sidebar_layout_fills_in_missing_items() {
    let core = TestCore::new();
    core.store(
        "ui.sidebarOrder",
        json!(["tasks", "nope", "tasks", "agent"]),
    );
    core.store(
        "ui.sidebarVisibility",
        json!({ "agent": true, "newNote": "no" }),
    );
    let ui = settings_load(&core, &SettingsScope::Global).ui;
    assert_eq!(ui.sidebar_order.len(), SidebarItem::ALL.len());
    assert_eq!(
        ui.sidebar_order[..3],
        [SidebarItem::Tasks, SidebarItem::Agent, SidebarItem::NewNote]
    );
    assert!(ui.sidebar_visibility.is_visible(SidebarItem::Agent));
    assert!(ui.sidebar_visibility.is_visible(SidebarItem::NewNote));
    assert!(!ui.sidebar_visibility.is_visible(SidebarItem::Inbox));
}

#[test]
fn folio_hides_only_what_is_turned_off() {
    let core = TestCore::new();
    core.store(
        "ui.folio.visibility",
        json!({ "list": { "tags": false, "date": "no" }, "page": 3, "card": { "year": false } }),
    );
    let mut shown = settings_load(&core, &SettingsScope::Global)
        .ui
        .folio_visibility;
    assert!(!shown.shows(FolioArea::List, FolioDetail::Tags));
    assert!(shown.shows(FolioArea::List, FolioDetail::Date));
    assert!(shown.shows(FolioArea::Page, FolioDetail::Year));
    shown.set(FolioArea::List, FolioDetail::Tags, true);
    assert_eq!(shown, FolioVisibility::default());
    shown.set(FolioArea::Page, FolioDetail::Year, false);
    let stored = serde_json::to_value(&shown).unwrap();
    assert_eq!(stored["page"], json!({ "folders": true, "year": false }));
    assert_eq!(stored["list"].as_object().unwrap().len(), 9);
}

#[test]
fn recent_files_follow_renames_and_removals() {
    let core = TestCore::new();
    for path in ["Work/A.md", "Work/Deep/B.md", "Workshop.md"] {
        recent_file_add(&core, path, "/space").unwrap();
    }
    let paths = || {
        recent_files_list(&core)
            .into_iter()
            .map(|file| file.path)
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(), ["Workshop.md", "Work/Deep/B.md", "Work/A.md"]);
    let rename = RecentFileChange::Rename {
        from: "Work".to_string(),
        to: "Archive".to_string(),
        recursive: true,
    };
    recent_files_apply_change(&core, "/space", &rename).unwrap();
    assert_eq!(
        paths(),
        ["Workshop.md", "Archive/Deep/B.md", "Archive/A.md"]
    );
    let remove = RecentFileChange::Remove {
        path: "Archive/Deep".to_string(),
        recursive: true,
    };
    recent_files_apply_change(&core, "/space", &remove).unwrap();
    assert_eq!(paths(), ["Workshop.md", "Archive/A.md"]);
    recent_file_add(&core, "New.md", "/space").unwrap();
    let rename = RecentFileChange::Rename {
        from: "Workshop.md".to_string(),
        to: "New.md".to_string(),
        recursive: false,
    };
    recent_files_apply_change(&core, "/space", &rename).unwrap();
    assert_eq!(paths(), ["New.md", "Archive/A.md"]);
}

#[test]
fn the_space_registry_keeps_order_and_the_last_twenty() {
    let core = TestCore::new();
    for index in 0..22 {
        registered_space_set_current(&core, &format!("/spaces/{index}")).unwrap();
    }
    registered_space_set_current(&core, "/spaces/5").unwrap();
    let spaces = registered_spaces_list(&core);
    assert_eq!(spaces.len(), 20);
    assert_eq!(spaces[0], "/spaces/2");
    assert_eq!(spaces[19], "/spaces/21");
    registered_space_remove(&core, "/spaces/2").unwrap();
    let settings = settings_load(&core, &SettingsScope::Global);
    assert_eq!(settings.recent_spaces.len(), 19);
    assert_eq!(settings.current_space_path.as_deref(), Some("/spaces/5"));
    assert_eq!(space_display_name("/Users/me/Notes/"), "Notes");
}

fn meta(key: &str) -> Shortcut {
    Shortcut {
        key: key.to_string(),
        meta: true,
        ..Default::default()
    }
}

#[test]
fn shortcuts_use_the_defaults_when_no_override_is_stored() {
    let core = TestCore::new();
    let overrides = settings_load(&core, &SettingsScope::Global).shortcuts;
    assert!(overrides.is_empty());
    let effective = effective_shortcut_bindings(&overrides);
    assert_eq!(effective["open-command-palette"], Some(meta("k")));
    assert_eq!(effective["open-settings"], Some(meta(",")));
}

#[test]
fn a_shortcut_override_is_stored_and_announced() {
    let core = TestCore::new();
    let mut events = core.subscribe();
    let binding = Shortcut {
        shift: true,
        ..meta("k")
    };
    shortcut_binding_set(&core, "open-command-palette", Some(&binding)).unwrap();
    assert_eq!(core.settings().get("shortcuts.version"), Some(json!(1)));
    assert_eq!(
        core.settings().get(SHORTCUT_BINDINGS),
        Some(json!({
            "open-command-palette": {
                "key": "k", "meta": true, "ctrl": false, "alt": false, "shift": true,
            }
        }))
    );
    assert_eq!(next_change(&mut events).keys, [SHORTCUT_BINDINGS]);
    let bindings = shortcut_binding_reset(&core, "open-command-palette").unwrap();
    assert!(bindings.is_empty());
}

#[test]
fn conflicting_shortcuts_are_rejected() {
    let core = TestCore::new();
    let result = shortcut_binding_set(&core, "open-search-palette", Some(&meta("k")));
    assert_eq!(
        result,
        Err("Shortcut already used by open-command-palette".to_string())
    );
}

#[test]
fn malformed_and_conflicting_stored_shortcuts_are_dropped() {
    let core = TestCore::new();
    core.store(
        SHORTCUT_BINDINGS,
        json!({
            "open-command-palette": { "key": "k" },
            "open-search-palette": { "meta": true, "key": "k" },
            "new-note": { "meta": true, "key": "n" },
            "not-a-real-action": { "meta": true, "key": "y" },
        }),
    );
    let overrides = settings_load(&core, &SettingsScope::Global).shortcuts;
    assert!(overrides.is_empty());
    let effective = effective_shortcut_bindings(&overrides);
    assert_eq!(effective["open-command-palette"], Some(meta("k")));
    assert_eq!(effective["open-search-palette"], None);
}
