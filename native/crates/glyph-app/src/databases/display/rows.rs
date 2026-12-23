use std::rc::Rc;

use glyph_core::{
    api::{DatabaseColumn, DatabaseSort},
    databases::columns::ensure_column,
};
use gpui::{AnyElement, App, Context, Div, IntoElement, Role, SharedString, div, prelude::*, px};

use super::{DisplayPanel, Section, controls::outlined_select};
use crate::{
    assets::IconName,
    databases::{column_icon::icon_of, state::ActiveView},
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, Icon, Named as _, SelectOption},
};

const CONTROL_WIDTH: f32 = 184.;
const SHARED_WIDTH: f32 = 154.;
const ASCENDING: &str = "asc";
const DESCENDING: &str = "desc";

pub fn option_row(
    icon: IconName,
    label: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .min_w_0()
        .min_h(px(34.))
        .items_center()
        .gap(px(8.))
        .pl(px(8.))
        .pr(px(2.))
        .text_color(theme.colors.text_secondary)
        .child(
            Icon::new(icon)
                .size(theme.scale.icon.md)
                .color(theme.colors.text_tertiary),
        )
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .child(div().flex().flex_none().gap(px(4.)).child(control))
}

pub fn column_options(columns: &[DatabaseColumn], cx: &App) -> Vec<SelectOption<Option<String>>> {
    let size = cx.theme().scale.icon.sm;
    let options = columns.iter().map(|column| {
        SelectOption::new(Some(column.id.clone()), column.display_label())
            .icon(Icon::new(icon_of(column)).size(size))
    });
    options.collect()
}

fn none_option(label: SharedString) -> SelectOption<Option<String>> {
    SelectOption::new(None, label).icon(IconName::UnavailableIcon)
}

fn direction_label(column: Option<&DatabaseColumn>, direction: &str) -> SharedString {
    let kind = match column {
        Some(column) if column.is_date() => "date",
        Some(column) if column.has_kind("number") => "number",
        Some(column) if column.has_kind("checkbox") => "boolean",
        _ => "text",
    };
    t!(&format!("collections.sort.directions.{kind}.{direction}"))
}

impl DisplayPanel {
    pub(super) fn render_grouping(&self, active: &Rc<ActiveView>, cx: &App) -> AnyElement {
        let label = t!("collections.viewOptions.grouping");
        if active.group_columns.is_empty() {
            let none = div()
                .id("no-grouping")
                .relative()
                .text_color(cx.theme().colors.text_primary)
                .child(t!("collections.viewOptions.none"))
                .hinted(t!("collections.groupBy.boardHint"));
            return option_row(IconName::LayerIcon, label, none, cx).into_any_element();
        }
        let size = cx.theme().scale.icon.sm;
        let columns = active.group_columns.iter().map(|column| {
            let label = column.display_label();
            let label = match column.is_tags() || column.has_kind("multi_select") {
                true => t!("collections.groupBy.multiLane", name = label),
                false => label.into(),
            };
            SelectOption::new(Some(column.id.clone()), label)
                .icon(Icon::new(icon_of(column)).size(size))
        });
        let none = (!active.is_board()).then(|| none_option(t!("collections.groupBy.none")));
        let options = none.into_iter().chain(columns).collect();
        let value = active.group.as_ref().map(|group| group.id.clone());
        let (collections, choices) = (self.collections.clone(), active.group_columns.clone());
        let select = outlined_select("grouping", value, options, cx, move |id, _, cx| {
            let chosen = choices
                .iter()
                .find(|column| Some(&column.id) == id.as_ref());
            let column = chosen.cloned();
            collections.update(cx, |collections, cx| {
                collections.change_view(
                    move |view| {
                        if let Some(column) = &column {
                            let hidden = DatabaseColumn {
                                visible: false,
                                ..column.clone()
                            };
                            ensure_column(&mut view.columns, hidden);
                        }
                        view.group_by(column.as_ref().map(|column| column.id.as_str()));
                    },
                    cx,
                );
            });
        });
        let select = select.name(label.clone()).w(px(CONTROL_WIDTH));
        option_row(IconName::LayerIcon, label, select, cx).into_any_element()
    }

    fn set_sort(&self, sort: Option<DatabaseSort>, columns: &[DatabaseColumn], cx: &mut App) {
        let sorted = sort.as_ref().map(|sort| &sort.column_id);
        let column = columns.iter().find(|column| Some(&column.id) == sorted);
        let column = column.cloned();
        self.collections.update(cx, |collections, cx| {
            collections.change_view(
                move |view| {
                    if let Some(column) = &column {
                        ensure_column(&mut view.columns, column.clone());
                    }
                    view.sorts = sort.iter().cloned().collect();
                },
                cx,
            );
        });
    }

    pub(super) fn render_ordering(
        &self,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sort = active.view.sorts.first().cloned();
        let mut options = vec![none_option(t!("collections.viewOptions.none"))];
        options.extend(column_options(&active.columns, cx));
        let direction = sort
            .as_ref()
            .map_or(ASCENDING.to_owned(), |sort| sort.direction.clone());
        let value = sort.as_ref().map(|sort| sort.column_id.clone());
        let (panel, shown) = (cx.entity(), active.clone());
        let kept = direction.clone();
        let select = outlined_select("ordering", value, options, cx, move |id, _, cx| {
            let sort = id.map(|column_id| DatabaseSort {
                column_id,
                direction: kept.clone(),
            });
            panel.update(cx, |panel, cx| panel.set_sort(sort, &shown.columns, cx));
        });
        let width = match sort {
            Some(_) => SHARED_WIDTH,
            None => CONTROL_WIDTH,
        };
        let label = t!("collections.viewOptions.ordering");
        let toggle = sort.map(|sort| self.render_direction(sort, active, cx));
        let control = div()
            .flex()
            .gap(px(4.))
            .child(select.name(label.clone()).w(px(width)))
            .children(toggle);
        option_row(IconName::ArrowUpDownIcon, label, control, cx).into_any_element()
    }

    fn render_direction(
        &self,
        sort: DatabaseSort,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (icon, reversed) = match sort.direction.as_str() {
            DESCENDING => (IconName::SortByDown02Icon, ASCENDING),
            _ => (IconName::SortByUp02Icon, DESCENDING),
        };
        let mut columns = active.columns.iter();
        let column = columns.find(|column| column.id == sort.column_id);
        let hint = direction_label(column, &sort.direction);
        let shown = active.clone();
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("sort-direction")
            .named(Role::Button, t!("collections.sort.direction"))
            .relative()
            .flex()
            .flex_none()
            .size(px(26.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .border_1()
            .border_color(colors.border_default)
            .bg(colors.bg_primary)
            .text_color(colors.text_secondary)
            .hover(move |style| {
                style
                    .border_color(colors.border_strong)
                    .text_color(colors.text_primary)
            })
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(icon).size(theme.scale.icon.md))
            .on_click(cx.listener(move |panel, _, _, cx| {
                let sort = DatabaseSort {
                    direction: reversed.to_owned(),
                    ..sort.clone()
                };
                panel.set_sort(Some(sort), &shown.columns, cx);
            }))
            .hinted(hint)
    }

    pub(super) fn render_disclosure(
        &self,
        (icon, label): (IconName, SharedString),
        value: SharedString,
        section: Section,
        detail: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let border = match detail {
            Some(_) => colors.border_strong,
            None => colors.border_default,
        };
        let turn = if detail.is_some() { 0.5 } else { 0. };
        let button = div()
            .id(("disclosure", section as usize))
            .named(Role::Button, format!("{label}: {value}"))
            .aria_expanded(detail.is_some())
            .flex()
            .w(px(CONTROL_WIDTH))
            .h(px(26.))
            .items_center()
            .gap(px(4.))
            .pl(px(8.))
            .pr(px(6.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(colors.bg_primary)
            .text_color(colors.text_primary)
            .hover(move |style| style.border_color(colors.border_strong))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(div().flex_1().min_w_0().truncate().child(value))
            .child(
                Icon::new(IconName::ArrowDown)
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary)
                    .turn(turn),
            )
            .on_click(cx.listener(move |panel, _, _, cx| panel.toggle(section, cx)));
        let row = option_row(icon, label, button, cx);
        div()
            .flex()
            .flex_col()
            .child(row)
            .children(detail.map(|detail| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .mt(px(2.))
                    .mb(px(8.))
                    .pt(px(8.))
                    .pr(px(2.))
                    .pb(px(4.))
                    .pl(px(8.))
                    .border_t_1()
                    .border_b_1()
                    .border_color(colors.border_light)
                    .child(detail)
            }))
            .into_any_element()
    }
}
