use std::collections::HashSet;

use glyph_core::settings::{
    SettingsTab, editable::editable_settings, search::settings_tab_of, settings_search_entries,
};
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{COMMANDS, SettingsDialog, settings_in};
use crate::{
    app::{apply_settings, settings},
    commands::Command,
    i18n::AppText,
    shell::tests::{open_files, open_shell, run},
};

const OFFICIAL_BUILDS: [&str; 8] = [
    "general-trial-status",
    "general-activated",
    "general-license-key",
    "general-activate-glyph",
    "about-updates",
    "about-alpha-releases",
    "about-license-status",
    "about-update-status",
];
const OTHER_CHOICES: [&str; 9] = [
    "ai-configuration",
    "ai-chat-naming-model",
    "ai-reasoning-level",
    "ai-base-url",
    "ai-local-network",
    "space-default-weekly-template",
    "space-default-monthly-template",
    "space-default-quarterly-template",
    "git-branch",
];
const MOST_CONTROLS: usize = 40;
const SET_IN_THE_CONNECTIONS_VIEW: &str = "space-connections-graph";

fn dialog(cx: &mut VisualTestContext) -> Entity<SettingsDialog> {
    cx.update(|window, cx| settings_in(window, cx))
        .expect("settings are open")
}

#[gpui::test]
fn every_setting_can_be_found_and_shown(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    open_files(&[("a.md", "Hello")], &app, &shell, cx);
    cx.update(|_, cx| {
        let mut stored = settings(cx).clone();
        stored.ui.developer_mode = true;
        apply_settings(stored, cx);
    });
    run(Command::OpenSettings, cx);
    let dialog = dialog(cx);
    let entries = settings_search_entries(&AppText);
    let mut missing = Vec::new();
    for entry in entries {
        if entry.id == entry.tab.search_id() {
            continue;
        }
        dialog.update(cx, |dialog, cx| dialog.reveal_entry(&entry, cx));
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
        if dialog.read_with(cx, |dialog, _| dialog.reveal.is_some()) {
            missing.push(entry.id);
        }
    }
    let hidden = [&OFFICIAL_BUILDS[..], &OTHER_CHOICES].concat();
    missing.retain(|id| !hidden.contains(&id.as_str()));
    assert_eq!(missing, [SET_IN_THE_CONNECTIONS_VIEW]);
}

#[test]
fn every_editable_setting_is_searchable_in_its_tab() {
    for setting in editable_settings() {
        assert_eq!(
            settings_tab_of(setting.id),
            Some(setting.tab()),
            "{}",
            setting.id
        );
    }
}

#[gpui::test]
fn commands_open_their_tab(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    open_files(&[("a.md", "Hello")], &app, &shell, cx);
    for (command, tab) in COMMANDS {
        run(command, cx);
        let shown = dialog(cx).read_with(cx, |dialog, _| dialog.tab);
        assert_eq!(shown, tab.unwrap_or(SettingsTab::General));
    }
}

fn accessible_nodes(cx: &mut VisualTestContext) -> serde_json::Value {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = window.debug_a11y_tree_json().expect("the tree is built");
        serde_json::from_str(&tree).expect("the tree is valid")
    })
}

#[gpui::test]
fn every_control_has_a_role_and_a_name(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    open_files(&[("a.md", "Hello")], &app, &shell, cx);
    cx.simulate_accessibility_activation();
    let mut unnamed = Vec::new();
    let mut names = HashSet::new();
    for (command, tab) in COMMANDS {
        run(command, cx);
        let mut seen = 0;
        for _ in 0..MOST_CONTROLS {
            cx.simulate_keystrokes("tab");
            let tree = accessible_nodes(cx);
            let node = tree["gpui_focus"].as_str().map(|id| &tree["nodes"][id]);
            seen += usize::from(node.is_some());
            let name = node.and_then(|node| node["aria"]["label"].as_str());
            if name.is_none_or(str::is_empty) {
                unnamed.push(format!("{tab:?}: {node:?}"));
            }
            names.extend(name.map(str::to_owned));
        }
        assert!(seen > 0, "{tab:?}");
    }
    unnamed.sort();
    unnamed.dedup();
    assert!(unnamed.is_empty(), "{unnamed:#?}");
    for (_, tab) in COMMANDS {
        let label = tab.unwrap_or(SettingsTab::General).label(&AppText);
        assert!(names.contains(label.as_str()), "{label} cannot be reached");
    }
}
