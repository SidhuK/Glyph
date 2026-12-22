use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::query::PaletteQuery;
use super::results::{PaletteInput, PaletteMode, BROAD_GROUP_LIMIT};
use super::{ContentMatch, PaletteResult, PaletteResultKind, PaletteTarget};
use crate::dates::local_date_from_millis;
use crate::dates::localized::{format_localized, DateStyle};
use crate::dates::relative::{compact_relative_time, RelativeTime};
use crate::index::types::SearchResult;
use crate::language::AppLanguage;
use crate::rel_path::{display_folder_from_path, display_name_from_path};
use crate::settings::{
    editable_settings, AppSettings, EditableScope, EditableSetting, SettingControl,
    SettingsSearchEntry,
};
use crate::ui_text::UiText;

fn group_label(kind: PaletteResultKind, text: &dyn UiText) -> String {
    text.text(&format!("shell:commandPalette.groups.{kind}"), &[])
}

fn note_folder(path: &str, title: &str) -> Option<String> {
    let folder = display_folder_from_path(path);
    if folder == title {
        return None;
    }
    let folder = folder
        .strip_suffix(title)
        .and_then(|rest| rest.strip_suffix(" / "))
        .unwrap_or(&folder);
    (!folder.is_empty()).then(|| folder.to_string())
}

fn place_in_folder(result: &mut PaletteResult, path: &str) {
    result.full_folder = note_folder(path, &result.label);
    result.description = result
        .full_folder
        .as_ref()
        .and_then(|folder| folder.rsplit(" / ").next())
        .map(str::to_string);
    result.preview_path = Some(path.to_string());
}

fn commands(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    let suggested = input
        .is_empty()
        .then(|| text.text("shell:commandPalette.groups.suggested", &[]));
    input
        .sources
        .commands
        .iter()
        .enumerate()
        .map(|(index, command)| {
            let category = if command.category_label.is_empty() {
                text.text("shell:commandPalette.sectionGeneral", &[])
            } else {
                command.category_label.clone()
            };
            let mut keywords = vec![command.id.clone()];
            keywords.extend(command.search_terms.iter().cloned());
            PaletteResult {
                keywords,
                is_shown_before_typing: index < BROAD_GROUP_LIMIT,
                rank_boost: if input.mode == PaletteMode::Commands {
                    20
                } else {
                    0
                },
                group: suggested.clone(),
                ..PaletteResult::new(
                    format!("command:{}", command.id),
                    PaletteResultKind::Command,
                    PaletteTarget::Command(command.id.clone()),
                    command.label.clone(),
                    category,
                )
            }
        })
        .collect()
}

fn setting_value_label(
    setting: &EditableSetting,
    settings: &AppSettings,
    value: &Value,
    text: &dyn UiText,
) -> String {
    let value = match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        value => value.to_string(),
    };
    if value.is_empty() {
        return text.text("shell:commandPalette.notSet", &[]);
    }
    setting
        .choices(settings)
        .iter()
        .find(|choice| choice.value == value)
        .map_or(value, |choice| choice.label(text))
}

fn settings(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    let Some(settings) = input.sources.settings else {
        return Vec::new();
    };
    let category = group_label(PaletteResultKind::Setting, text);
    editable_settings()
        .iter()
        .filter(|setting| setting.scope != EditableScope::Space || input.has_space)
        .map(|setting| {
            let entry = SettingsSearchEntry::for_setting(setting.id, setting.tab(), text);
            let value = match input.sources.pending_setting {
                Some((id, value)) if id == setting.id => value.clone(),
                _ => setting.value(settings),
            };
            let is_plain = value.is_boolean() || matches!(setting.control, SettingControl::Action);
            let mut keywords = vec!["settings".to_string()];
            keywords.extend(entry.section);
            keywords.extend(entry.description);
            keywords.extend(entry.keywords);
            PaletteResult {
                description: Some(entry.tab_label),
                keywords,
                rank_boost: if setting.scope == EditableScope::Space {
                    10
                } else {
                    0
                },
                is_checked: value.as_bool(),
                trailing: (!is_plain).then(|| setting_value_label(setting, settings, &value, text)),
                ..PaletteResult::new(
                    format!("setting:{}", setting.id),
                    PaletteResultKind::Setting,
                    PaletteTarget::Setting(setting.id),
                    entry.title,
                    category.clone(),
                )
            }
        })
        .collect()
}

fn open_tabs(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    input
        .sources
        .tabs
        .iter()
        .filter_map(|tab| Some((tab.id, tab.content.file_path()?)))
        .map(|(id, path)| {
            let mut result = PaletteResult {
                keywords: vec![path.to_string()],
                is_shown_before_typing: input.mode == PaletteMode::Search,
                rank_boost: 35,
                ..PaletteResult::new(
                    format!("open-tab:{path}:{id:?}"),
                    PaletteResultKind::OpenTab,
                    PaletteTarget::Tab(id),
                    display_name_from_path(path).to_string(),
                    group_label(PaletteResultKind::OpenTab, text),
                )
            };
            place_in_folder(&mut result, path);
            result
        })
        .collect()
}

fn opened_label(opened_at: i64, input: &PaletteInput, text: &dyn UiText) -> Option<String> {
    let language: AppLanguage = input.language;
    match compact_relative_time(opened_at, input.now_ms) {
        RelativeTime::JustNow => Some(text.text("shell:folio.justNow", &[])),
        RelativeTime::CalendarDate => local_date_from_millis(opened_at)
            .map(|date| format_localized(date, language, DateStyle::Numeric)),
        time => time.label(language),
    }
}

fn note(
    path: &str,
    title: &str,
    kind: PaletteResultKind,
    input: &PaletteInput,
    query: &PaletteQuery,
    text: &dyn UiText,
) -> PaletteResult {
    let label = if title.is_empty() {
        display_name_from_path(path)
    } else {
        title
    };
    let mut result = PaletteResult {
        keywords: vec![path.to_string(), query.text.clone()],
        is_shown_before_typing: input.is_empty(),
        rank_boost: if input.mode == PaletteMode::Search {
            25
        } else {
            0
        },
        ..PaletteResult::new(
            format!("{kind}:{path}"),
            kind,
            PaletteTarget::Note(path.to_string()),
            label.to_string(),
            group_label(kind, text),
        )
    };
    place_in_folder(&mut result, path);
    result
}

fn recent_notes(
    input: &PaletteInput,
    query: &PaletteQuery,
    text: &dyn UiText,
) -> Vec<PaletteResult> {
    let recent = text.text("shell:commandPalette.groups.recent", &[]);
    input
        .sources
        .recent_files
        .iter()
        .filter(|file| Some(file.path.as_str()) != input.active_path)
        .map(|file| PaletteResult {
            trailing: opened_label(file.opened_at, input, text),
            group: Some(recent.clone()),
            ..note(&file.path, "", PaletteResultKind::Note, input, query, text)
        })
        .collect()
}

fn found_notes(
    input: &PaletteInput,
    query: &PaletteQuery,
    text: &dyn UiText,
) -> Vec<PaletteResult> {
    let mut match_counts: HashMap<&str, usize> = HashMap::new();
    for found in input.sources.content_matches {
        *match_counts.entry(&found.id).or_default() += 1;
    }
    let count_of = |found: &SearchResult| match_counts.get(found.id.as_str()).copied().unwrap_or(0);
    let row = |found: &SearchResult, kind| PaletteResult {
        match_count: count_of(found),
        search_query: found.match_query.clone(),
        ..note(&found.id, &found.title, kind, input, query, text)
    };
    let mut results: Vec<PaletteResult> = input
        .sources
        .title_matches
        .iter()
        .map(|found| row(found, PaletteResultKind::Note))
        .collect();
    let mut seen = HashSet::new();
    for found in input.sources.content_matches {
        let is_first = seen.insert(&found.id);
        if input.mode == PaletteMode::Commands && !is_first {
            continue;
        }
        let mut result = row(found, PaletteResultKind::Content);
        if let Some(index) = found.match_index {
            result.id = format!("{}:{index}", result.id);
        }
        let more = result.match_count.saturating_sub(1);
        if input.mode == PaletteMode::Commands && more > 0 {
            let count = [("count", more.to_string())];
            result.trailing = Some(text.text("shell:commandPalette.moreMatches", &count));
        }
        result.content = Some(ContentMatch {
            snippet: found.snippet.clone(),
            index: found.match_index,
            line: found.line,
        });
        results.push(result);
    }
    results
}

fn references(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    let row = |kind, target: PaletteTarget, label: &str, keyword: &str, count: Option<u32>| {
        PaletteResult {
            keywords: vec![keyword.to_string()],
            trailing: count.map(|count| count.to_string()),
            ..PaletteResult::new(
                format!("{kind}:{label}"),
                kind,
                target,
                label.to_string(),
                group_label(kind, text),
            )
        }
    };
    let sources = &input.sources;
    let folders = sources.folders.iter().map(|folder| {
        let target = PaletteTarget::Folder(folder.clone());
        row(PaletteResultKind::Folder, target, folder, folder, None)
    });
    let tags = sources.tags.iter().map(|tag| {
        let target = PaletteTarget::Tag(tag.tag.clone());
        let keyword = tag.tag.trim_start_matches('#');
        let count = Some(tag.total_count);
        row(PaletteResultKind::Tag, target, &tag.tag, keyword, count)
    });
    let people = sources.people.iter().map(|person| {
        let target = PaletteTarget::Person(person.handle.clone());
        let keyword = person.handle.trim_start_matches('@');
        let count = Some(person.count);
        row(
            PaletteResultKind::Person,
            target,
            &person.handle,
            keyword,
            count,
        )
    });
    folders.chain(tags).chain(people).collect()
}

fn databases(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    input
        .sources
        .databases
        .iter()
        .map(|database| PaletteResult {
            description: Some(database.source.value.clone()),
            keywords: vec![database.source.kind.clone(), database.source.value.clone()],
            rank_boost: if database.pinned { 20 } else { 0 },
            ..PaletteResult::new(
                format!("database:{}", database.id),
                PaletteResultKind::Database,
                PaletteTarget::Database(database.id.clone()),
                database.name.clone(),
                group_label(PaletteResultKind::Database, text),
            )
        })
        .collect()
}

fn templates(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    input
        .sources
        .templates
        .iter()
        .map(|template| {
            let path = &template.rel_path;
            let label = input
                .templates_folder
                .and_then(|folder| path.strip_prefix(folder)?.strip_prefix('/'))
                .unwrap_or(path);
            let is_markdown = label.to_lowercase().ends_with(".md");
            let label = if is_markdown {
                &label[..label.len() - 3]
            } else {
                label
            };
            PaletteResult {
                description: Some(path.clone()),
                keywords: vec![template.name.clone(), path.clone()],
                ..PaletteResult::new(
                    format!("template:{path}"),
                    PaletteResultKind::Template,
                    PaletteTarget::Template(path.clone()),
                    label.to_string(),
                    group_label(PaletteResultKind::Template, text),
                )
            }
        })
        .collect()
}

pub(super) fn all(
    input: &PaletteInput,
    query: &PaletteQuery,
    text: &dyn UiText,
) -> Vec<PaletteResult> {
    let notes = if input.is_empty() {
        recent_notes(input, query, text)
    } else {
        found_notes(input, query, text)
    };
    [
        commands(input, text),
        settings(input, text),
        open_tabs(input, text),
        notes,
        references(input, text),
        databases(input, text),
        templates(input, text),
    ]
    .into_iter()
    .flatten()
    .collect()
}
