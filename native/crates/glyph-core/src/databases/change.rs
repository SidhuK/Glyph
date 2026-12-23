use std::path::Path;

use super::commands::{
    database_name_exists, normalize_database_name, normalize_database_source,
    normalize_new_note_folder, prune_unsupported_database_view_layouts,
};
use super::query::load_database_document;
use super::store::{load_store, save_store};
use super::types::{DatabaseDefinition, DatabaseDocument, DatabaseStore};
use crate::Core;

pub fn databases_change(
    core: &Core,
    window: &str,
    database_id: &str,
    change: impl FnOnce(&mut DatabaseDefinition),
) -> Result<DatabaseDocument, String> {
    let root = core.space().root_for_window(window)?;
    let db_store_mutex = core.space().db_store_mutex();
    let _guard = db_store_mutex
        .lock()
        .map_err(|_| "database store mutex poisoned".to_string())?;
    let mut store = load_store(&root)?;
    let index = database_index(&store, database_id)?;
    let mut next = store.databases[index].clone();
    change(&mut next);
    if next == store.databases[index] {
        return load_database_document(&root, &next);
    }
    replace_database(&root, &mut store, index, next)
}

pub(super) fn database_index(store: &DatabaseStore, database_id: &str) -> Result<usize, String> {
    store
        .databases
        .iter()
        .position(|entry| entry.id == database_id)
        .ok_or_else(|| "database not found".to_string())
}

pub(super) fn replace_database(
    root: &Path,
    store: &mut DatabaseStore,
    index: usize,
    mut next: DatabaseDefinition,
) -> Result<DatabaseDocument, String> {
    next.name = normalize_database_name(&next.name)?;
    if database_name_exists(&store.databases, &next.name, Some(&next.id)) {
        return Err("collection name already exists".to_string());
    }
    next.pinned = store.databases[index].pinned;
    next.source = normalize_database_source(root, next.source)?;
    next.new_note.folder = if next.source.kind == "folder" {
        next.source.value.clone()
    } else {
        normalize_new_note_folder(root, &next.new_note.folder)?
    };
    prune_unsupported_database_view_layouts(&mut next);
    next.updated_at = chrono::Utc::now().to_rfc3339();
    store.databases[index] = next.clone();
    save_store(root, store)?;
    load_database_document(root, &next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{databases_create, databases_update_cell, space_write_text, NewDatabaseView},
        databases::types::DatabaseCellValue,
        test_support::{wait_for_temporary_file, TestCore},
    };

    const WINDOW: &str = "main";

    fn create(core: &Core, name: &str) -> DatabaseDefinition {
        let view = NewDatabaseView {
            name: "Table".to_string(),
            layout: "table".to_string(),
        };
        let folder = Some(name.to_string());
        let document = databases_create(core, WINDOW, name.to_string(), folder, None, None, view);
        document.expect("collection is created").database
    }

    #[test]
    fn a_change_keeps_what_another_window_saved() {
        let core = TestCore::new();
        let root = core.open_space(WINDOW);
        let plans = create(&core, "Plans");
        let hide = |definition: &mut DatabaseDefinition| definition.views[0].columns.truncate(1);
        databases_change(&core, WINDOW, &plans.id, hide).unwrap();
        let rename = |definition: &mut DatabaseDefinition| definition.name = "Goals".to_string();
        let document = databases_change(&core, WINDOW, &plans.id, rename).unwrap();
        assert_eq!(document.database.name, "Goals");
        assert_eq!(document.database.views[0].columns.len(), 1);
        assert_eq!(load_store(&root).unwrap().databases, [document.database]);
    }

    #[test]
    fn a_taken_name_leaves_the_file_as_it_was() {
        let core = TestCore::new();
        let root = core.open_space(WINDOW);
        let plans = create(&core, "Plans");
        create(&core, "Goals");
        let before = load_store(&root).unwrap().databases;
        let rename = |definition: &mut DatabaseDefinition| definition.name = "goals".to_string();
        assert!(databases_change(&core, WINDOW, &plans.id, rename).is_err());
        assert_eq!(load_store(&root).unwrap().databases, before);
    }

    #[test]
    fn a_cell_does_not_overwrite_a_note_changed_meanwhile() {
        let core = TestCore::new();
        let root = core.open_space(WINDOW);
        let text = "text\n".repeat(400_000);
        space_write_text(&core, WINDOW, "a.md".into(), text, None).unwrap();
        let column = serde_json::from_value(serde_json::json!({
            "id": "tags", "type": "tags", "label": "Tags", "visible": true,
        }));
        let value = DatabaseCellValue::list("tags", vec!["new".to_string()]);
        std::thread::sleep(std::time::Duration::from_millis(5));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                wait_for_temporary_file(&root);
                std::fs::write(root.join("a.md"), "theirs").unwrap();
            });
            let updated = databases_update_cell(
                &core,
                WINDOW,
                "a.md".to_string(),
                column.unwrap(),
                value,
                None,
            );
            assert!(updated.unwrap_err().starts_with("conflict:"));
        });
        assert_eq!(
            std::fs::read_to_string(root.join("a.md")).unwrap(),
            "theirs"
        );
    }
}
