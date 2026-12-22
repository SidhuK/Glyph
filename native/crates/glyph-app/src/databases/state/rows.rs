use std::{rc::Rc, sync::Arc};

use glyph_core::api::{DatabaseQueryResult, DatabaseRow};

#[derive(Clone, Debug, Default)]
pub struct Rows {
    items: Rc<Vec<Arc<DatabaseRow>>>,
    next_offset: Option<u32>,
    truncated: bool,
    revision: usize,
}

impl Rows {
    pub fn items(&self) -> &Rc<Vec<Arc<DatabaseRow>>> {
        &self.items
    }

    pub fn revision(&self) -> usize {
        self.revision
    }

    pub fn has_more(&self) -> bool {
        self.next_offset.is_some()
    }

    pub(super) fn end(&mut self) {
        self.next_offset = None;
    }

    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub(super) fn next_offset(&self) -> Option<u32> {
        self.next_offset
    }

    pub(super) fn replace(&mut self, result: DatabaseQueryResult) {
        let rows: Vec<_> = result.rows.into_iter().map(Arc::new).collect();
        if *self.items != rows {
            self.items = Rc::new(rows);
            self.revision += 1;
        }
        self.next_offset = result.next_offset;
        self.truncated = result.truncated;
    }

    pub(super) fn append(&mut self, result: DatabaseQueryResult) {
        let known: std::collections::HashSet<&str> = self
            .items
            .iter()
            .map(|row| row.note_path.as_str())
            .collect();
        let added: Vec<_> = result
            .rows
            .into_iter()
            .filter(|row| !known.contains(row.note_path.as_str()))
            .map(Arc::new)
            .collect();
        self.edit(|items| items.extend(added));
        self.next_offset = result.next_offset;
    }

    pub(super) fn put(&mut self, path: &str, row: DatabaseRow) {
        self.edit(|items| {
            let row = Arc::new(row);
            match items.iter_mut().find(|known| known.note_path == path) {
                Some(known) => *known = row,
                None => items.push(row),
            }
        });
    }

    pub(super) fn put_first(&mut self, row: DatabaseRow) {
        if self
            .items
            .iter()
            .any(|known| known.note_path == row.note_path)
        {
            let path = row.note_path.clone();
            return self.put(&path, row);
        }
        self.edit(|items| items.insert(0, Arc::new(row)));
    }

    pub fn find(&self, path: &str) -> Option<&Arc<DatabaseRow>> {
        self.items.iter().find(|row| row.note_path == path)
    }

    fn edit(&mut self, change: impl FnOnce(&mut Vec<Arc<DatabaseRow>>)) {
        change(Rc::make_mut(&mut self.items));
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str, title: &str) -> DatabaseRow {
        DatabaseRow {
            note_path: path.to_owned(),
            title: title.to_owned(),
            folder: String::new(),
            created: String::new(),
            updated: String::new(),
            preview: String::new(),
            tags: Vec::new(),
            linked_notes: Vec::new(),
            properties: Default::default(),
        }
    }

    fn page(paths: &[&str], next_offset: Option<u32>) -> DatabaseQueryResult {
        DatabaseQueryResult {
            rows: paths.iter().map(|path| row(path, path)).collect(),
            total_count: 9,
            next_offset,
            truncated: false,
        }
    }

    #[test]
    fn pages_join_without_repeating_a_row() {
        let mut rows = Rows::default();
        rows.replace(page(&["a", "b"], Some(2)));
        rows.append(page(&["b", "c"], None));
        let paths: Vec<_> = rows.items().iter().map(|row| &row.note_path).collect();
        assert_eq!(paths, ["a", "b", "c"]);
        assert!(!rows.has_more());
    }

    #[test]
    fn an_unchanged_page_keeps_its_revision() {
        let mut rows = Rows::default();
        rows.replace(page(&["a"], None));
        let revision = rows.revision();
        rows.replace(page(&["a"], None));
        assert_eq!(rows.revision(), revision);
        rows.put("a", row("a", "New"));
        assert_ne!(rows.revision(), revision);
        assert_eq!(rows.find("a").unwrap().title, "New");
        rows.put_first(row("z", "Z"));
        assert_eq!(rows.items()[0].note_path, "z");
    }
}
