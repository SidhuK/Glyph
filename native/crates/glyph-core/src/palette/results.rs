use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::candidates;
use super::groups::{fold_note_rows, group_commands, group_settings, Ranked};
use super::query::{parse_palette_query, PaletteScope};
use super::rank::rank_palette_result;
use super::resting::resting_results;
use super::{PaletteCommand, PaletteResult, PaletteResultKind};
use crate::databases::types::DatabaseSummary;
use crate::index::types::{PersonCount, SearchResult, TagCount};
use crate::language::AppLanguage;
use crate::settings::{AppSettings, RecentFile};
use crate::templates::TemplateEntry;
use crate::text_order::compare_alphabetic;
use crate::ui_text::UiText;
use crate::workspace::tabs::{TabId, WorkspaceTab};

pub(super) const BROAD_GROUP_LIMIT: usize = 8;
const CONTENT_GROUP_LIMIT: usize = 50;
const TAG_PICKER_COMMAND_PREFIX: &str = "tag-refactor-picker:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteMode {
    #[default]
    Commands,
    Search,
}

#[derive(Clone, Copy, Default)]
pub struct PaletteSources<'a> {
    pub commands: &'a [PaletteCommand],
    pub settings: Option<&'a AppSettings>,
    pub pending_setting: Option<(&'a str, &'a Value)>,
    pub tabs: &'a [WorkspaceTab],
    pub title_matches: &'a [SearchResult],
    pub content_matches: &'a [SearchResult],
    pub recent_files: &'a [RecentFile],
    pub folders: &'a [String],
    pub tags: &'a [TagCount],
    pub people: &'a [PersonCount],
    pub databases: &'a [DatabaseSummary],
    pub templates: &'a [TemplateEntry],
}

#[derive(Clone, Copy)]
pub struct PaletteInput<'a> {
    pub query: &'a str,
    pub mode: PaletteMode,
    pub has_space: bool,
    pub templates_folder: Option<&'a str>,
    pub active_path: Option<&'a str>,
    pub language: AppLanguage,
    pub now_ms: i64,
    pub sources: PaletteSources<'a>,
}

impl PaletteInput<'_> {
    pub(super) fn is_empty(&self) -> bool {
        self.query.trim().is_empty()
    }

    fn open_tabs(&self) -> HashMap<String, TabId> {
        self.sources
            .tabs
            .iter()
            .filter_map(|tab| Some((tab.content.file_path()?.to_string(), tab.id)))
            .collect()
    }

    fn group_limit(&self, kind: PaletteResultKind, scope: PaletteScope) -> usize {
        match (scope, kind, self.mode) {
            (PaletteScope::All, PaletteResultKind::Content, PaletteMode::Search) => {
                CONTENT_GROUP_LIMIT
            }
            (PaletteScope::All, _, _) => BROAD_GROUP_LIMIT,
            _ => usize::MAX,
        }
    }

    fn sort(&self, ranked: &mut [Ranked]) {
        if self.is_empty() {
            ranked.sort_by_key(|item| Reverse(item.score));
        } else {
            ranked.sort_by(|left, right| {
                right
                    .score
                    .cmp(&left.score)
                    .then_with(|| compare_alphabetic(&left.result.label, &right.result.label))
            });
        }
    }
}

fn group_order(mode: PaletteMode) -> Vec<PaletteResultKind> {
    let mut order = PaletteResultKind::ALL.to_vec();
    if mode == PaletteMode::Search {
        order.sort_by_key(|kind| {
            !matches!(
                kind,
                PaletteResultKind::OpenTab | PaletteResultKind::Note | PaletteResultKind::Content
            )
        });
    }
    order
}

pub fn palette_results(input: &PaletteInput, text: &dyn UiText) -> Vec<PaletteResult> {
    let query = parse_palette_query(input.query);
    let candidates = candidates::all(input, &query, text);
    let open_tabs = input.open_tabs();
    let is_choosing_tag = input
        .sources
        .commands
        .iter()
        .any(|command| command.id.starts_with(TAG_PICKER_COMMAND_PREFIX));
    if input.is_empty() && input.mode == PaletteMode::Commands && !is_choosing_tag {
        return resting_results(&candidates, input.active_path, &open_tabs, text);
    }
    let ranked: Vec<Ranked> = candidates
        .into_iter()
        .filter_map(|result| {
            let score = rank_palette_result(&result, &query)?;
            Some(Ranked { result, score })
        })
        .collect();
    let (mut titles, others): (Vec<Ranked>, Vec<Ranked>) = ranked
        .into_iter()
        .partition(|item| item.result.kind == PaletteResultKind::Note);
    input.sort(&mut titles);
    titles.truncate(input.group_limit(PaletteResultKind::Note, query.scope));
    let shown_titles: HashSet<String> = titles
        .iter()
        .filter_map(|item| item.result.preview_path.clone())
        .collect();
    titles.extend(others);

    let mut by_kind: HashMap<PaletteResultKind, Vec<Ranked>> = HashMap::new();
    for item in fold_note_rows(titles, &shown_titles, &open_tabs) {
        by_kind.entry(item.result.kind).or_default().push(item);
    }
    let categories = input
        .sources
        .commands
        .iter()
        .map(|command| (command.id.as_str(), command.category))
        .collect();
    let mut results = Vec::new();
    for kind in group_order(input.mode) {
        let Some(mut group) = by_kind.remove(&kind) else {
            continue;
        };
        input.sort(&mut group);
        group.truncate(input.group_limit(kind, query.scope));
        let mut group: Vec<PaletteResult> = group.into_iter().map(|item| item.result).collect();
        match query.scope {
            PaletteScope::Commands => group_commands(&mut group, &categories),
            PaletteScope::Settings => group_settings(&mut group, text),
            _ => {}
        }
        results.append(&mut group);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::settings_load_for_window;
    use crate::test_support::TestCore;
    use crate::ui_text::EnglishText;

    fn command(id: &str, label: &str) -> PaletteCommand {
        PaletteCommand {
            id: id.to_string(),
            label: label.to_string(),
            ..PaletteCommand::default()
        }
    }

    fn input<'a>(query: &'a str, sources: PaletteSources<'a>) -> PaletteInput<'a> {
        PaletteInput {
            query,
            mode: PaletteMode::Commands,
            has_space: true,
            templates_folder: None,
            active_path: Some("Projects/Q4 planning.md"),
            language: AppLanguage::En,
            now_ms: 10,
            sources,
        }
    }

    fn labels(results: &[PaletteResult]) -> Vec<&str> {
        results.iter().map(|result| result.label.as_str()).collect()
    }

    fn found(path: &str, index: Option<u32>) -> SearchResult {
        SearchResult {
            id: path.to_string(),
            title: crate::rel_path::display_name_from_path(path).to_string(),
            snippet: format!("hit {index:?}"),
            score: 1.0,
            match_index: index,
            match_query: Some("plan".to_string()),
            line: index,
        }
    }

    #[test]
    fn opens_on_note_actions_then_recent_notes_then_ways_to_create() {
        let commands = [
            "new-canvas",
            "new-note",
            "copy-note-markdown",
            "move-active-file",
        ]
        .map(|id| command(id, id));
        let recent = [
            ("Projects/Q4 planning.md", 3),
            ("Reading list.md", 2),
            ("Journal/Standup.md", 1),
        ]
        .map(|(path, opened_at)| RecentFile {
            path: path.to_string(),
            space_path: "/space".to_string(),
            opened_at,
        });
        let sources = PaletteSources {
            commands: &commands,
            recent_files: &recent,
            ..PaletteSources::default()
        };
        let results = palette_results(&input("", sources), &EnglishText);
        let rows: Vec<(&str, Option<&str>)> = results
            .iter()
            .map(|result| (result.label.as_str(), result.group.as_deref()))
            .collect();
        assert_eq!(
            rows,
            [
                ("move-active-file", Some("Q4 planning")),
                ("copy-note-markdown", Some("Q4 planning")),
                ("Reading list", Some("Recent")),
                ("Standup", Some("Recent")),
                ("new-note", Some("Create")),
            ]
        );
    }

    #[test]
    fn keeps_tag_choices_when_the_palette_opens_to_pick_a_tag() {
        let commands = [command("tag-refactor-picker:project", "#project")];
        let sources = PaletteSources {
            commands: &commands,
            ..PaletteSources::default()
        };
        let results = palette_results(&input("", sources), &EnglishText);
        assert_eq!(labels(&results), ["#project"]);
    }

    #[test]
    fn a_title_match_absorbs_its_content_matches() {
        let titles = [found("Plan.md", None)];
        let contents = [
            found("Plan.md", Some(0)),
            found("Other.md", Some(0)),
            found("Other.md", Some(1)),
        ];
        let sources = PaletteSources {
            title_matches: &titles,
            content_matches: &contents,
            ..PaletteSources::default()
        };
        let commands_mode = palette_results(&input("plan", sources), &EnglishText);
        assert_eq!(labels(&commands_mode), ["Plan", "Other"]);
        assert_eq!(
            commands_mode[0].content.as_ref().unwrap().snippet,
            "hit Some(0)"
        );
        assert!(commands_mode[1].trailing.is_some());
        let search = PaletteInput {
            mode: PaletteMode::Search,
            ..input("plan", sources)
        };
        let results = palette_results(&search, &EnglishText);
        assert_eq!(labels(&results), ["Plan", "Other", "Other"]);
        assert_eq!(results[1].match_count, 2);
    }

    #[test]
    fn settings_are_grouped_by_their_pane() {
        let core = TestCore::new();
        let settings = settings_load_for_window(&core, "main");
        let sources = PaletteSources {
            settings: Some(&settings),
            ..PaletteSources::default()
        };
        let results = palette_results(&input("settings: color mode", sources), &EnglishText);
        assert_eq!(results[0].group.as_deref(), Some("Appearance"));
        let theme = results
            .iter()
            .find(|result| result.id == "setting:appearance-theme-mode")
            .unwrap();
        assert!(theme.trailing.is_some() && theme.is_checked.is_none());
        let broad = palette_results(&input("dark theme", sources), &EnglishText);
        assert_eq!(broad[0].description.as_deref(), Some("Appearance"));
    }
}
