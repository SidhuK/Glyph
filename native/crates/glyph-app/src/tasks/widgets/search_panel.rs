use std::collections::HashSet;

use glyph_core::note_properties::tags::{normalize_tag_token, tag_label, tag_picker_options};
use gpui::{App, AppContext as _, Context, Entity, IntoElement, Render, Subscription, Window};
use gpui_base::PopoverState;

use super::{SearchItem, SearchList, SearchListEvent};
use crate::{assets::IconName, t, tags::Tags, tasks::state::Tasks};

const TAG_LIMIT: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterPick {
    Close,
    StayOpen,
}

pub struct SearchPanel {
    list: Entity<SearchList>,
    _picks: Subscription,
}

impl Render for SearchPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.list.clone()
    }
}

pub fn search_panel(
    build: impl FnOnce(&mut Window, &mut App) -> Entity<SearchList>,
    after: AfterPick,
    pick: impl Fn(&str, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> Entity<SearchPanel> {
    let popover = cx.entity().downgrade();
    window.use_keyed_state("search-panel", cx, move |window, cx| {
        let list = build(window, cx);
        let picks = cx.subscribe_in(&list, window, move |_, _, event, window, cx| {
            let SearchListEvent(id) = event;
            if after == AfterPick::Close
                && let Some(popover) = popover.upgrade()
            {
                popover.update(cx, |popover, cx| popover.dismiss(window, cx));
            }
            pick(id, window, cx);
        });
        SearchPanel {
            list,
            _picks: picks,
        }
    })
}

fn tag_items(tags: &Tags, taken: &HashSet<String>, query: &str) -> Vec<SearchItem> {
    let options = tag_picker_options(tags.tags(), query, TAG_LIMIT);
    let options: Vec<String> = options
        .into_iter()
        .map(|option| option.tag)
        .filter(|tag| !taken.contains(tag))
        .collect();
    let draft = normalize_tag_token(query)
        .filter(|draft| !taken.contains(draft) && !options.contains(draft));
    let known = options.into_iter().map(|tag| SearchItem {
        label: tag.clone().into(),
        id: tag,
        detail: None,
        icon: Some(IconName::Hash),
        is_selected: false,
    });
    let created = draft.map(|tag| SearchItem {
        label: t!("tasks.properties.createTag", tag = tag_label(&tag)),
        id: tag,
        detail: None,
        icon: None,
        is_selected: false,
    });
    known.chain(created).collect()
}

pub fn tag_panel(
    tasks: &Entity<Tasks>,
    taken: Vec<String>,
    pick: impl Fn(&str, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> Entity<SearchPanel> {
    let tasks = tasks.clone();
    let build = move |window: &mut Window, cx: &mut App| {
        let tags = tasks.read(cx).context().tags.clone();
        let taken: HashSet<String> = taken.into_iter().collect();
        cx.new(|cx| {
            SearchList::new(
                &tasks,
                t!("tasks.properties.tagPlaceholder"),
                move |query, cx| tag_items(tags.read(cx), &taken, query),
                |_| t!("tasks.properties.noTags"),
                window,
                cx,
            )
        })
    };
    search_panel(build, AfterPick::Close, pick, window, cx)
}
