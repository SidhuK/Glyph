use std::sync::Arc;

use glyph_core::{
    api::DatabaseRow,
    databases::{
        board::row_groups,
        board_order::{CardOrder, order_rows},
    },
};
use gpui::SharedString;

use crate::databases::state::ActiveView;

#[derive(Clone, Debug)]
pub struct Group {
    pub id: SharedString,
    pub label: SharedString,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub enum TableItem {
    Group(Group),
    Row {
        row: Arc<DatabaseRow>,
        group: Option<SharedString>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct TableItems {
    pub items: Vec<TableItem>,
    pub loaded: Arc<CardOrder>,
}

impl TableItems {
    pub fn new(rows: &[Arc<DatabaseRow>], active: &ActiveView, order: Option<&CardOrder>) -> Self {
        let Some(column) = &active.group else {
            let items = rows.iter().map(|row| TableItem::Row {
                row: row.clone(),
                group: None,
            });
            return Self {
                items: items.collect(),
                loaded: Arc::default(),
            };
        };
        let mut groups = row_groups(rows, column);
        if active.view.sorts.is_empty() {
            for group in &mut groups {
                if let Some(saved) = order.and_then(|order| order.get(&group.id)) {
                    order_rows(&mut group.rows, saved);
                }
            }
        }
        let loaded = groups.iter().map(|group| {
            let paths = group.rows.iter().map(|row| row.note_path.clone());
            (group.id.clone(), paths.collect())
        });
        let loaded = Arc::new(loaded.collect());
        let items = groups.into_iter().flat_map(|group| {
            let id = SharedString::from(group.id);
            let header = TableItem::Group(Group {
                id: id.clone(),
                label: group.label.into(),
                count: group.rows.len(),
            });
            let rows = group.rows.into_iter().map(move |row| TableItem::Row {
                row,
                group: Some(id.clone()),
            });
            std::iter::once(header).chain(rows)
        });
        Self {
            items: items.collect(),
            loaded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::testing::{column, row, table_view};

    fn described(items: &TableItems) -> Vec<String> {
        items
            .items
            .iter()
            .map(|item| match item {
                TableItem::Group(group) => format!("{} {}", group.label, group.count),
                TableItem::Row { row, .. } => row.note_path.clone(),
            })
            .collect()
    }

    #[test]
    fn groups_keep_their_saved_order_until_a_sort_is_chosen() {
        let rows = [
            row("a", &[("priority", "high")]),
            row("b", &[("priority", "high")]),
            row("c", &[]),
        ];
        let mut active = table_view();
        assert_eq!(
            described(&TableItems::new(&rows, &active, None)),
            ["a", "b", "c"]
        );
        active.group = Some(column("priority", "priority"));
        let order = CardOrder::from([("High".to_owned(), vec!["b".to_owned()])]);
        let items = TableItems::new(&rows, &active, Some(&order));
        assert_eq!(
            described(&items),
            ["High 2", "b", "a", "No priority yet 1", "c"]
        );
        assert_eq!(items.loaded["High"], ["b", "a"]);
        active.view.sorts.push(glyph_core::api::DatabaseSort {
            column_id: "title".to_owned(),
            direction: "asc".to_owned(),
        });
        let items = TableItems::new(&rows, &active, Some(&order));
        assert_eq!(described(&items)[1..3], ["a", "b"]);
    }
}
