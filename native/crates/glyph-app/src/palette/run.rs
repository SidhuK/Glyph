use glyph_core::palette::{
    PaletteResult, PaletteResultKind, PaletteTarget, build_search_query, step_palette_choice,
};
use glyph_core::{
    index::search_advanced::SearchAdvancedRequest, settings::editable::SettingControl,
};
use gpui::{App, Context, Window};
use serde_json::Value;

use super::{
    catalog::EntryAction,
    setting_editor::SettingEditor,
    state::{Palette, Step, setting_of},
};
use crate::{
    commands::{Command, RunCommand},
    shell::{
        DatabaseRequest, SearchJump, Section, ShellContext, ShellSettings, ask_ai, calendar_palette,
    },
};

fn run_entry(
    action: EntryAction,
    context: Option<&ShellContext>,
    window: &mut Window,
    cx: &mut App,
) {
    if let EntryAction::Run(command) = action {
        return window.dispatch_action(Box::new(RunCommand(command)), cx);
    }
    let Some(context) = context else {
        return;
    };
    let path = context.open_path(cx);
    match (action, path) {
        (EntryAction::CopyRelativePath, Some(path)) => {
            context.copy_relative_path(&path, window, cx);
        }
        (EntryAction::CopyAbsolutePath, Some(path)) => {
            context.copy_absolute_path(&path, window, cx);
        }
        (EntryAction::OpenConnections, _) => context.open_section(Section::Connections, cx),
        (EntryAction::OpenCalendar, _) => {
            if let Some(open) = calendar_palette(cx).filter(|_| !ShellSettings::get(cx).zen) {
                open(context, window, cx);
            }
        }
        (EntryAction::RefactorTag(action, tag), _) => {
            context.refactor_tag(action, &tag, window, cx);
        }
        _ => {}
    }
}

fn open_note(context: &ShellContext, path: String, result: &PaletteResult, cx: &mut App) {
    let query = result.search_query.as_deref().unwrap_or_default().trim();
    let index = result.content.as_ref().and_then(|content| content.index);
    match index {
        Some(match_index) if !query.is_empty() => {
            let jump = SearchJump {
                path: path.into(),
                query: query.to_owned().into(),
                match_index,
            };
            context
                .navigation
                .update(cx, |navigation, cx| navigation.request_jump(jump, cx));
        }
        _ => context.open_file(path, cx),
    }
}

fn run_target(
    result: PaletteResult,
    moves: Option<String>,
    context: &ShellContext,
    window: &mut Window,
    cx: &mut App,
) {
    let activate = |tab, cx: &mut App| {
        context.navigation.update(cx, |navigation, cx| {
            navigation.change(cx, |tabs| tabs.activate(tab));
        });
    };
    match (result.target.clone(), moves) {
        (PaletteTarget::Tab(tab), _) => activate(tab, cx),
        (PaletteTarget::Note(path), _) => match result.open_tab {
            Some(tab) if result.kind == PaletteResultKind::Note => activate(tab, cx),
            _ => open_note(context, path, &result, cx),
        },
        (PaletteTarget::Folder(dir), _) => context.show_in_tree(&dir, cx),
        (PaletteTarget::Database(id), _) => context.navigation.update(cx, |navigation, cx| {
            navigation.request_database(DatabaseRequest::Open(id.into()), cx);
        }),
        (PaletteTarget::CreateNote(title), _) => {
            let dir = context.new_note_dir(cx);
            context.create_note(&dir, Some(&title), true, window, cx);
        }
        (PaletteTarget::AskAi(prompt), _) => {
            if let Some(ask) = ask_ai(cx) {
                ask(context, &prompt, window, cx);
            }
        }
        (PaletteTarget::MoveTo(dir), Some(source)) => {
            context.move_path(&source, &dir, window, cx, |context, moved, _, cx| {
                context.open_file(moved, cx);
            });
        }
        (PaletteTarget::CreateFolder, Some(source)) => {
            context.create_folder_then("", window, cx, move |context, dir, window, cx| {
                context.move_path(&source, &dir, window, cx, |context, moved, _, cx| {
                    context.open_file(moved, cx);
                });
            });
        }
        _ => {}
    }
}

impl Palette {
    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_closed = true;
        self.keys = None;
        self.search = None;
        if let Some(dialog) = self.dialog.take() {
            gpui_component::WindowExt::close_dialog_by_id(window, dialog, cx);
        }
    }

    pub(super) fn close_then(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        run: impl FnOnce(Option<&ShellContext>, &mut Window, &mut App) + 'static,
    ) {
        self.close(window, cx);
        let context = self.context.clone();
        window.defer(cx, move |window, cx| run(context.as_ref(), window, cx));
    }

    pub(super) fn run_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_then(window, cx, move |_, window, cx| {
            window.dispatch_action(Box::new(RunCommand(command)), cx);
        });
    }

    pub(super) fn search_instead(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_query(query, window, cx);
        self.focus_input(window, cx);
    }

    pub(super) fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(result) = self.results.get(index).filter(|result| result.is_enabled) else {
            return;
        };
        let result = result.clone();
        self.selected = Some(result.id.clone());
        match &result.target {
            PaletteTarget::Command(_) => {
                if let Some(action) = self.entry(&result).map(|entry| entry.action.clone()) {
                    self.close_then(window, cx, move |context, window, cx| {
                        run_entry(action, context, window, cx);
                    });
                }
            }
            PaletteTarget::Tag(tag) => {
                let tags = vec![tag.clone()];
                let query = build_search_query(&SearchAdvancedRequest {
                    tags,
                    ..Default::default()
                });
                self.search_instead(&query, window, cx);
            }
            PaletteTarget::Person(person) => {
                let people = vec![person.clone()];
                let query = build_search_query(&SearchAdvancedRequest {
                    people,
                    ..Default::default()
                });
                self.search_instead(&query, window, cx);
            }
            _ if self.is_quick() => self.open_in_main(&result, cx),
            PaletteTarget::SearchText(query) => {
                let query = query.clone();
                self.search_instead(&query, window, cx);
            }
            PaletteTarget::Template(path) => {
                let mut templates = self.sources.templates.iter();
                let template = templates.find(|template| template.rel_path == *path);
                self.step = template.cloned().map(Step::Template);
                cx.notify();
            }
            PaletteTarget::Setting(_) => self.open_setting(index, window, cx),
            _ => {
                let moves = self.moves().map(str::to_owned);
                self.close_then(window, cx, move |context, window, cx| {
                    if let Some(context) = context {
                        run_target(result, moves, context, window, cx);
                    }
                });
            }
        }
    }

    fn open_setting(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setting) = self.results.get(index).and_then(setting_of) else {
            return;
        };
        let is_choice = matches!(setting.control, SettingControl::Choice(_));
        if !is_choice && self.adjust(index, true, cx) {
            return;
        }
        let editor = SettingEditor::new(setting, &self.sources.settings, window, cx);
        self.step = Some(Step::Setting(editor));
        cx.notify();
    }

    pub(super) fn adjust(
        &mut self,
        index: usize,
        is_forward: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(setting) = self
            .results
            .get(index)
            .filter(|result| result.is_enabled)
            .and_then(setting_of)
        else {
            return false;
        };
        let is_waiting = self.sources.pending.is_some();
        let current = setting.value(&self.sources.settings);
        let next = match setting.control {
            SettingControl::Toggle | SettingControl::Choice(_) if is_waiting => return true,
            SettingControl::Toggle => current.as_bool().map(|on| Value::Bool(!on)),
            SettingControl::Choice(_) => {
                let choices = setting.choices(&self.sources.settings);
                let value = current.as_str();
                let position = choices
                    .iter()
                    .position(|choice| Some(choice.value.as_str()) == value);
                step_palette_choice(choices.len(), position, is_forward)
                    .map(|next| Value::String(choices[next].value.clone()))
            }
            _ => None,
        };
        let Some(next) = next else {
            return false;
        };
        self.write_setting(setting.id, next, cx);
        true
    }
}
