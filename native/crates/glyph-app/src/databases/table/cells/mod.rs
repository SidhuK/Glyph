mod lists;
mod option;
mod text;

use std::{rc::Rc, sync::Arc};

use glyph_core::api::{DatabaseCellValue, DatabaseRow};
use gpui::{AnyElement, ClickEvent, Context, Div, IntoElement, Stateful, Window, div, prelude::*};

use super::{
    Table,
    editing::CellPlace,
    layout::{Placement, TableColumn},
};
use crate::ui::{Switch, WorkflowKind};

pub(super) struct CellInput<'a> {
    pub row: &'a Arc<DatabaseRow>,
    pub column: &'a TableColumn,
    pub value: DatabaseCellValue,
    pub is_selected: bool,
}

impl Table {
    pub(super) fn cell_button(&self, input: &CellInput, cx: &mut Context<Self>) -> Stateful<Div> {
        let (row, column) = (input.row.clone(), Rc::clone(&input.column.column));
        let is_trailing = input.column.placement == Placement::Trailing;
        div()
            .id("cell-value")
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .when(is_trailing, |cell| cell.justify_end())
            .on_click(cx.listener(move |table, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                match event.click_count() > 1 {
                    true => table.edit(&row, &column, window, cx),
                    false => table.select(&row.note_path, cx),
                }
            }))
    }

    fn render_checkbox(&self, input: &CellInput, cx: &mut Context<Self>) -> AnyElement {
        let (path, column) = (input.row.note_path.clone(), input.column.column.clone());
        let is_checked = input.value.value_bool.unwrap_or(false);
        let table = cx.entity();
        let switch = Switch::new("checkbox", is_checked, move |checked, _, cx| {
            let value = DatabaseCellValue::checkbox(Some(checked));
            table.update(cx, |table, cx| {
                table.select(&path, cx);
                table.save_now(&path, &column, value, cx);
            });
        });
        self.cell_button(input, cx)
            .child(switch.small())
            .into_any_element()
    }

    pub(super) fn render_cell(
        &self,
        row: &Arc<DatabaseRow>,
        column: &TableColumn,
        is_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editing = self.editing.as_ref();
        let editing = editing.filter(|editing| editing.place.is_at(row, &column.column));
        if let Some(editing) = editing {
            let editor = editing.editor.clone();
            return div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(editor)
                .into_any_element();
        }
        let input = CellInput {
            value: column.column.cell_value(row),
            row,
            column,
            is_selected,
        };
        if column.column.has_kind("checkbox") {
            return self.render_checkbox(&input, cx);
        }
        if let Some(kind) = WorkflowKind::from_id(&input.value.kind) {
            return self.render_option(kind, &input, cx);
        }
        match input.value.kind.as_str() {
            "tags" => self.render_tags(&input, cx),
            "relation" | "multi_select" => self.render_pills(&input, window, cx),
            _ if column.is_title() => self.render_title(&input, cx),
            _ => self.render_text(&input, cx),
        }
    }

    pub(super) fn save_now(
        &mut self,
        path: &str,
        column: &Rc<glyph_core::api::DatabaseColumn>,
        value: DatabaseCellValue,
        cx: &mut Context<Self>,
    ) {
        let saved = self.collections.update(cx, |collections, cx| {
            collections.save_cell(path, column.as_ref().clone(), value, cx)
        });
        let place = CellPlace {
            path: path.to_owned(),
            column: column.id.clone(),
        };
        cx.spawn(async move |table, cx| {
            if saved.await.is_err() {
                return;
            }
            if let Err(error) = table.update(cx, |table, cx| table.confirm(place, cx)) {
                tracing::debug!(%error, "the table closed before the cell was saved");
            }
        })
        .detach();
    }
}
