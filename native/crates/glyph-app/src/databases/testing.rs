use std::sync::Arc;

use glyph_core::api::{
    DatabaseCellValue, DatabaseColumn, DatabaseDefinition, DatabaseDocument, DatabaseRow,
    DatabaseViewDefinition,
};

use super::{display::default_columns, state::ActiveView};

pub fn column(key: &str, kind: &str) -> DatabaseColumn {
    DatabaseColumn {
        id: key.to_owned(),
        column_type: "property".to_owned(),
        label: key.to_owned(),
        icon: None,
        width: None,
        visible: true,
        property_key: Some(key.to_owned()),
        property_kind: Some(kind.to_owned()),
    }
}

pub fn row(path: &str, texts: &[(&str, &str)]) -> Arc<DatabaseRow> {
    let properties = texts.iter().map(|(key, text)| {
        let value = DatabaseCellValue::text(key, *text);
        ((*key).to_owned(), value)
    });
    Arc::new(DatabaseRow {
        note_path: path.to_owned(),
        title: path.to_owned(),
        folder: String::new(),
        created: String::new(),
        updated: String::new(),
        preview: String::new(),
        tags: Vec::new(),
        linked_notes: Vec::new(),
        properties: properties.collect(),
    })
}

pub fn table_view() -> ActiveView {
    let view: DatabaseViewDefinition = serde_json::from_value(serde_json::json!({
        "id": "table",
        "name": "Table",
        "layout": "table",
        "columns": default_columns(),
        "created_at": "",
        "updated_at": "",
    }))
    .unwrap();
    let mut database: DatabaseDefinition = serde_json::from_value(serde_json::json!({
        "id": "database",
        "name": "Plans",
        "source": { "kind": "folder" },
        "new_note": {},
        "created_at": "",
        "updated_at": "",
    }))
    .unwrap();
    database.views.push(view);
    let document = DatabaseDocument {
        database,
        available_properties: Vec::new(),
    };
    ActiveView::of(document, "table").unwrap()
}
