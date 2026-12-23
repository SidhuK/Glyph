use std::rc::Rc;

use glyph_core::{
    api::{DatabaseColumn, DatabaseFilter},
    databases::{
        columns::ensure_column,
        filter_options::{FilterDateRange, FilterOperator},
        presets::{FilterPreset, FilterPresetId, filter_presets},
    },
};
use gpui::{AnyElement, App, Context, FontWeight, Role, SharedString, div, prelude::*, px};

use super::{
    DisplayPanel, Section,
    controls::{hint, text_action, wide_action},
};
use crate::{
    assets::IconName,
    databases::state::ActiveView,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Named as _},
};

const DISABLED_OPACITY: f32 = 0.55;

pub(super) fn filter_for_column(column: Option<&DatabaseColumn>) -> DatabaseFilter {
    let operator = FilterOperator::default_for(column);
    let value = match operator {
        FilterOperator::WithinLast7Days => FilterDateRange::default().as_str(),
        _ => "",
    };
    DatabaseFilter {
        column_id: column.map_or("title", |column| &column.id).to_owned(),
        operator: operator.as_str().to_owned(),
        value_text: Some(value.to_owned()),
        value_bool: None,
        value_list: Vec::new(),
    }
}

fn is_applied(filters: &[DatabaseFilter], preset: &DatabaseFilter) -> bool {
    filters.iter().any(|filter| {
        filter.column_id == preset.column_id
            && filter.operator == preset.operator
            && filter.value_text.as_deref().unwrap_or_default()
                == preset.value_text.as_deref().unwrap_or_default()
            && filter.value_bool == preset.value_bool
            && filter.value_list == preset.value_list
    })
}

fn preset_name(preset: FilterPresetId) -> SharedString {
    match preset {
        FilterPresetId::StatusNotDone => t!("collections.filter.presetNames.statusNotDone"),
        FilterPresetId::DueOverdue => t!("collections.filter.presetNames.dueOverdue"),
        FilterPresetId::DueThisWeek => t!("collections.filter.presetNames.dueThisWeek"),
        FilterPresetId::PriorityHigh => t!("collections.filter.presetNames.priorityHigh"),
        FilterPresetId::OwnerMe => t!("collections.filter.presetNames.ownerMe"),
        FilterPresetId::HasBlockedTasks => t!("collections.filter.presetNames.blockedTasks"),
        FilterPresetId::ProjectActive => t!("collections.filter.presetNames.projectActive"),
    }
}

impl DisplayPanel {
    pub(super) fn change_filter(
        &self,
        index: usize,
        cx: &mut App,
        change: impl Fn(&mut DatabaseFilter) + Send + Sync + 'static,
    ) {
        self.collections.update(cx, |collections, cx| {
            collections.change_view(
                move |view| {
                    if let Some(filter) = view.filters.get_mut(index) {
                        change(filter);
                    }
                },
                cx,
            );
        });
    }

    pub(super) fn set_filters(
        &self,
        filters: Vec<DatabaseFilter>,
        column: Option<DatabaseColumn>,
        cx: &mut App,
    ) {
        self.collections.update(cx, |collections, cx| {
            collections.change_view(
                move |view| {
                    if let Some(column) = &column {
                        ensure_column(&mut view.columns, column.clone());
                    }
                    view.filters.clone_from(&filters);
                },
                cx,
            );
        });
    }

    fn add_filter(&self, active: &ActiveView, cx: &mut App) {
        let columns = &active.columns;
        let shown = columns.iter().find(|column| column.visible);
        let filter = filter_for_column(shown.or(columns.first()));
        let mut filters = active.view.filters.clone();
        filters.push(filter);
        self.set_filters(filters, None, cx);
    }

    pub(super) fn render_filter_row(
        &self,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = active.view.filters.len();
        let value = match count {
            0 => t!("collections.viewOptions.none"),
            count => t!("collections.viewOptions.filtersApplied", count = count),
        };
        let is_open = self.expanded == Some(Section::Filters);
        let detail = is_open.then(|| self.render_filters(active, cx));
        let title = (IconName::FilterIcon, t!("collections.viewOptions.filter"));
        self.render_disclosure(title, value, Section::Filters, detail, cx)
    }

    fn render_filters(&self, active: &Rc<ActiveView>, cx: &mut Context<Self>) -> AnyElement {
        let filters = &active.view.filters;
        let unsupported = filters
            .iter()
            .position(|filter| FilterOperator::parse(&filter.operator).is_none());
        let theme = cx.theme();
        let error = unsupported.map(|index| {
            div()
                .text_size(theme.scale.text.xs)
                .text_color(theme.colors.text_error)
                .child(t!(
                    "collections.filter.unsupportedOperator",
                    index = index + 1
                ))
        });
        let add_label = match filters.is_empty() {
            true => t!("collections.filter.addFirst"),
            false => t!("collections.filter.addAnother"),
        };
        let shown = active.clone();
        let add = cx.listener(move |panel, _, _, cx| panel.add_filter(&shown, cx));
        let rows: Vec<_> = (0..filters.len())
            .map(|index| self.render_filter(index, active, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(hint(t!("collections.filter.hint"), cx))
            .child(self.render_presets(active, cx))
            .children(error)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(rows)
                    .child(wide_action("add-filter", add_label, cx, add)),
            )
            .into_any_element()
    }

    fn render_presets(
        &self,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let available = &active.document.available_properties;
        let presets = filter_presets(&active.view.columns, available);
        let chips: Vec<_> = presets
            .into_iter()
            .map(|preset| self.render_preset(preset, active, cx))
            .collect();
        let reset = (!active.view.filters.is_empty()).then(|| {
            let clear = cx.listener(|panel, _, _, cx| panel.set_filters(Vec::new(), None, cx));
            text_action(
                "reset-filters",
                t!("collections.viewOptions.reset"),
                cx,
                clear,
            )
        });
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.colors.text_tertiary)
                    .child(t!("collections.viewOptions.presets"))
                    .children(reset),
            )
            .child(div().flex().flex_wrap().gap(px(4.)).children(chips))
    }

    fn render_preset(
        &self,
        preset: FilterPreset,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let filters = active.view.filters.clone();
        let target = preset.target;
        let applied = target
            .as_ref()
            .is_some_and(|(_, filter)| is_applied(&filters, filter));
        let name = preset_name(preset.id);
        let title = match target {
            Some(_) => name.clone(),
            None => t!(
                "collections.filter.missingProperty",
                property = preset.missing_property
            ),
        };
        let chip = div()
            .id(preset.id.as_str())
            .relative()
            .flex()
            .h(px(26.))
            .max_w_full()
            .items_center()
            .px(px(8.))
            .rounded(theme.radius.md)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .border_1()
            .border_color(colors.border_light)
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .when(applied, |chip| {
                chip.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .child(div().truncate().child(name.clone()))
            .hinted(title)
            .named(Role::Button, name)
            .switched(applied);
        match target.filter(|_| !applied) {
            None => chip
                .when(applied, |chip| chip.tab_index(0).focus_ring(cx))
                .opacity(DISABLED_OPACITY)
                .into_any_element(),
            Some((column, filter)) => chip
                .tab_index(0)
                .focus_ring(cx)
                .hover(move |style| style.text_color(colors.text_primary))
                .on_click(cx.listener(move |panel, _, _, cx| {
                    let mut filters = filters.clone();
                    filters.push(filter.clone());
                    panel.set_filters(filters, Some(column.clone()), cx);
                }))
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_filter_suits_its_column() {
        assert_eq!(filter_for_column(None).operator, "contains");
        let date = DatabaseColumn {
            column_type: "updated".to_owned(),
            ..serde_json::from_value(serde_json::json!({
                "id": "updated", "type": "updated", "label": "Updated", "visible": true
            }))
            .unwrap()
        };
        let filter = filter_for_column(Some(&date));
        assert_eq!(filter.value_text.as_deref(), Some("Last 7 Days"));
        assert!(is_applied(std::slice::from_ref(&filter), &filter));
        assert!(!is_applied(&[], &filter));
    }
}
