use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_yaml::Value;

use crate::index::open_db;
use crate::note_mutation::{commit_markdown, CommitCtx, PersistMode, SpaceChange};
use crate::notes::frontmatter::{
    parse_frontmatter_mapping, set_frontmatter_key, split_frontmatter,
};
use crate::paths;
use crate::space_fs::helpers::file_mtime_ms;

use super::super::sort_rank::status_id;

#[derive(Serialize, Deserialize)]
pub(super) struct StatusFieldUndo {
    pub(super) key: String,
    pub(super) previous: String,
    pub(super) replacement: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct NoteStatusUndo {
    pub(super) path: String,
    pub(super) fields: Vec<StatusFieldUndo>,
}

pub(super) fn indexed_status_notes(
    root: &Path,
) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let conn = open_db(root)?;
    let mut stmt = conn
        .prepare(
            "SELECT n.path, p.value_json FROM note_properties p
             JOIN notes n ON n.id = p.note_id
             WHERE p.value_type = 'status'",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut paths_by_status = BTreeMap::<String, BTreeSet<String>>::new();
    for row in rows {
        let (path, value_json) = row.map_err(|e| e.to_string())?;
        let Ok(value) = serde_json::from_str::<String>(&value_json) else {
            continue;
        };
        if let Some(id) = status_id(&value) {
            paths_by_status.entry(id).or_default().insert(path);
        }
    }
    Ok(paths_by_status)
}

pub(super) fn rewrite_note_statuses(
    ctx: &CommitCtx<'_>,
    note_path: &str,
    next_status: impl Fn(&str, &str) -> Option<String>,
) -> Result<Option<(SpaceChange, NoteStatusUndo)>, String> {
    let abs = paths::join_under(ctx.root, Path::new(note_path))?;
    let mtime_ms = file_mtime_ms(&abs);
    let markdown = std::fs::read_to_string(&abs).map_err(|e| e.to_string())?;
    let (yaml, _) = split_frontmatter(&markdown);
    let mut next = markdown.clone();
    let mut fields = Vec::new();
    for (key, value) in parse_frontmatter_mapping(yaml)? {
        let (Some(key), Some(previous)) = (key.as_str(), value.as_str()) else {
            continue;
        };
        let Some(replacement) = next_status(key, previous) else {
            continue;
        };
        next = set_frontmatter_key(&next, key, Some(&Value::String(replacement.clone())))?;
        fields.push(StatusFieldUndo {
            key: key.to_string(),
            previous: previous.to_string(),
            replacement,
        });
    }
    if fields.is_empty() {
        return Ok(None);
    }
    let committed = commit_markdown(
        ctx,
        note_path,
        &next,
        PersistMode::Replace {
            expected_mtime_ms: Some(mtime_ms),
        },
    )?;
    let undo = NoteStatusUndo {
        path: note_path.to_string(),
        fields,
    };
    Ok(Some((committed.change, undo)))
}
