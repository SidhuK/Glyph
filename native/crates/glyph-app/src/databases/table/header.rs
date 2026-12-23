use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, Role, Stateful,
    div, prelude::*, px,
};

use super::{
    HEADER_HEIGHT, Table,
    layout::{Placement, TableColumn},
    render::Surface,
};
use crate::{
    assets::IconName,
    databases::{column_icon::icon_of, lane_icon::status_glyph},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, Hinted as _, Icon, IconButton, Named as _},
};

const HEADER: &str = "table-header";
const HEAD_CELL: &str = "table-head-cell";
const HANDLE_WIDTH: f32 = 8.;
const STATUS_ICON: f32 = 14.;
const DESCENDING: &str = "desc";
const NEUTRAL_STATUS: &str = "todo";

impl Table {
    fn render_sort_mark(&self, column: &TableColumn, cx: &Context<Self>) -> Option<Icon> {
        let sorts = &self.active()?.view.sorts;
        let sort = sorts
            .first()
            .filter(|sort| sort.column_id == column.column.id)?;
        let icon = match sort.direction == DESCENDING {
            true => IconName::ArrowDown02Icon,
            false => IconName::ArrowUp02Icon,
        };
        let theme = cx.theme();
        let icon = Icon::new(icon).color(theme.colors.text_secondary);
        Some(icon.size(theme.scale.icon.sm))
    }

    fn render_status_head(&self, column: &TableColumn, cx: &Context<Self>) -> Stateful<Div> {
        let label = column.column.display_label();
        let label = match label.to_lowercase() == "status" {
            true => t!("collections.statusLabel"),
            false => label.into(),
        };
        let ink = cx.theme().colors.text_tertiary;
        div()
            .id("sort")
            .named(Role::ColumnHeader, column.column.display_label())
            .inner_focus_ring(cx)
            .relative()
            .child(status_glyph(NEUTRAL_STATUS, ink, px(STATUS_ICON)))
            .children(self.render_sort_mark(column, cx).map(|mark| {
                div()
                    .absolute()
                    .top(px(-3.))
                    .left(px(STATUS_ICON - 4.))
                    .child(mark.size(px(10.)))
            }))
            .hinted(label)
    }

    fn render_label(&self, column: &TableColumn, cx: &Context<Self>) -> Stateful<Div> {
        let primary = cx.theme().colors.text_primary;
        let is_trailing = column.placement == Placement::Trailing;
        div()
            .id("sort")
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .when(is_trailing, |label| label.flex_row_reverse())
            .hover(move |style| style.text_color(primary))
            .named(Role::ColumnHeader, column.column.display_label())
            .inner_focus_ring(cx)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(column.column.display_label()),
            )
            .children(self.render_sort_mark(column, cx))
    }

    fn render_icon_picker(&self, column: &TableColumn, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let is_trailing = column.placement == Placement::Trailing;
        let (id, for_test) = (column.column.id.clone(), column.column.id.clone());
        let button = IconButton::new("column-icon", icon_of(&column.column))
            .size(theme.scale.icon.md)
            .icon_size(theme.scale.icon.md)
            .color(theme.colors.text_tertiary)
            .label(column.column.display_label())
            .revealed_by(HEAD_CELL)
            .on_click(cx.listener(move |table, _, window, cx| {
                table.pick_icon(id.clone(), window, cx);
            }));
        div()
            .flex_none()
            .map(|slot| match is_trailing {
                true => slot.mr(px(4.)),
                false => slot.ml(px(4.)),
            })
            .debug_selector(move || format!("column-icon-{for_test}"))
            .child(button)
    }

    fn render_resize_handle(&self, column: &TableColumn, cx: &mut Context<Self>) -> AnyElement {
        let strong = cx.theme().colors.border_strong;
        let is_resizing = self
            .resizing
            .as_ref()
            .is_some_and(|resizing| resizing.is_for(&column.column.id));
        let column = column.clone();
        div()
            .id("resize-column")
            .absolute()
            .top_0()
            .right(px(-HANDLE_WIDTH / 2.))
            .w(px(HANDLE_WIDTH))
            .h_full()
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |table, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    table.start_resize(&column, event.position.x, cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .bottom(px(6.))
                    .left(px(HANDLE_WIDTH / 2. - 0.5))
                    .w(px(1.))
                    .group_hover(HEAD_CELL, move |style| style.bg(strong))
                    .when(is_resizing, |line| line.bg(strong)),
            )
            .into_any_element()
    }

    fn render_divider(cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let strength = if theme.is_dark() { 40. } else { 60. };
        let line = fade(theme.colors.border_light, strength);
        div()
            .absolute()
            .top_0()
            .right_0()
            .h_full()
            .w(px(1.))
            .group_hover(HEADER, move |style| style.bg(line))
    }

    pub(super) fn render_head_cell(
        &self,
        column: &TableColumn,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, for_test) = (column.column.id.clone(), column.column.id.clone());
        let sort = cx.listener(move |table: &mut Self, _, _, cx| table.toggle_sort(&id, cx));
        let is_last = self
            .layout
            .columns
            .last()
            .is_some_and(|last| last.column.id == column.column.id);
        let divider = (!is_last).then(|| Self::render_divider(cx));
        let cell = div()
            .id(gpui::SharedString::from(format!(
                "head-{}",
                column.column.id
            )))
            .debug_selector(move || format!("head-{for_test}"))
            .group(HEAD_CELL)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w(column.width)
            .h_full()
            .pl(column.padding_left)
            .pr(column.padding_right)
            .when(column.is_title(), |cell| cell.flex_grow_1())
            .children(divider);
        if column.is_status() {
            let head = self.render_status_head(column, cx).tab_index(0);
            return cell.child(head.on_click(sort)).into_any_element();
        }
        let label = self.render_label(column, cx).tab_index(0).on_click(sort);
        let picker = self.render_icon_picker(column, cx);
        let cell = match column.placement {
            Placement::Trailing => cell.child(picker).child(label),
            _ => cell.child(label).child(picker),
        };
        cell.child(self.render_resize_handle(column, cx))
            .into_any_element()
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (surface, text) = (theme.colors.bg_primary, theme.scale.text);
        let (ink, border) = (theme.colors.text_tertiary, theme.colors.border_light);
        let cells = self.render_cells(Surface::still(surface), cx, |table, column, cx| {
            table.render_head_cell(column, cx)
        });
        div()
            .relative()
            .group(HEADER)
            .flex()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .border_b_1()
            .border_color(border)
            .bg(surface)
            .text_size(text.base)
            .font_weight(FontWeight::NORMAL)
            .text_color(ink)
            .children(cells)
            .into_any_element()
    }
}
