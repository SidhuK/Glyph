use gpui::SharedString;
use markraft_core::commands::ColumnAlignment;
use markraft_gpui::{PlacedCell, TableOp};

use crate::{
    assets::IconName,
    editor::{
        edits::{move_column, move_row},
        note::NoteEditor,
        widgets::Frame,
    },
    t,
    ui::{Menu, MenuItem, Toast},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Op(TableOp),
    MoveRow { up: bool },
    MoveColumn { left: bool },
}

fn change(note: &mut NoteEditor, change: Change, cx: &mut gpui::Context<NoteEditor>) -> bool {
    match change {
        Change::Op(op) => note.edit_view(cx, |view, cx| view.table(op, cx)),
        Change::MoveRow { up } => note.apply(cx, |state| move_row(state, up)),
        Change::MoveColumn { left } => note.apply(cx, |state| move_column(state, left)),
    }
}

fn item(frame: &Frame<'_>, icon: IconName, label: SharedString, to: Change) -> MenuItem {
    let note = frame.note.clone();
    MenuItem::new(label, move |window, cx| {
        let changed = note.update(cx, |note, cx| {
            let changed = change(note, to, cx);
            note.focus_text(window, cx);
            changed
        });
        if !changed {
            Toast::error(t!("editor:tableControls.unavailable")).show(window, cx);
        }
    })
    .icon(icon)
}

pub fn row_menu(frame: &Frame<'_>, cell: PlacedCell) -> Menu {
    let row = |icon, label, to| item(frame, icon, label, to);
    Menu::new()
        .item(row(
            IconName::InsertRowUpIcon,
            t!("editor:tableControls.addRowAbove"),
            Change::Op(TableOp::AddRowBefore),
        ))
        .item(row(
            IconName::InsertRowDownIcon,
            t!("editor:tableControls.addRowBelow"),
            Change::Op(TableOp::AddRowAfter),
        ))
        .separator()
        .item(
            row(
                IconName::ArrowUp02Icon,
                t!("editor:tableControls.moveRowUp"),
                Change::MoveRow { up: true },
            )
            .disabled(cell.row <= 1),
        )
        .item(
            row(
                IconName::ArrowDown02Icon,
                t!("editor:tableControls.moveRowDown"),
                Change::MoveRow { up: false },
            )
            .disabled(cell.row == 0 || cell.row + 1 >= cell.rows),
        )
        .separator()
        .item(
            row(
                IconName::Delete02Icon,
                t!("editor:tableControls.deleteRow"),
                Change::Op(TableOp::DeleteRow),
            )
            .destructive(),
        )
}

fn alignment_menu(frame: &Frame<'_>, cell: PlacedCell) -> Menu {
    let row = |label, alignment| {
        let icon = match alignment {
            ColumnAlignment::Center => IconName::TextAlignCenterIcon,
            ColumnAlignment::Right => IconName::TextAlignRightIcon,
            _ => IconName::TextAlignLeftIcon,
        };
        item(
            frame,
            icon,
            label,
            Change::Op(TableOp::SetAlignment(alignment)),
        )
        .checked(cell.alignment == alignment)
    };
    Menu::new()
        .item(row(
            t!("editor:tableControls.alignDefault"),
            ColumnAlignment::None,
        ))
        .item(row(
            t!("editor:tableControls.alignLeft"),
            ColumnAlignment::Left,
        ))
        .item(row(
            t!("editor:tableControls.alignCenter"),
            ColumnAlignment::Center,
        ))
        .item(row(
            t!("editor:tableControls.alignRight"),
            ColumnAlignment::Right,
        ))
}

pub fn column_menu(frame: &Frame<'_>, cell: PlacedCell) -> Menu {
    let row = |icon, label, to| item(frame, icon, label, to);
    Menu::new()
        .item(row(
            IconName::InsertColumnLeftIcon,
            t!("editor:tableControls.addColumnLeft"),
            Change::Op(TableOp::AddColumnBefore),
        ))
        .item(row(
            IconName::InsertColumnRightIcon,
            t!("editor:tableControls.addColumnRight"),
            Change::Op(TableOp::AddColumnAfter),
        ))
        .separator()
        .item(
            row(
                IconName::ArrowLeft02Icon,
                t!("editor:tableControls.moveColumnLeft"),
                Change::MoveColumn { left: true },
            )
            .disabled(cell.column == 0),
        )
        .item(
            row(
                IconName::ArrowRight02Icon,
                t!("editor:tableControls.moveColumnRight"),
                Change::MoveColumn { left: false },
            )
            .disabled(cell.column + 1 >= cell.columns),
        )
        .item(
            MenuItem::submenu(
                t!("editor:tableControls.alignment"),
                alignment_menu(frame, cell),
            )
            .icon(IconName::TextAlignLeftIcon),
        )
        .separator()
        .item(
            row(
                IconName::Delete02Icon,
                t!("editor:tableControls.deleteColumn"),
                Change::Op(TableOp::DeleteColumn),
            )
            .destructive(),
        )
}
