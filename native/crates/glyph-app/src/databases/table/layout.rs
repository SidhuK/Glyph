use std::{ops::Range, rc::Rc};

use glyph_core::api::DatabaseColumn;
use gpui::{Pixels, px};

use crate::databases::state::ActiveView;

pub const EDGE_PADDING: f32 = 16.;
const CELL_PADDING: f32 = 12.;
const AFTER_STATUS: f32 = 8.;
const TITLE: &str = "title";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Status,
    Title,
    Trailing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    pub column: Rc<DatabaseColumn>,
    pub placement: Placement,
    pub width: Pixels,
    pub padding_left: Pixels,
    pub padding_right: Pixels,
}

impl TableColumn {
    pub fn is_status(&self) -> bool {
        self.placement == Placement::Status
    }

    pub fn is_title(&self) -> bool {
        self.placement == Placement::Title
    }

    pub fn inner_width(&self) -> Pixels {
        (self.width - self.padding_left - self.padding_right).max(px(0.))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableLayout {
    pub columns: Vec<TableColumn>,
}

fn placement_of(column: &DatabaseColumn) -> Placement {
    match column {
        column if column.column_type == TITLE => Placement::Title,
        column if column.is_status() => Placement::Status,
        _ => Placement::Trailing,
    }
}

fn shown_columns(active: &ActiveView) -> Vec<&DatabaseColumn> {
    let grouped = active
        .group
        .as_ref()
        .filter(|group| !group.holds_many_lanes());
    let shown = |column: &&DatabaseColumn| {
        column.visible
            && (column.column_type == TITLE || grouped.is_none_or(|group| group.id != column.id))
    };
    let mut columns: Vec<_> = active.view.columns.iter().filter(shown).collect();
    if columns.iter().any(|column| column.column_type == TITLE) {
        columns.sort_by_key(|column| !column.is_status());
    }
    columns
}

impl TableLayout {
    pub fn new(active: &ActiveView, resized: Option<(&str, Pixels)>) -> Self {
        let columns = shown_columns(active);
        let count = columns.len();
        let mut after_status = false;
        let place = |(index, column): (usize, &DatabaseColumn)| {
            let placement = placement_of(column);
            let is_status = placement == Placement::Status;
            let padding_left = match index {
                0 => EDGE_PADDING,
                _ if after_status && placement == Placement::Title => AFTER_STATUS,
                _ => CELL_PADDING,
            };
            after_status = is_status;
            let padding_right = match index {
                _ if is_status => 0.,
                _ if index + 1 == count => EDGE_PADDING,
                _ => CELL_PADDING,
            };
            let width = resized
                .filter(|(id, _)| *id == column.id)
                .map_or(px(column.width_or_default() as f32), |(_, width)| width);
            TableColumn {
                column: Rc::new(column.clone()),
                placement,
                width,
                padding_left: px(padding_left),
                padding_right: px(padding_right),
            }
        };
        let columns = columns.into_iter().enumerate().map(place).collect();
        Self { columns }
    }

    pub fn min_width(&self) -> Pixels {
        self.width_of(0..self.columns.len())
    }

    pub fn width_of(&self, range: Range<usize>) -> Pixels {
        self.columns[range]
            .iter()
            .fold(px(0.), |total, column| total + column.width)
    }

    pub fn has_status(&self) -> bool {
        self.columns.iter().any(TableColumn::is_status)
    }

    pub fn pinned_count(&self) -> usize {
        let is_pinned = |column: &TableColumn| column.placement != Placement::Trailing;
        match self.columns.as_slice() {
            [first, second, ..] if first.is_status() && second.is_title() => 2,
            [first, ..] if is_pinned(first) => 1,
            _ => 0,
        }
    }

    pub fn visible(&self, scrolled: Pixels, available: Pixels) -> Range<usize> {
        let first = self.pinned_count();
        let pinned = self.width_of(0..first);
        let mut left = pinned;
        let mut range = self.columns.len()..self.columns.len();
        for (index, column) in self.columns.iter().enumerate().skip(first) {
            let right = left + column.width;
            if right > scrolled + pinned && left < scrolled + available {
                range.start = range.start.min(index);
                range.end = index + 1;
            }
            left = right;
        }
        if range.start > range.end {
            range.start = range.end;
        }
        range
    }
}

#[cfg(test)]
mod tests {
    use glyph_core::databases::columns::ensure_column;

    use super::*;
    use crate::databases::testing::{column, table_view};

    fn ids(layout: &TableLayout) -> Vec<&str> {
        layout
            .columns
            .iter()
            .map(|shown| shown.column.id.as_str())
            .collect()
    }

    #[test]
    fn status_leads_the_title() {
        let mut active = table_view();
        ensure_column(&mut active.view.columns, column("status", "status"));
        let layout = TableLayout::new(&active, None);
        assert_eq!(ids(&layout), ["status", "title", "tags", "updated"]);
        assert_eq!(layout.pinned_count(), 2);
        assert_eq!(layout.columns[1].padding_left, px(AFTER_STATUS));
    }

    #[test]
    fn a_grouped_single_value_column_is_hidden() {
        let mut active = table_view();
        let priority = column("priority", "priority");
        ensure_column(&mut active.view.columns, priority.clone());
        active.group = Some(priority);
        assert_eq!(
            ids(&TableLayout::new(&active, None)),
            ["title", "tags", "updated"]
        );
        active.group = active.view.columns.iter().find(|c| c.is_tags()).cloned();
        assert_eq!(
            ids(&TableLayout::new(&active, None)),
            ["title", "tags", "updated", "priority"]
        );
    }

    #[test]
    fn only_columns_inside_the_pane_are_drawn() {
        let layout = TableLayout::new(&table_view(), None);
        let title = layout.columns[0].width;
        let tags = layout.columns[1].width;
        assert_eq!(layout.visible(px(0.), title + px(1.)), 1..2);
        assert_eq!(layout.visible(tags + px(1.), title + tags), 2..3);
        assert_eq!(layout.visible(px(9000.), px(100.)), 3..3);
    }
}
