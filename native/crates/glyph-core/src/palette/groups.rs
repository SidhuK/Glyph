use std::collections::{HashMap, HashSet};

use super::query::{PaletteQuery, PaletteScope};
use super::{PaletteResult, PaletteResultKind, PaletteTarget};
use crate::settings::editable_setting;
use crate::settings::{SettingsTab, SETTINGS_TAB_GROUPS};
use crate::shortcuts::CommandCategory;
use crate::ui_text::UiText;
use crate::workspace::tabs::TabId;

pub(super) struct Ranked {
    pub result: PaletteResult,
    pub score: i32,
}

pub(super) fn fold_note_rows(
    ranked: Vec<Ranked>,
    titled: &HashSet<String>,
    open_tabs: &HashMap<String, TabId>,
) -> Vec<Ranked> {
    let mut first_content: HashMap<String, (String, String)> = HashMap::new();
    for Ranked { result, .. } in &ranked {
        if let (Some(path), Some(content)) = (&result.preview_path, &result.content) {
            first_content
                .entry(path.clone())
                .or_insert_with(|| (result.id.clone(), content.snippet.clone()));
        }
    }
    ranked
        .into_iter()
        .filter_map(|mut item| {
            let result = &mut item.result;
            let Some(path) = &result.preview_path else {
                return Some(item);
            };
            let is_titled = titled.contains(path);
            let first = first_content.get(path);
            match result.kind {
                PaletteResultKind::OpenTab if is_titled || first.is_some() => return None,
                PaletteResultKind::Content if is_titled => return None,
                PaletteResultKind::Note => {
                    result.open_tab = open_tabs.get(path).copied();
                    result.content = first.map(|(_, snippet)| super::ContentMatch {
                        snippet: snippet.clone(),
                        index: None,
                        line: None,
                    });
                }
                PaletteResultKind::Content => {
                    if first.is_some_and(|(id, _)| *id == result.id) {
                        result.open_tab = open_tabs.get(path).copied();
                    }
                }
                _ => {}
            }
            Some(item)
        })
        .collect()
}

fn setting_tab(result: &PaletteResult) -> Option<SettingsTab> {
    match result.target {
        PaletteTarget::Setting(id) => editable_setting(id).map(|setting| setting.tab()),
        _ => None,
    }
}

fn tab_position(tab: SettingsTab) -> Option<usize> {
    SETTINGS_TAB_GROUPS
        .iter()
        .flat_map(|group| group.tabs)
        .position(|other| *other == tab)
}

pub(super) fn group_commands(
    group: &mut [PaletteResult],
    categories: &HashMap<&str, Option<CommandCategory>>,
) {
    group.sort_by_key(|result| {
        let category = match &result.target {
            PaletteTarget::Command(id) => categories.get(id.as_str()).copied().flatten(),
            _ => None,
        };
        category
            .and_then(|category| {
                CommandCategory::ALL
                    .iter()
                    .position(|other| *other == category)
            })
            .unwrap_or(usize::MAX)
    });
    for result in group {
        result.group = Some(result.category.clone());
    }
}

pub(super) fn group_settings(group: &mut [PaletteResult], text: &dyn UiText) {
    group.sort_by_key(|result| {
        setting_tab(result)
            .and_then(tab_position)
            .unwrap_or(usize::MAX)
    });
    for result in group {
        result.group = setting_tab(result)
            .map(|tab| tab.label(text))
            .or_else(|| Some(result.category.clone()));
        result.description = None;
    }
}

pub struct PaletteActionsInput<'a> {
    pub query: &'a PaletteQuery,
    pub has_space: bool,
    pub can_ask_ai: bool,
    pub has_matches: bool,
}

pub fn palette_actions(input: PaletteActionsInput, text: &dyn UiText) -> Vec<PaletteResult> {
    let typed = input.query.text.trim().to_string();
    if typed.is_empty() || !input.has_space {
        return Vec::new();
    }
    let action = |id: &str, target, key: &str, name| {
        PaletteResult::new(
            format!("action:{id}"),
            PaletteResultKind::Action,
            target,
            text.text(key, &[(name, typed.clone())]),
            String::new(),
        )
    };
    match input.query.scope {
        PaletteScope::All => {
            let mut actions = vec![action(
                "create-note",
                PaletteTarget::CreateNote(typed.clone()),
                "shell:commandPalette.createNote",
                "title",
            )];
            if input.can_ask_ai {
                actions.push(action(
                    "ask-ai",
                    PaletteTarget::AskAi(typed.clone()),
                    "shell:commandPalette.askAi",
                    "query",
                ));
            }
            actions
        }
        PaletteScope::Tags | PaletteScope::People => Vec::new(),
        _ if input.has_matches => Vec::new(),
        _ => vec![action(
            "search-text",
            PaletteTarget::SearchText(typed.clone()),
            "shell:commandPalette.searchNoteText",
            "query",
        )],
    }
}
