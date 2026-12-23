use glyph_core::{
    dates::periods::Period,
    rel_path::{display_name_from_path, is_markdown_path},
    settings::recent_files_list,
    tasks::{create::TaskTarget, title::note_path_label},
};
use gpui::{App, AppContext as _, Context, IntoElement, SharedString, prelude::*, px};

use super::{
    QuickAdd,
    chips::{chip, chip_button},
};
use crate::{
    app::settings,
    assets::IconName,
    t,
    tasks::{
        state::Tasks,
        widgets::{AfterPick, PathKind, SearchItem, SearchList, search_panel},
    },
    theme::ActiveTheme as _,
    ui::{Icon, popover},
};

const RECENT_LIMIT: usize = 8;
const MATCH_LIMIT: usize = 40;
const PANEL_WIDTH: f32 = 300.;
const NAME_WIDTH: f32 = 24.;
const DAILY: &str = "\0daily";

fn daily_path(tasks: &Tasks, cx: &App) -> Option<String> {
    let folder = settings(cx).daily_notes.folder.as_deref()?;
    match Period::Day(tasks.today()).note_path(folder) {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::warn!(%error, "today's daily note has no path");
            None
        }
    }
}

fn note_item(path: String, selected: Option<&str>) -> SearchItem {
    SearchItem {
        label: display_name_from_path(&path).to_owned().into(),
        detail: Some(note_path_label(&path).to_owned().into()),
        icon: Some(IconName::File01Icon),
        is_selected: selected == Some(path.as_str()),
        id: path,
    }
}

fn recent_notes(tasks: &Tasks, daily: Option<&str>) -> Vec<String> {
    let context = tasks.context();
    recent_files_list(&context.core)
        .into_iter()
        .filter(|file| *file.space_path == *context.space)
        .take(RECENT_LIMIT)
        .map(|file| file.path)
        .filter(|path| is_markdown_path(path) && daily != Some(path.as_str()))
        .collect()
}

fn target_items(
    tasks: &Tasks,
    notes: &[String],
    target: Option<&TaskTarget>,
    query: &str,
    cx: &App,
) -> Vec<SearchItem> {
    let needle = query.trim().to_lowercase();
    let selected = match target {
        Some(TaskTarget::Note(path)) => Some(path.as_str()),
        _ => None,
    };
    if !needle.is_empty() {
        return notes
            .iter()
            .filter(|path| path.to_lowercase().contains(&needle))
            .take(MATCH_LIMIT)
            .map(|path| note_item(path.clone(), selected))
            .collect();
    }
    let daily = daily_path(tasks, cx);
    let recent = recent_notes(tasks, daily.as_deref());
    let daily = daily.map(|path| SearchItem {
        id: DAILY.to_owned(),
        label: t!("tasks.quickAdd.dailyNote"),
        detail: Some(note_path_label(&path).to_owned().into()),
        icon: Some(IconName::Calendar03Icon),
        is_selected: target == Some(&TaskTarget::DailyNote),
    });
    let recent = recent.into_iter().map(|path| note_item(path, selected));
    daily.into_iter().chain(recent).collect()
}

impl QuickAdd {
    pub(super) fn render_target(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let target = self.tasks.update(cx, |tasks, cx| tasks.target(cx));
        let label: SharedString = match &target {
            None => t!("tasks.quickAdd.chooseNote"),
            Some(TaskTarget::DailyNote) => t!("tasks.quickAdd.dailyNote"),
            Some(TaskTarget::Note(path)) => display_name_from_path(path).to_owned().into(),
        };
        let theme = cx.theme();
        let ink = match target {
            None => theme.colors.text_error,
            Some(_) => theme.colors.text_secondary,
        };
        let icon = match target {
            Some(TaskTarget::DailyNote) => IconName::Calendar03Icon,
            _ => IconName::File01Icon,
        };
        let name_width = theme.scale.text.sm * (NAME_WIDTH * 0.56);
        let trigger = chip_button("target", false, cx)
            .hint(t!("tasks.quickAdd.addTo", note = label.clone()))
            .child(Icon::new(icon).size(theme.scale.icon.sm))
            .child(gpui::div().max_w(name_width).truncate().child(label))
            .child(Icon::new(IconName::ArrowDown01Icon).size(theme.scale.icon.xs));
        let (tasks, paths) = (self.tasks.clone(), self.paths.clone());
        let picker = popover("target-popover")
            .offset(px(6.))
            .trigger(trigger)
            .content(move |_, window, cx| {
                let chosen = tasks.clone();
                let build = move |window: &mut gpui::Window, cx: &mut App| {
                    paths.update(cx, |paths, cx| paths.load(PathKind::Notes, cx));
                    let (shown, loading) = (paths.clone(), paths.clone());
                    cx.new(|cx| {
                        let source = tasks.clone();
                        let target = tasks.update(cx, |tasks, cx| tasks.target(cx));
                        SearchList::new(
                            &paths,
                            t!("tasks.quickAdd.targetPlaceholder"),
                            move |query, cx| {
                                let notes = shown.read(cx).paths(PathKind::Notes);
                                let tasks = source.read(cx);
                                target_items(tasks, notes, target.as_ref(), query, cx)
                            },
                            move |cx| match loading.read(cx).is_loading(PathKind::Notes) {
                                true => t!("tasks.quickAdd.searching"),
                                false => t!("tasks.quickAdd.noNotes"),
                            },
                            window,
                            cx,
                        )
                        .wide(PANEL_WIDTH)
                    })
                };
                let choose = move |id: &str, _: &mut gpui::Window, cx: &mut App| {
                    let target = match id {
                        DAILY => TaskTarget::DailyNote,
                        path => TaskTarget::Note(path.to_owned()),
                    };
                    chosen.update(cx, |tasks, cx| tasks.choose_target(target, cx));
                };
                search_panel(build, AfterPick::Close, choose, window, cx)
            });
        chip("target-chip", ink, cx).child(picker)
    }
}
