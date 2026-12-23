use std::rc::Rc;

use glyph_core::databases::filter_options::{
    FilterDateRange, FilterOperator, FilterOperatorChoice, filter_operator_choices,
};
use gpui::{AnyElement, App, Context, Focusable as _, Window, div, prelude::*, px};

use super::{
    DisplayPanel,
    controls::{quiet_select, text_box},
    filter_inputs::FilterValue,
    filters::filter_for_column,
    rows::column_options,
};
use crate::{
    assets::IconName,
    databases::state::ActiveView,
    i18n::AppText,
    t,
    theme::ActiveTheme as _,
    ui::{IconButton, SelectOption, bare_input},
};

const JOINER_WIDTH: f32 = 45.;

fn operator_icon(operator: FilterOperator) -> IconName {
    match operator {
        FilterOperator::Equals => IconName::EqualSignIcon,
        FilterOperator::NotEquals => IconName::NotEqualSignIcon,
        FilterOperator::Contains => IconName::TextSelectionIcon,
        FilterOperator::NotContains => IconName::TextClearIcon,
        FilterOperator::StartsWith => IconName::TextAlignLeftIcon,
        FilterOperator::EndsWith => IconName::TextAlignRightIcon,
        FilterOperator::GreaterThan => IconName::GreaterThanIcon,
        FilterOperator::LessThan => IconName::LessThanIcon,
        FilterOperator::IsEmpty => IconName::CircleDashedIcon,
        FilterOperator::IsNotEmpty => IconName::CircleDotIcon,
        FilterOperator::IsTrue => IconName::CheckmarkSquare02Icon,
        FilterOperator::IsFalse => IconName::SquareIcon,
        FilterOperator::TagsContains => IconName::Tag01Icon,
        FilterOperator::AnyOf => IconName::CheckListIcon,
        FilterOperator::NoneOf => IconName::UnavailableIcon,
        FilterOperator::WithinLast7Days => IconName::Calendar03Icon,
    }
}

fn range_icon(range: FilterDateRange) -> IconName {
    match range {
        FilterDateRange::Overdue => IconName::AlarmClockIcon,
        FilterDateRange::Today => IconName::Calendar01Icon,
        FilterDateRange::ThisWeek => IconName::Calendar03Icon,
        FilterDateRange::Last7Days => IconName::CalendarRangeIcon,
        FilterDateRange::Last30Days => IconName::CalendarsIcon,
    }
}

fn operator_option(choice: FilterOperatorChoice) -> SelectOption<String> {
    let label = choice.label(&AppText);
    match choice {
        FilterOperatorChoice::Known(operator) => {
            SelectOption::new(operator.as_str().to_owned(), label).icon(operator_icon(operator))
        }
        FilterOperatorChoice::Unsupported(operator) => {
            SelectOption::new(operator, label).disabled(true)
        }
    }
}

impl DisplayPanel {
    pub(super) fn render_filter(
        &self,
        index: usize,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let quiet = theme.colors.text_tertiary;
        let joiner = match index {
            0 => t!("collections.filter.where"),
            _ => t!("collections.filter.and"),
        };
        let field = self.render_field_select(index, active, cx);
        let operator = self.render_operator_select(index, active, cx);
        let shown = active.clone();
        let remove = IconButton::new(("remove-filter", index), IconName::Delete)
            .size(px(26.))
            .color(quiet)
            .hint(t!("collections.filter.remove"))
            .on_click(cx.listener(move |panel, _, _, cx| {
                let mut filters = shown.view.filters.clone();
                filters.remove(index);
                panel.filters.0.remove(index);
                panel.set_filters(filters, None, cx);
            }));
        let value = self.render_value(index, active, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(JOINER_WIDTH))
                            .whitespace_nowrap()
                            .px(px(2.))
                            .text_color(quiet)
                            .child(joiner),
                    )
                    .child(div().flex_1().min_w_0().child(field))
                    .child(div().flex_1().min_w_0().child(operator))
                    .child(remove),
            )
            .children(value.map(|value| div().ml(px(JOINER_WIDTH + 4.)).mr(px(30.)).child(value)))
            .into_any_element()
    }

    fn render_field_select(
        &self,
        index: usize,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let value = Some(active.view.filters[index].column_id.clone());
        let options = column_options(&active.columns, cx);
        let (panel, shown) = (cx.entity(), active.clone());
        quiet_select(
            ("filter-field", index),
            value,
            options,
            cx,
            move |id, _, cx| {
                let mut columns = shown.columns.iter();
                let column = columns.find(|column| Some(&column.id) == id.as_ref());
                let mut filters = shown.view.filters.clone();
                filters[index] = filter_for_column(column);
                panel.update(cx, |panel, cx| {
                    panel.set_filters(filters, column.cloned(), cx);
                });
            },
        )
        .name(t!("collections.filter.fieldAria", index = index + 1))
        .w_full()
    }

    fn render_operator_select(
        &self,
        index: usize,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let filter = &active.view.filters[index];
        let mut columns = active.columns.iter();
        let column = columns.find(|column| column.id == filter.column_id);
        let options = filter_operator_choices(column, &filter.operator);
        let options = options.into_iter().map(operator_option).collect();
        let (panel, value) = (cx.entity(), filter.operator.clone());
        quiet_select(
            ("filter-operator", index),
            value,
            options,
            cx,
            move |operator, _, cx| {
                let is_range = operator == FilterOperator::WithinLast7Days.as_str();
                panel.update(cx, |panel, cx| {
                    panel.change_filter(index, cx, move |filter| {
                        filter.operator.clone_from(&operator);
                        if is_range {
                            let range = FilterDateRange::default().as_str();
                            filter.value_text = Some(range.to_owned());
                        }
                    });
                });
            },
        )
        .name(t!("collections.filter.operatorAria", index = index + 1))
        .w_full()
    }

    fn render_value(
        &self,
        index: usize,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let filter = &active.view.filters[index];
        if filter.operator == FilterOperator::WithinLast7Days.as_str() {
            let value = filter.value_text.clone();
            let value = value.unwrap_or_else(|| FilterDateRange::default().as_str().to_owned());
            let options = FilterDateRange::ALL.iter().map(|range| {
                SelectOption::new(range.as_str().to_owned(), range.label(&AppText))
                    .icon(range_icon(*range))
            });
            let panel = cx.entity();
            let select = quiet_select(
                ("filter-range", index),
                value,
                options.collect(),
                cx,
                move |range, _, cx| {
                    panel.update(cx, |panel, cx| {
                        panel.change_filter(index, cx, move |filter| {
                            filter.value_text = Some(range.clone());
                            filter.value_list.clear();
                        });
                    });
                },
            );
            let name = t!("collections.filter.dateRangeAria", index = index + 1);
            return Some(select.name(name).w_full().into_any_element());
        }
        match self.filters.0.get(index)? {
            FilterValue::None => None,
            FilterValue::Tag(picker) => Some(picker.clone().into_any_element()),
            FilterValue::Text { input, .. } => {
                let input = input.clone();
                Some(FilterText(input).into_any_element())
            }
        }
    }
}

#[derive(IntoElement)]
pub(super) struct FilterText(pub(super) gpui::Entity<crate::ui::InputState>);

impl RenderOnce for FilterText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focused = self.0.focus_handle(cx).is_focused(window);
        let size = cx.theme().scale.text.sm;
        text_box(focused, cx).child(bare_input(&self.0).text_size(size))
    }
}
