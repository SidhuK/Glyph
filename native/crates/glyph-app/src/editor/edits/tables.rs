use markraft_core::{
    AttrValue, Change, EditorState, Fragment, Node, Selection, Slice, TransactionSpec,
    commands::{CellPos, TableTypes, cell_at, changes_spec},
};

use crate::editor::text::markdown;

const ALIGNMENTS: &str = "alignments";

fn table_types() -> Option<TableTypes> {
    markdown::types().table_types()
}

fn moved<T: Clone>(items: &[T], from: usize, to: usize) -> Vec<T> {
    let mut items = items.to_vec();
    let item = items.remove(from);
    items.insert(to, item);
    items
}

fn cell_start(table: &Node, before: usize, row: usize, column: usize) -> Option<usize> {
    let rows = table.content().as_slice();
    let above: usize = rows.get(..row)?.iter().map(Node::node_size).sum();
    let cells = rows.get(row)?.content().as_slice();
    let beside: usize = cells.get(..column)?.iter().map(Node::node_size).sum();
    Some(before + 1 + above + 1 + beside + 1)
}

pub(super) fn caret_cell(state: &EditorState) -> Option<(CellPos, Node, usize)> {
    let place = cell_at(table_types()?, state)?;
    let table = state.doc().node_at(place.table)?.clone();
    let head = state.selection().head(state.doc());
    Some((place, table, head.checked_sub(place.cell + 1)?))
}

pub fn move_row(state: &EditorState, up: bool) -> Option<TransactionSpec> {
    let (place, table, within) = caret_cell(state)?;
    let to = if up {
        place.row.checked_sub(1)?
    } else {
        place.row + 1
    };
    if place.row == 0 || to == 0 || to >= table.child_count() {
        return None;
    }
    let first = place.row.min(to);
    let start = cell_start(&table, place.table, first, 0)? - 2;
    let rows = &table.content().as_slice()[first..first + 2];
    let size = rows[0].node_size() + rows[1].node_size();
    let swapped = Fragment::from_nodes(vec![rows[1].clone(), rows[0].clone()]);
    let change = Change::replace(start, start + size, Slice::from_fragment(swapped));
    let order = moved(table.content().as_slice(), place.row, to);
    let table = table.copy(Fragment::from_nodes(order));
    let caret = cell_start(&table, place.table, to, place.column)? + within;
    changes_spec(state, vec![change], "format.block")
        .map(|spec| spec.selection(Selection::cursor(caret)))
}

pub fn move_column(state: &EditorState, left: bool) -> Option<TransactionSpec> {
    let (place, table, within) = caret_cell(state)?;
    let width = table.content().as_slice().first()?.child_count();
    let to = if left {
        place.column.checked_sub(1)?
    } else {
        place.column + 1
    };
    if to >= width {
        return None;
    }
    let rows = table.content().as_slice().iter().map(|row| {
        let cells = row.content().as_slice();
        if place.column.max(to) < cells.len() {
            row.copy(Fragment::from_nodes(moved(cells, place.column, to)))
        } else {
            row.clone()
        }
    });
    let rows = Fragment::from_nodes(rows.collect::<Vec<_>>());
    let named = table.attrs().get(ALIGNMENTS).and_then(AttrValue::as_str);
    let mut named: Vec<&str> = named.unwrap_or_default().split(',').collect();
    named.resize(width, "none");
    let alignments = moved(&named, place.column, to).join(",");
    let attrs = table.attrs().with(ALIGNMENTS, alignments.as_str());
    let changed = table.copy(rows).with_attrs(attrs);
    let caret = cell_start(&changed, place.table, place.row, to)? + within;
    let end = place.table + table.node_size();
    let slice = Slice::from_fragment(Fragment::from_node(changed));
    changes_spec(
        state,
        vec![Change::replace(place.table, end, slice)],
        "format.block",
    )
    .map(|spec| spec.selection(Selection::cursor(caret)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::{after, state, written};

    const TABLE: &str = "| A | B |\n| :-- | --: |\n| 1 | 2 |\n| 3 | @4 |\n";

    #[test]
    fn rows_move_past_each_other_but_never_into_the_header() {
        let held = state(TABLE);
        let up = after(&held, move_row(&held, true));
        let text = written(&up);
        let rows: Vec<&str> = text.lines().skip(2).collect();
        assert!(rows[0].contains("@4") && rows[1].contains('1'), "{text}");
        assert!(move_row(&up, true).is_none());
        assert!(move_row(&held, false).is_none());
        let down = after(&up, move_row(&up, false));
        assert_eq!(written(&down), written(&held));
    }

    #[test]
    fn a_column_takes_its_alignment_along() {
        let held = state(TABLE);
        let moved = after(&held, move_column(&held, true));
        let text = written(&moved);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].find('B') < lines[0].find('A'), "{text}");
        assert!(
            lines[1].trim_start_matches(['|', ' ']).starts_with('-'),
            "{text}"
        );
        assert!(lines[3].find("@4") < lines[3].find('3'), "{text}");
        assert!(move_column(&held, false).is_none());
    }
}
