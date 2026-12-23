use std::rc::Rc;

use chrono::NaiveDate;
use glyph_core::{
    api::TaskStatusKind,
    dates::{iso_date, parse_iso_date},
    tasks::{
        filters::{TaskFilterKind, TaskFilters, toggle_value},
        priority::PRIORITIES,
    },
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, Role, SharedString, Window, div,
    prelude::*, px,
};
use gpui_base::PopoverState;

use super::{lists::path_or_tag_editor, summary::priority_filter_label};
use crate::{
    assets::IconName,
    t,
    tasks::{
        pane::TasksPane,
        widgets::{TaskGlyph, date_panel, priority_glyph, status_label},
    },
    theme::ActiveTheme as _,
    ui::{
        FloatingSurface, FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _,
        menu_row_frame,
    },
};

const LIST_WIDTH: f32 = 208.;

type Toggle = Rc<dyn Fn(&mut TaskFilters)>;

struct CheckItem {
    label: SharedString,
    icon: AnyElement,
    is_checked: bool,
    toggle: Toggle,
}

struct CheckList {
    pane: Entity<TasksPane>,
    kind: TaskFilterKind,
}

fn status_items(filters: &TaskFilters) -> Vec<CheckItem> {
    TaskStatusKind::ALL
        .map(|kind| CheckItem {
            label: status_label(kind),
            icon: TaskGlyph::new(kind).into_any_element(),
            is_checked: filters.statuses.contains(&kind),
            toggle: Rc::new(move |filters| toggle_value(&mut filters.statuses, kind)),
        })
        .into()
}

fn priority_items(filters: &TaskFilters, cx: &App) -> Vec<CheckItem> {
    let priorities = PRIORITIES.map(|priority| CheckItem {
        label: priority_filter_label(priority),
        icon: priority_glyph(Some(priority), cx).into_any_element(),
        is_checked: filters.priorities.contains(&priority),
        toggle: Rc::new(move |filters| toggle_value(&mut filters.priorities, priority)),
    });
    let none = CheckItem {
        label: t!("tasks.priority.none"),
        icon: priority_glyph(None, cx).into_any_element(),
        is_checked: filters.include_no_priority,
        toggle: Rc::new(|filters| filters.include_no_priority = !filters.include_no_priority),
    };
    priorities.into_iter().chain([none]).collect()
}

impl Render for CheckList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tasks = self.pane.read(cx).tasks().read(cx);
        let filters = &tasks.view_state().filters;
        let items = match self.kind {
            TaskFilterKind::Priority => priority_items(filters, cx),
            _ => status_items(filters),
        };
        let theme = cx.theme();
        let (hovered, ink) = (theme.colors.bg_hover, theme.colors.text_primary);
        let rows = items.into_iter().enumerate().map(|(index, item)| {
            let (pane, toggle) = (self.pane.clone(), item.toggle);
            menu_row_frame(false, cx)
                .id(index)
                .named(Role::MenuItemCheckBox, item.label.clone())
                .switched(item.is_checked)
                .tab_index(0)
                .inner_focus_ring(cx)
                .hover_fill(HoverFill::new(hovered, theme.radius.md))
                .child(item.icon)
                .child(div().min_w_0().truncate().child(item.label))
                .children(item.is_checked.then(|| {
                    div()
                        .ml_auto()
                        .child(Icon::new(IconName::Tick02Icon).color(ink))
                }))
                .on_click(move |_, window, cx| {
                    let toggle = toggle.clone();
                    pane.update(cx, |pane, cx| {
                        pane.change_filters(|filters| toggle(filters), window, cx);
                    });
                })
        });
        FloatingSurface::new()
            .min_w(px(LIST_WIDTH))
            .p(px(4.))
            .children(rows.collect::<Vec<_>>())
    }
}

fn date_editor(
    kind: TaskFilterKind,
    pane: &Entity<TasksPane>,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> AnyElement {
    let filters = &pane.read(cx).tasks().read(cx).view_state().filters;
    let value = match kind {
        TaskFilterKind::DueBefore => &filters.due_before,
        _ => &filters.due_after,
    };
    let value = value.as_deref().and_then(parse_iso_date);
    let pane = pane.clone();
    let choose = move |date: Option<NaiveDate>, window: &mut Window, cx: &mut App| {
        let date = date.map(iso_date);
        pane.update(cx, |pane, cx| {
            let change = |filters: &mut TaskFilters| match kind {
                TaskFilterKind::DueBefore => filters.due_before = date,
                _ => filters.due_after = date,
            };
            pane.change_filters(change, window, cx);
        });
    };
    date_panel(value, false, choose, window, cx).into_any_element()
}

pub(super) fn filter_editor(
    kind: TaskFilterKind,
    pane: &Entity<TasksPane>,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> AnyElement {
    match kind {
        TaskFilterKind::Status | TaskFilterKind::Priority => {
            let pane = pane.clone();
            let list = window.use_keyed_state("check-list", cx, move |_, cx| {
                let tasks = pane.read(cx).tasks().clone();
                cx.observe(&tasks, |_, _, cx| cx.notify()).detach();
                CheckList { pane, kind }
            });
            list.into_any_element()
        }
        TaskFilterKind::DueBefore | TaskFilterKind::DueAfter | TaskFilterKind::DueNone => {
            date_editor(kind, pane, window, cx)
        }
        TaskFilterKind::Note | TaskFilterKind::Folder | TaskFilterKind::Tag => {
            path_or_tag_editor(kind, pane, window, cx)
        }
    }
}
