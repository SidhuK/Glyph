use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, WebviewWindow};

use crate::glyph_paths::{ensure_glyph_dir, glyph_dir};
use crate::note_mutation::{SpaceChange, CHANGED_EVENT};
use crate::paths::{join_under, rewrite_entry_path, should_remove_entry};
use crate::space_fs::helpers::deny_hidden_rel_path;
use crate::{index, io_atomic, space::SpaceState, utils};

const STORE_FILE: &str = "archived_folders.json";
const STORE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct ArchivedFoldersStore {
    version: u32,
    folders: BTreeSet<String>,
}

fn normalize_folder(path: &str) -> Result<String, String> {
    let rel = Path::new(path);
    deny_hidden_rel_path(rel)?;
    join_under(Path::new(""), rel)?;
    let normalized = utils::to_slash(&rel.components().collect::<PathBuf>());
    if normalized.is_empty() {
        return Err("folder path is required".to_string());
    }
    Ok(normalized)
}

fn load(space_root: &Path) -> Result<BTreeSet<String>, String> {
    let bytes = match std::fs::read(glyph_dir(space_root)?.join(STORE_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error.to_string()),
    };
    let store: ArchivedFoldersStore =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if store.version > STORE_VERSION {
        return Err(format!(
            "unsupported archived folders version {} (max supported {STORE_VERSION})",
            store.version
        ));
    }
    Ok(store
        .folders
        .iter()
        .filter_map(|folder| normalize_folder(folder).ok())
        .collect())
}

fn save(space_root: &Path, folders: BTreeSet<String>) -> Result<(), String> {
    let store = ArchivedFoldersStore {
        version: STORE_VERSION,
        folders,
    };
    let bytes = serde_json::to_vec_pretty(&store).map_err(|error| error.to_string())?;
    let path = ensure_glyph_dir(space_root)?.join(STORE_FILE);
    io_atomic::write_atomic(&path, &bytes).map_err(|error| error.to_string())
}

fn indexed_folders(conn: &Connection) -> Result<BTreeSet<String>, String> {
    let mut stmt = conn
        .prepare("SELECT path FROM archived_folders")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<BTreeSet<String>, _>>()
        .map_err(|error| error.to_string())
}

fn replace_indexed_folders(conn: &Connection, folders: &BTreeSet<String>) -> Result<(), String> {
    conn.execute("DELETE FROM archived_folders", [])
        .map_err(|error| error.to_string())?;
    for folder in folders {
        conn.execute("INSERT INTO archived_folders(path) VALUES(?)", [folder])
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn begin_write(conn: &Connection) -> Result<Transaction<'_>, String> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())
}

pub fn sync_index(conn: &Connection, space_root: &Path) -> Result<(), String> {
    if indexed_folders(conn)? == load(space_root)? {
        return Ok(());
    }
    let tx = begin_write(conn)?;
    replace_indexed_folders(&tx, &load(space_root)?)?;
    tx.commit().map_err(|error| error.to_string())
}

fn update(
    space_root: &Path,
    change: impl Fn(BTreeSet<String>) -> BTreeSet<String>,
) -> Result<bool, String> {
    let current = load(space_root)?;
    if change(current.clone()) == current {
        return Ok(false);
    }
    let conn = index::open_db(space_root)?;
    let tx = begin_write(&conn)?;
    let next = change(load(space_root)?);
    replace_indexed_folders(&tx, &next)?;
    save(space_root, next)?;
    tx.commit().map_err(|error| error.to_string())?;
    Ok(true)
}

fn follow_path_change(
    space_root: &Path,
    change: impl Fn(BTreeSet<String>) -> BTreeSet<String>,
) -> Result<(), String> {
    let Err(error) = update(space_root, &change) else {
        return Ok(());
    };
    tracing::warn!(%error, "archived folder list was not saved; updating only the index");
    let conn = index::open_db(space_root)?;
    let tx = begin_write(&conn)?;
    replace_indexed_folders(&tx, &change(indexed_folders(&tx)?))?;
    tx.commit().map_err(|error| error.to_string())
}

pub fn rename_path(space_root: &Path, from_path: &str, to_path: &str) -> Result<(), String> {
    follow_path_change(space_root, |folders| {
        folders
            .into_iter()
            .map(|folder| rewrite_entry_path(&folder, from_path, to_path).unwrap_or(folder))
            .collect()
    })
}

pub fn delete_path(space_root: &Path, path: &str) -> Result<(), String> {
    follow_path_change(space_root, |mut folders| {
        folders.retain(|folder| !should_remove_entry(folder, path));
        folders
    })
}

pub fn existing_folders(conn: &Connection, space_root: &Path) -> Result<Vec<String>, String> {
    Ok(indexed_folders(conn)?
        .into_iter()
        .filter(|folder| {
            join_under(space_root, Path::new(folder)).is_ok_and(|absolute| absolute.is_dir())
        })
        .collect())
}

fn unarchive(space_root: &Path, folder: &str) -> Result<bool, String> {
    update(space_root, |mut folders| {
        folders.remove(folder);
        folders
    })
}

fn archive(space_root: &Path, folder: &str) -> Result<(), String> {
    update(space_root, |mut folders| {
        folders.insert(folder.to_string());
        folders
    })?;
    if !join_under(space_root, Path::new(folder))?.is_dir() && unarchive(space_root, folder)? {
        return Err("The folder no longer exists at this path".into());
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn folder_set_archived(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    path: String,
    archived: bool,
    expected_space: String,
) -> Result<(), String> {
    let root = state.root_for_window(&window)?;
    let space_path = root.to_string_lossy().to_string();
    if space_path != expected_space {
        return Err("Space changed before archiving the folder".into());
    }
    let folder = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let folder = normalize_folder(&path)?;
        if archived {
            archive(&root, &folder)?;
        } else {
            unarchive(&root, &folder)?;
        }
        Ok(folder)
    })
    .await
    .map_err(|error| error.to_string())??;
    let _ = app.emit(CHANGED_EVENT, SpaceChange::content(space_path, folder));
    Ok(())
}
