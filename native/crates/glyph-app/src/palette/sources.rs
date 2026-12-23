use std::time::Duration;

use chrono::Utc;
use glyph_core::{
    Core,
    api::{
        AppSettings, DatabaseSummary, databases_list, settings_load, settings_load_for_window,
        space_list_dir,
    },
    language::AppLanguage,
    palette::{
        MoveFolder, PaletteActionsInput, PaletteCommand, PaletteInput, PaletteMatches, PaletteMode,
        PaletteResult, PaletteScope, PaletteSources, move_folders, move_results, palette_actions,
        palette_results, palette_search, parse_palette_query,
    },
    rel_path::is_previewable_note_path,
    settings::{RecentFile, SettingsScope, recent_files_list},
    templates::{TemplateEntry, templates_list},
};
use gpui::{App, AppContext as _, Context, Task};
use serde_json::Value;

use super::{PaletteLaunch, state::Palette};
use crate::{
    app,
    careful::careful,
    i18n::{AppText, current_language},
    shell::{ShellContext, ShellSettings, ask_ai},
};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(200);
const RECENT_LIMIT: usize = 8;
pub(super) const TAG_LIMIT: usize = 8;
const FOLDER_LIMIT: u32 = 5_000;
const ENTRY_LIMIT: u32 = 50_000;

pub(super) struct Sources {
    pub settings: AppSettings,
    pub pending: Option<(&'static str, Value)>,
    pub setting_error: Option<String>,
    pub matches: PaletteMatches,
    pub is_searching: bool,
    pub search_failed: bool,
    pub recent: Vec<RecentFile>,
    pub folders: Vec<String>,
    pub databases: Option<Vec<DatabaseSummary>>,
    pub templates: Vec<TemplateEntry>,
    pub move_folders: Vec<MoveFolder>,
    pub move_failed: bool,
    pub is_saving_search: bool,
    loading: Vec<Task<()>>,
}

impl Sources {
    pub fn new(context: Option<&ShellContext>, cx: &App) -> Self {
        Self {
            settings: app::settings(cx).clone(),
            pending: None,
            setting_error: None,
            matches: PaletteMatches::default(),
            is_searching: false,
            search_failed: false,
            recent: Vec::new(),
            folders: context
                .map(|context| context.files.read(cx).tree().known_folders())
                .unwrap_or_default(),
            databases: None,
            templates: Vec::new(),
            move_folders: Vec::new(),
            move_failed: false,
            is_saving_search: false,
            loading: Vec::new(),
        }
    }
}

impl Palette {
    fn load<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T) + 'static,
    ) {
        if let Some(context) = &self.context {
            let loaded = context.run(cx, work);
            self.show_when_loaded(loaded, done, cx);
        }
    }

    fn show_when_loaded<T: 'static>(
        &mut self,
        loaded: Task<T>,
        done: impl FnOnce(&mut Self, T) + 'static,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |palette, cx| {
            let loaded = loaded.await;
            let shown = palette.update(cx, |palette, cx| {
                done(palette, loaded);
                palette.refresh(cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the palette closed before its results were read");
            }
        });
        self.sources.loading.push(task);
    }

    pub(super) fn load_sources(&mut self, cx: &mut Context<Self>) {
        let Some(context) = self.context.clone() else {
            return;
        };
        context.tags.update(cx, |tags, cx| tags.load(cx));
        if self.moves().is_some() {
            return self.load_move_folders(cx);
        }
        self.load_settings(cx);
        self.load_databases(cx);
        let space = context.space.to_string();
        self.load(
            cx,
            move |core, _| {
                let mut recent = recent_files_list(core);
                recent.retain(|file| file.space_path == space);
                recent.truncate(RECENT_LIMIT);
                recent.retain(|file| is_previewable_note_path(&file.path));
                recent
            },
            |palette, recent| palette.sources.recent = recent,
        );
        let folder = context.settings(cx).templates.folder.clone();
        if let Some(folder) = folder.filter(|_| !self.is_quick()) {
            self.load(
                cx,
                move |core, window| templates_list(core, window, &folder),
                |palette, templates| match templates {
                    Ok(templates) => palette.sources.templates = templates,
                    Err(error) => tracing::warn!(%error, "could not list the templates"),
                },
            );
        }
    }

    pub(super) fn load_settings(&mut self, cx: &mut Context<Self>) {
        let done = |palette: &mut Self, settings| {
            palette.sources.settings = settings;
            palette.sources.pending = None;
        };
        if self.context.is_some() {
            return self.load(cx, settings_load_for_window, done);
        }
        let core = app::core(cx).clone();
        let loaded =
            cx.background_spawn(async move { settings_load(&core, &SettingsScope::Global) });
        self.show_when_loaded(loaded, done, cx);
    }

    pub(super) fn load_databases(&mut self, cx: &mut Context<Self>) {
        self.load(cx, databases_list, |palette, databases| match databases {
            Ok(databases) => palette.sources.databases = Some(databases),
            Err(error) => tracing::warn!(%error, "could not list the collections"),
        });
    }

    fn load_move_folders(&mut self, cx: &mut Context<Self>) {
        self.load(
            cx,
            |core, window| {
                let list = |folders_only: Option<bool>, limit| {
                    space_list_dir(core, window, None, Some(true), folders_only, Some(limit))
                };
                let mut entries = list(Some(true), FOLDER_LIMIT)?;
                entries.extend(list(None, ENTRY_LIMIT)?);
                Ok::<_, String>(move_folders(&entries))
            },
            |palette, folders| match folders {
                Ok(folders) => palette.sources.move_folders = folders,
                Err(error) => {
                    tracing::error!(%error, "could not list the folders");
                    palette.sources.move_failed = true;
                }
            },
        );
    }

    fn search_text(&self, cx: &App) -> Option<String> {
        if self.is_secret(cx) || self.moves().is_some() {
            return None;
        }
        let raw = self.query(cx).trim().to_owned();
        let query = parse_palette_query(&raw);
        let text = match query.scope {
            PaletteScope::All => query.text,
            PaletteScope::Tags | PaletteScope::People if !query.text.is_empty() => raw,
            _ => return None,
        };
        (!text.trim().is_empty()).then_some(text)
    }

    pub(super) fn run_search(&mut self, cx: &mut Context<Self>) {
        self.search = None;
        self.sources.matches = PaletteMatches::default();
        self.sources.search_failed = false;
        self.sources.is_searching = false;
        let (Some(context), Some(text)) = (self.context.clone(), self.search_text(cx)) else {
            return;
        };
        self.sources.is_searching = true;
        let has_people = self.sources.settings.editor.enable_people_mentions_as_tags;
        self.search = Some(cx.spawn(async move |palette, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let found = cx.update(|cx| {
                context.run(cx, move |core, window| {
                    careful(|| palette_search(core, window, &text, has_people))
                })
            });
            let found = found.await;
            let shown = palette.update(cx, |palette, cx| {
                palette.sources.is_searching = false;
                match found {
                    Ok(matches) => palette.sources.matches = matches,
                    Err(error) => {
                        tracing::error!(%error, "the search failed");
                        palette.sources.search_failed = true;
                    }
                }
                palette.refresh(cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the palette closed before its search finished");
            }
        }));
    }

    pub(super) fn find_results(&self, cx: &App) -> Vec<PaletteResult> {
        let query = self.query(cx);
        let sources = &self.sources;
        let space = self.context.as_ref().map(|context| context.space.clone());
        if let Some(source) = self.moves() {
            return move_results(
                &query,
                source,
                &sources.move_folders,
                space.as_deref(),
                &AppText,
            );
        }
        if self.is_secret(cx) {
            return Vec::new();
        }
        let commands: Vec<PaletteCommand> = self
            .entries
            .iter()
            .map(|entry| entry.item.clone())
            .collect();
        let picks_tag = matches!(self.launch, PaletteLaunch::PickTag(_));
        let context = self.context.as_ref();
        let is_quick = self.is_quick();
        let shown = context.filter(|_| !is_quick);
        let active = shown.and_then(|context| context.open_path(cx));
        let quick_tags = match is_quick {
            true => self.quick_tags(&query, cx),
            false => Vec::new(),
        };
        let tags = context.map(|context| context.tags.read(cx));
        let tags = tags.filter(|_| !is_quick);
        let input = PaletteInput {
            query: &query,
            mode: match self.launch {
                PaletteLaunch::Search | PaletteLaunch::QuickSearch => PaletteMode::Search,
                _ => PaletteMode::Commands,
            },
            has_space: context.is_some(),
            templates_folder: sources.settings.templates.folder.as_deref(),
            active_path: active.as_deref(),
            language: AppLanguage::parse(current_language().id()).unwrap_or_default(),
            now_ms: Utc::now().timestamp_millis(),
            sources: PaletteSources {
                commands: &commands,
                settings: (!is_quick).then_some(&sources.settings),
                pending_setting: sources.pending.as_ref().map(|(id, value)| (*id, value)),
                tabs: shown.map_or(&[], |context| context.navigation.read(cx).tabs().tabs()),
                title_matches: &sources.matches.titles,
                content_matches: &sources.matches.contents,
                recent_files: &sources.recent,
                folders: if is_quick { &[] } else { &sources.folders },
                tags: tags.map_or(&quick_tags, |tags| tags.tags()),
                people: tags.map_or(&[], |tags| tags.people()),
                databases: sources.databases.as_deref().unwrap_or_default(),
                templates: &sources.templates,
            },
        };
        let mut results = palette_results(&input, &AppText);
        if is_quick || picks_tag || (sources.is_searching && results.is_empty()) {
            return results;
        }
        let actions = palette_actions(
            PaletteActionsInput {
                query: &parse_palette_query(&query),
                has_space: context.is_some(),
                can_ask_ai: context.is_some()
                    && ShellSettings::get(cx).ai_enabled
                    && ask_ai(cx).is_some(),
                has_matches: !results.is_empty(),
            },
            &AppText,
        );
        results.extend(actions);
        results
    }
}
