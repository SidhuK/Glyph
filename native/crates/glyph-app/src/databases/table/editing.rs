use std::{rc::Rc, time::Duration};

use glyph_core::api::{DatabaseColumn, DatabaseRow};
use gpui::{
    AnimationExt as _, AnyElement, App, AppContext as _, Context, ElementId, Entity, FocusHandle,
    IntoElement, Subscription, Window, div, prelude::*, px,
};

use super::{
    Table,
    editor::{CellEditor, CellEditorEvent},
};
use crate::theme::{ActiveTheme as _, color::fade};

const RECEIPT: Duration = Duration::from_millis(600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellPlace {
    pub path: String,
    pub column: String,
}

impl CellPlace {
    pub fn is_at(&self, row: &DatabaseRow, column: &DatabaseColumn) -> bool {
        self.path == row.note_path && self.column == column.id
    }
}

pub struct Editing {
    pub place: CellPlace,
    pub editor: Entity<CellEditor>,
    _finished: Subscription,
}

pub struct Receipt {
    pub place: CellPlace,
    count: usize,
}

impl Table {
    pub(super) fn edit(
        &mut self,
        row: &DatabaseRow,
        column: &Rc<DatabaseColumn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !column.is_editable() {
            return;
        }
        self.select(&row.note_path, cx);
        let place = CellPlace {
            path: row.note_path.clone(),
            column: column.id.clone(),
        };
        let collections = self.collections.clone();
        let editor = cx.new(|cx| CellEditor::new(collections, row, column, window, cx));
        let finished = cx.subscribe_in(&editor, window, |table, editor, event, window, cx| {
            let is_current = |editing: &Editing| editing.editor == *editor;
            let Some(editing) = table.editing.take_if(|editing| is_current(editing)) else {
                return;
            };
            if editor.read(cx).holds_focus(window, cx) {
                table.returning = Some(editing.place.clone());
            }
            if *event == CellEditorEvent::Saved {
                table.confirm(editing.place, cx);
            }
            cx.notify();
        });
        self.editing = Some(Editing {
            place,
            editor,
            _finished: finished,
        });
        cx.notify();
    }

    pub(super) fn return_focus(
        &self,
        row: &DatabaseRow,
        column: &DatabaseColumn,
        cell: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let returning = self.returning.as_ref();
        if !returning.is_some_and(|place| place.is_at(row, column)) {
            return;
        }
        let cell = cell.clone();
        cx.defer_in(window, move |table, window, cx| {
            if table.returning.take().is_some() {
                cell.focus(window, cx);
                window.focus_next(cx);
            }
        });
    }

    pub(super) fn confirm(&mut self, place: CellPlace, cx: &mut Context<Self>) {
        let count = self.receipt.as_ref().map_or(0, |receipt| receipt.count + 1);
        self.receipt = Some(Receipt { place, count });
        cx.notify();
    }

    pub(super) fn render_receipt(
        &self,
        row: &DatabaseRow,
        column: &DatabaseColumn,
        cx: &App,
    ) -> Option<AnyElement> {
        let receipt = self.receipt.as_ref()?;
        if !receipt.place.is_at(row, column) {
            return None;
        }
        let theme = cx.theme();
        let flash = div()
            .absolute()
            .top(px(2.))
            .bottom(px(2.))
            .left(px(-4.))
            .right(px(-4.))
            .rounded(theme.radius.sm)
            .bg(fade(theme.colors.interactive_accent, 16.))
            .with_animation(
                ElementId::from(("cell-receipt", receipt.count)),
                gpui::Animation::new(RECEIPT).with_easing(gpui::ease_out_quint()),
                |flash, progress| flash.opacity(1. - progress),
            );
        Some(flash.into_any_element())
    }
}
