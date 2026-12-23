use glyph_core::{
    note_properties::tags::{tag_label, tag_picker_options},
    rel_path::display_name_from_path,
    tasks::{
        filters::{TaskFilterKind, TaskFilters, toggle_value},
        title::note_path_label,
    },
};
use gpui::{AnyElement, App, AppContext as _, Context, Entity, IntoElement, SharedString, Window};
use gpui_base::PopoverState;

use crate::{
    assets::IconName,
    t,
    tasks::{
        pane::TasksPane,
        state::Tasks,
        widgets::{AfterPick, PathKind, SearchItem, SearchList, SpacePaths, search_panel},
    },
};

const RESULT_LIMIT: usize = 50;

fn values_of(kind: TaskFilterKind, filters: &TaskFilters) -> &[String] {
    match kind {
        TaskFilterKind::Note => &filters.note_paths,
        TaskFilterKind::Folder => &filters.folder_prefixes,
        _ => &filters.tags,
    }
}

fn toggle(kind: TaskFilterKind, filters: &mut TaskFilters, value: &str) {
    let values = match kind {
        TaskFilterKind::Note => &mut filters.note_paths,
        TaskFilterKind::Folder => &mut filters.folder_prefixes,
        _ => &mut filters.tags,
    };
    toggle_value(values, value.to_owned());
}

fn item_of(kind: TaskFilterKind, value: String, is_selected: bool) -> SearchItem {
    let (label, detail, icon) = match kind {
        TaskFilterKind::Note => (
            display_name_from_path(&value).to_owned(),
            Some(SharedString::from(note_path_label(&value).to_owned())),
            Some(IconName::File01Icon),
        ),
        TaskFilterKind::Folder => (value.clone(), None, Some(IconName::Folder01Icon)),
        _ => (tag_label(&value), None, None),
    };
    SearchItem {
        id: value,
        label: label.into(),
        detail,
        icon,
        is_selected,
    }
}

fn matches(
    kind: TaskFilterKind,
    tasks: &Tasks,
    paths: &SpacePaths,
    query: &str,
    cx: &App,
) -> Vec<SearchItem> {
    let selected = values_of(kind, &tasks.view_state().filters);
    let needle = query.trim().to_lowercase();
    let from_paths = |kind| {
        paths
            .paths(kind)
            .iter()
            .filter(|path| !selected.contains(path) && path.to_lowercase().contains(&needle))
            .take(RESULT_LIMIT)
            .cloned()
            .collect::<Vec<_>>()
    };
    let found = match kind {
        TaskFilterKind::Note => from_paths(PathKind::Notes),
        TaskFilterKind::Folder => from_paths(PathKind::Folders),
        _ => {
            let tags = tasks.context().tags.read(cx).tags();
            tag_picker_options(tags, query, RESULT_LIMIT)
                .into_iter()
                .map(|option| option.tag)
                .filter(|tag| !selected.contains(tag))
                .collect()
        }
    };
    let selected = selected
        .iter()
        .map(|value| item_of(kind, value.clone(), true));
    let found = found.into_iter().map(|value| item_of(kind, value, false));
    selected.chain(found).collect()
}

fn placeholder(kind: TaskFilterKind) -> SharedString {
    match kind {
        TaskFilterKind::Note => t!("tasks.filters.searchNotes"),
        TaskFilterKind::Folder => t!("tasks.filters.searchFolders"),
        _ => t!("tasks.properties.tagPlaceholder"),
    }
}

fn empty_text(kind: TaskFilterKind, paths: &SpacePaths) -> SharedString {
    let (listed, empty) = match kind {
        TaskFilterKind::Note => (PathKind::Notes, t!("tasks.quickAdd.noNotes")),
        TaskFilterKind::Folder => (PathKind::Folders, t!("tasks.filters.noFolders")),
        _ => return t!("tasks.properties.noTags"),
    };
    match (paths.is_loading(listed), paths.error()) {
        (true, _) => t!("tasks.loading"),
        (false, Some(error)) => error.clone(),
        (false, None) => empty,
    }
}

pub(super) fn path_or_tag_editor(
    kind: TaskFilterKind,
    pane: &Entity<TasksPane>,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> AnyElement {
    let (tasks, paths) = {
        let pane = pane.read(cx);
        (pane.tasks().clone(), pane.paths().clone())
    };
    let changed = pane.clone();
    let build = move |window: &mut Window, cx: &mut App| {
        let listed = match kind {
            TaskFilterKind::Note => Some(PathKind::Notes),
            TaskFilterKind::Folder => Some(PathKind::Folders),
            _ => None,
        };
        if let Some(listed) = listed {
            paths.update(cx, |paths, cx| paths.load(listed, cx));
        }
        let shown = paths.clone();
        let list = cx.new(|cx| {
            let source = tasks.clone();
            SearchList::new(
                &paths,
                placeholder(kind),
                move |query, cx| matches(kind, source.read(cx), shown.read(cx), query, cx),
                {
                    let paths = paths.clone();
                    move |cx| empty_text(kind, paths.read(cx))
                },
                window,
                cx,
            )
        });
        list.update(cx, |_, cx| {
            cx.observe(&tasks, |_, _, cx| cx.notify()).detach();
        });
        list
    };
    let pick = move |value: &str, window: &mut Window, cx: &mut App| {
        changed.update(cx, |pane, cx| {
            pane.change_filters(|filters| toggle(kind, filters, value), window, cx);
        });
    };
    search_panel(build, AfterPick::StayOpen, pick, window, cx).into_any_element()
}
