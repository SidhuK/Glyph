mod chip;
mod display;
mod editor;
mod lists;
mod summary;

use glyph_core::tasks::filters::{TaskFilterKind, TaskFilters};
use gpui::{Context, IntoElement, SharedString, Window, div, prelude::*, px};

use super::pane::TasksPane;
use crate::{
    assets::IconName,
    i18n::translate,
    t,
    theme::ActiveTheme as _,
    ui::{DropdownMenu, Icon, Menu, MenuItem, Pressable},
};

const TOOL_HEIGHT: f32 = 26.;

fn kind_label(kind: TaskFilterKind) -> SharedString {
    translate(&format!("tasks.filters.kinds.{}", kind.as_str()), None, &[])
}

fn kind_icon(kind: TaskFilterKind) -> IconName {
    match kind {
        TaskFilterKind::Note => IconName::File01Icon,
        TaskFilterKind::Folder => IconName::Folder01Icon,
        TaskFilterKind::Tag => IconName::Tag01Icon,
        TaskFilterKind::Status => IconName::CircleIcon,
        TaskFilterKind::Priority => IconName::Flag01Icon,
        TaskFilterKind::DueBefore | TaskFilterKind::DueAfter => IconName::Calendar03Icon,
        TaskFilterKind::DueNone => IconName::CalendarRemove01Icon,
    }
}

pub fn tool_button(id: &'static str, cx: &gpui::App) -> Pressable {
    let theme = cx.theme();
    Pressable::new(id)
        .h(px(TOOL_HEIGHT))
        .px(px(8.))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(theme.scale.text.sm)
        .text_color(theme.colors.text_secondary)
        .hover_fill(theme.colors.bg_hover)
        .hover_ink(theme.colors.text_primary)
}

impl TasksPane {
    pub fn change_filters(
        &mut self,
        change: impl FnOnce(&mut TaskFilters),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tasks().clone().update(cx, |tasks, cx| {
            tasks.change_view_state(|state| change(&mut state.filters), window, cx);
        });
    }

    fn render_add_filter(
        &self,
        available: Vec<TaskFilterKind>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let trigger = tool_button("add-filter", cx)
            .selector("add-filter")
            .child(Icon::new(IconName::FilterIcon).size(cx.theme().scale.icon.sm))
            .child(t!("tasks.filters.add"));
        let pane = cx.entity();
        DropdownMenu::new("add-filter-menu", trigger, move |_, _| {
            Menu::new().items(available.iter().map(|kind| {
                let (kind, pane) = (*kind, pane.clone());
                MenuItem::new(kind_label(kind), move |window, cx| {
                    pane.update(cx, |pane, cx| match kind {
                        TaskFilterKind::DueNone => {
                            pane.change_filters(|filters| filters.due_none = true, window, cx);
                        }
                        kind => pane.set_pending_filter(Some(kind), cx),
                    });
                })
                .icon(kind_icon(kind))
            }))
        })
    }

    pub(super) fn render_toolbar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filters = self.tasks().read(cx).view_state().filters.clone();
        let is_shown =
            |kind: TaskFilterKind| filters.has(kind) || self.pending_filter() == Some(kind);
        let available: Vec<_> = TaskFilterKind::ALL
            .iter()
            .copied()
            .filter(|kind| !is_shown(*kind))
            .collect();
        let chips: Vec<_> = TaskFilterKind::ALL
            .iter()
            .filter(|kind| is_shown(**kind))
            .map(|kind| self.render_chip(*kind, &filters, window, cx))
            .collect();
        let add = (!available.is_empty())
            .then(|| self.render_add_filter(available, cx).into_any_element());
        let pane = cx.entity();
        let clear = (!filters.is_empty()).then(|| {
            tool_button("clear-filters", cx)
                .selector("clear-filters")
                .text_color(cx.theme().colors.text_tertiary)
                .child(t!("tasks.filters.clear"))
                .on_click(move |_, window, cx| {
                    pane.update(cx, |pane, cx| {
                        pane.change_filters(
                            |filters| *filters = TaskFilters::default(),
                            window,
                            cx,
                        );
                    });
                })
        });
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(8.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .children(chips)
                    .children(add)
                    .children(clear),
            )
            .child(self.render_display(cx))
    }
}
