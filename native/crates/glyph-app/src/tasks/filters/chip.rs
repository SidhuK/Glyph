use glyph_core::tasks::filters::{FilterOperator, TaskFilterKind, TaskFilters};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};

use super::{TOOL_HEIGHT, editor::filter_editor, kind_icon, kind_label, summary::filter_summary};
use crate::{
    assets::IconName,
    t,
    tasks::pane::TasksPane,
    theme::{ActiveTheme as _, color::fade},
    ui::{Icon, Pressable, popover},
};

const REMOVE_WIDTH: f32 = 24.;
const VALUE_WIDTH: f32 = 22.;

fn chip_label(kind: TaskFilterKind, value: Option<SharedString>, cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let colors = theme.colors;
    let operator = kind.operator().filter(|_| value.is_some());
    let operator = operator.map(|operator| {
        let text = match operator {
            FilterOperator::In => t!("tasks.filters.ops.in"),
            FilterOperator::Is => t!("tasks.filters.ops.is"),
        };
        div()
            .text_color(colors.text_tertiary)
            .child(text)
            .into_any_element()
    });
    let width = theme.scale.text.xs * (VALUE_WIDTH * 0.56);
    let value = value.map(|value| {
        div()
            .max_w(width)
            .truncate()
            .text_color(colors.text_primary)
            .font_weight(FontWeight::MEDIUM)
            .child(value)
            .into_any_element()
    });
    let icon = Icon::new(kind_icon(kind)).size(theme.scale.icon.xs);
    [icon.into_any_element(), kind_label(kind).into_any_element()]
        .into_iter()
        .chain(operator)
        .chain(value)
        .collect()
}

impl TasksPane {
    fn close_filter(&mut self, kind: TaskFilterKind, cx: &mut Context<Self>) {
        if self.pending_filter() == Some(kind) {
            self.set_pending_filter(None, cx);
        }
    }

    pub(super) fn render_chip(
        &self,
        kind: TaskFilterKind,
        filters: &TaskFilters,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = kind.as_str();
        let today = self.tasks().read(cx).today();
        let label = chip_label(kind, filter_summary(kind, filters, today, cx), cx);
        let open = window.use_keyed_state(SharedString::from(format!("open-{id}")), cx, |_, _| {
            self.pending_filter() == Some(kind)
        });
        let theme = cx.theme();
        let colors = theme.colors;
        let main = Pressable::new("filter")
            .h_full()
            .px(px(8.))
            .gap(px(5.))
            .rounded(px(0.))
            .text_color(colors.text_secondary)
            .label(t!("tasks.filters.editFilter", name = kind_label(kind)))
            .children(label);
        let main = match kind {
            TaskFilterKind::DueNone => main.into_any_element(),
            _ => {
                let (pane, edited, shown) = (cx.entity(), cx.entity(), open.clone());
                popover(SharedString::from(format!("filter-{id}")))
                    .h_full()
                    .offset(px(6.))
                    .open(*open.read(cx))
                    .on_open_change(move |is_open, _, cx| {
                        shown.write(cx, *is_open);
                        if !is_open {
                            pane.update(cx, |pane, cx| pane.close_filter(kind, cx));
                        }
                    })
                    .trigger(main.hover_fill(colors.bg_hover))
                    .content(move |_, window, cx| filter_editor(kind, &edited, window, cx))
                    .into_any_element()
            }
        };
        let pane = cx.entity();
        let remove = Pressable::new("remove-filter")
            .selector(format!("remove-filter-{id}"))
            .w(px(REMOVE_WIDTH))
            .h_full()
            .justify_center()
            .rounded(px(0.))
            .border_l_1()
            .border_color(fade(colors.border_default, 50.))
            .text_color(colors.text_tertiary)
            .hover_fill(colors.bg_hover)
            .hover_ink(colors.text_primary)
            .hint(t!("tasks.filters.removeFilter", name = kind_label(kind)))
            .child(Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.xs))
            .on_click(move |_, window, cx| {
                pane.update(cx, |pane, cx| {
                    pane.close_filter(kind, cx);
                    pane.change_filters(|filters| filters.clear(kind), window, cx);
                });
            });
        div()
            .id(id)
            .flex()
            .flex_none()
            .h(px(TOOL_HEIGHT))
            .overflow_hidden()
            .rounded(theme.radius.md)
            .border_1()
            .border_color(fade(colors.border_default, 72.))
            .bg(colors.bg_primary)
            .text_size(theme.scale.text.xs)
            .child(main)
            .child(remove)
            .into_any_element()
    }
}
