use crate::Core;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use regex::Regex;
use rig::completion::ToolDefinition;
use rig::tool::Tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::seen_files::SeenFiles;
use crate::note_mutation::{
    commit_markdown, emit_changed, reindex_after_rename, replace_unchanged, unindex_path,
    CommitCtx, PersistMode, SpaceChange, CONFLICT,
};
use crate::space::state::{mark_recent_local_change, RecentLocalChanges};
use crate::space_fs::read_write::trash::move_path_to_trash;
use crate::{index::open_db, io_atomic, paths, utils};

const MAX_READ_BYTES: u64 = 512 * 1024;
const MAX_READ_CHARS: usize = 12_000;
const MAX_LIST_LIMIT: usize = 5_000;
const MAX_SEARCH_LIMIT: usize = 200;
const CONFIRM_TOKEN: &str = "CONFIRM";
const ALREADY_EXISTS: &str = "file already exists";
const CHANGED_SINCE_READ: &str =
    "nothing was written, because this file changed after you read it; read it again with read_file";

#[derive(Clone)]
struct SpaceWriteCtx {
    core: Core,
    window_label: String,
    recent: RecentLocalChanges,
    seen: SeenFiles,
}

impl SpaceWriteCtx {
    async fn save_before_reading(&self) {
        if let Err(error) = self.core.save_open_edits().await {
            tracing::warn!(%error, "the assistant reads files without the newest edits");
        }
    }

    async fn save_before_writing(&self) -> Result<(), String> {
        let saved = self.core.save_open_edits().await;
        saved.map_err(|error| {
            err_payload(&format!(
                "nothing was changed, because the user has unsaved text that could not be saved: {error}"
            ))
        })
    }

    fn while_no_note_is_written<T>(
        &self,
        work: impl FnOnce() -> Result<T, ToolError>,
    ) -> Result<T, ToolError> {
        let note_mutation_mutex = self.core.space().note_mutation_mutex();
        let _guard = note_mutation_mutex
            .lock()
            .map_err(|_| ToolError("note mutation mutex poisoned".to_string()))?;
        work()
    }

    fn move_to_trash(&self, root: &Path, rel: &str, abs: &Path) -> Result<(), ToolError> {
        let is_dir = abs.is_dir();
        move_path_to_trash(abs)?;
        unindex_path(root, rel, abs, &self.recent, is_dir);
        emit_changed(
            &self.core,
            &self.window_label,
            &SpaceChange::remove(space_path(root), rel, is_dir),
        );
        Ok(())
    }
}

async fn in_background(
    work: impl FnOnce() -> Result<String, ToolError> + Send + 'static,
) -> Result<String, ToolError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ToolError(error.to_string()))?
}

fn space_path(root: &Path) -> String {
    root.to_string_lossy().into_owned()
}

fn commit_markdown_tool(
    root: &Path,
    ctx: &SpaceWriteCtx,
    rel: &str,
    text: &str,
    mode: PersistMode,
) -> Result<u64, ToolError> {
    let create_only = matches!(mode, PersistMode::CreateNew);
    let committed = commit_markdown(
        &CommitCtx {
            root,
            recent: &ctx.recent,
            space_path: &space_path(root),
        },
        rel,
        text,
        mode,
    )?;
    if create_only && !committed.created {
        return Err(ToolError(ALREADY_EXISTS.to_string()));
    }
    emit_changed(&ctx.core, &ctx.window_label, &committed.change);
    Ok(committed.mtime_ms)
}

#[derive(Debug, Clone)]
pub struct ToolError(pub String);

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ToolError {}
impl From<String> for ToolError {
    fn from(value: String) -> Self {
        Self(value)
    }
}
impl From<std::io::Error> for ToolError {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}

fn deny_hidden_rel_path(rel: &Path) -> Result<(), ToolError> {
    for c in rel.components() {
        if c.as_os_str().to_string_lossy().starts_with('.') {
            return Err(ToolError("hidden paths are not accessible".to_string()));
        }
    }
    Ok(())
}

fn is_utf8_text(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    std::str::from_utf8(&bytes).is_ok()
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, ToolError> {
    let normalized = normalize_rel_path(rel)?;
    let rel = PathBuf::from(normalized);
    deny_hidden_rel_path(&rel)?;
    let abs = paths::join_under(root, &rel).map_err(ToolError)?;
    let nearest = abs
        .ancestors()
        .find(|path| path.symlink_metadata().is_ok())
        .unwrap_or(root);
    if nearest.canonicalize()?.starts_with(root.canonicalize()?) {
        Ok(abs)
    } else {
        Err(ToolError("the path leads out of the space".to_string()))
    }
}

fn safe_join_below(root: &Path, rel: &str) -> Result<PathBuf, ToolError> {
    let abs = safe_join(root, rel)?;
    if abs == root {
        return Err(ToolError("a path inside the space is required".to_string()));
    }
    Ok(abs)
}

fn is_same_file(one: &Path, other: &Path) -> bool {
    one.canonicalize()
        .is_ok_and(|one| other.canonicalize().is_ok_and(|other| one == other))
}

fn normalize_rel_path(raw: &str) -> Result<String, ToolError> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "." {
        return Ok(String::new());
    }

    let mut out = Vec::<&str>::new();
    for part in trimmed.split('/') {
        let p = part.trim();
        if p.is_empty() || p == "." {
            continue;
        }
        if p == ".." {
            return Err(ToolError(
                "parent path segments are not accessible".to_string(),
            ));
        }
        if p.starts_with('.') {
            return Err(ToolError("hidden paths are not accessible".to_string()));
        }
        out.push(p);
    }
    Ok(out.join("/"))
}

fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ok(payload: serde_json::Value) -> String {
    json!({"ok": true, "payload": payload}).to_string()
}

fn err_payload(error: &str) -> String {
    json!({"ok": false, "error": error}).to_string()
}

fn tool_definition<T: JsonSchema>(name: &str, description: &str) -> ToolDefinition {
    let mut parameters = serde_json::to_value(schemars::schema_for!(T))
        .unwrap_or_else(|_| json!({"type": "object"}));
    if let Some(root) = parameters.as_object_mut() {
        let object = if root.contains_key("properties") {
            Some(root)
        } else {
            root.get_mut("schema").and_then(|v| v.as_object_mut())
        };
        if let Some(schema_obj) = object {
            if let Some(props) = schema_obj.get("properties").and_then(|v| v.as_object()) {
                let required = props
                    .keys()
                    .map(|k| serde_json::Value::String(k.clone()))
                    .collect::<Vec<_>>();
                schema_obj.insert("required".to_string(), serde_json::Value::Array(required));
            }
        }
    }
    ToolDefinition {
        name: name.to_string(),
        description: description.to_string(),
        parameters,
    }
}

#[derive(Clone)]
pub struct ListDirTool {
    pub root: PathBuf,
}
#[derive(Deserialize, JsonSchema)]
pub struct ListDirArgs {
    path: Option<String>,
    recursive: Option<bool>,
    depth: Option<u32>,
    limit: Option<u32>,
}
impl Tool for ListDirTool {
    const NAME: &'static str = "list_dir";
    type Args = ListDirArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<ListDirArgs>(
            Self::NAME,
            "List files and folders under a space-relative path.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl ListDirTool {
    fn run(&self, args: ListDirArgs) -> Result<String, ToolError> {
        let dir = args.path.unwrap_or_default();
        let start = safe_join(&self.root, &dir)?;
        if !start.exists() {
            return Ok(ok(json!({"files": [], "truncated": false})));
        }
        let recursive = args.recursive.unwrap_or(false);
        let depth = args.depth.unwrap_or(3) as usize;
        let limit = args.limit.unwrap_or(200).min(MAX_LIST_LIMIT as u32) as usize;
        let mut out = Vec::new();
        let mut stack = vec![(PathBuf::from(dir.clone()), 0usize)];
        while let Some((rel, d)) = stack.pop() {
            let abs = safe_join(&self.root, &rel.to_string_lossy())?;
            let entries = match fs::read_dir(abs) {
                Ok(v) => v,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let child_rel = rel.join(&name);
                let meta = match entry.metadata() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                out.push(json!({
                    "name": name,
                    "rel_path": child_rel.to_string_lossy().to_string(),
                    "kind": if meta.is_dir() { "dir" } else { "file" },
                    "is_markdown": meta.is_file() && utils::is_markdown_path(&child_rel),
                    "size_bytes": if meta.is_file() { meta.len() } else { 0 },
                    "mtime_ms": mtime_ms(&meta),
                }));
                if out.len() >= limit {
                    return Ok(ok(json!({"files": out, "truncated": true})));
                }
                if recursive && meta.is_dir() && d < depth {
                    stack.push((child_rel, d + 1));
                }
            }
        }
        Ok(ok(json!({"files": out, "truncated": false})))
    }
}

#[derive(Clone)]
pub struct SearchTool {
    pub root: PathBuf,
}
#[derive(Deserialize, JsonSchema)]
pub struct SearchArgs {
    query: String,
    path: Option<String>,
    regex: Option<bool>,
    file_types: Option<Vec<String>>,
    limit: Option<u32>,
}
impl Tool for SearchTool {
    const NAME: &'static str = "search";
    type Args = SearchArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<SearchArgs>(
            Self::NAME,
            "Search file names and text content in the space.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl SearchTool {
    fn run(&self, args: SearchArgs) -> Result<String, ToolError> {
        let query = args.query.trim();
        if query.is_empty() {
            return Ok(err_payload("query is required"));
        }
        let limit = args.limit.unwrap_or(30).min(MAX_SEARCH_LIMIT as u32) as usize;
        let dir = args.path.unwrap_or_default();
        let root = safe_join(&self.root, &dir)?;
        if !root.exists() {
            return Ok(ok(json!({"results": [], "truncated": false})));
        }
        if dir.trim().is_empty() && !args.regex.unwrap_or(false) {
            let conn = open_db(&self.root).map_err(ToolError)?;
            let mut rows = Vec::new();
            if let Ok(mut stmt) = conn.prepare("SELECT id, title, snippet(notes_fts, 2, '⟦', '⟧', '…', 10) AS snip, bm25(notes_fts) AS score FROM notes_fts WHERE notes_fts MATCH ? ORDER BY score LIMIT ?") {
                if let Ok(mut q) = stmt.query(rusqlite::params![query, limit as i64]) {
                    while let Some(row) = q.next().map_err(|e| ToolError(e.to_string()))? {
                        rows.push(json!({
                            "id": row.get::<_, String>(0).map_err(|e| ToolError(e.to_string()))?,
                            "title": row.get::<_, String>(1).map_err(|e| ToolError(e.to_string()))?,
                            "snippet": row.get::<_, String>(2).map_err(|e| ToolError(e.to_string()))?,
                            "score": row.get::<_, f64>(3).map_err(|e| ToolError(e.to_string()))?,
                        }));
                    }
                }
            }
            if !rows.is_empty() {
                return Ok(ok(
                    json!({"results": rows, "truncated": false, "source": "fts"}),
                ));
            }
        }
        let matcher = if args.regex.unwrap_or(false) {
            Some(Regex::new(query).map_err(|e| ToolError(e.to_string()))?)
        } else {
            None
        };
        let exts = args.file_types.unwrap_or_default();
        let mut out = Vec::new();
        let mut stack = vec![PathBuf::from(dir)];
        while let Some(rel_dir) = stack.pop() {
            let abs_dir = safe_join(&self.root, &rel_dir.to_string_lossy())?;
            let entries = match fs::read_dir(abs_dir) {
                Ok(v) => v,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let meta = match entry.metadata() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let rel = rel_dir.join(&name);
                if meta.is_dir() {
                    stack.push(rel);
                    continue;
                }
                if !meta.is_file() || meta.len() > MAX_READ_BYTES || !is_utf8_text(&entry.path()) {
                    continue;
                }
                if !exts.is_empty() {
                    let ext = rel
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                    if !exts.iter().any(|x| x.eq_ignore_ascii_case(&ext)) {
                        continue;
                    }
                }
                let text = match fs::read_to_string(entry.path()) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let idx = if let Some(re) = &matcher {
                    re.find(&text).map(|m| m.start())
                } else {
                    text.to_lowercase().find(&query.to_lowercase())
                };
                if let Some(i) = idx {
                    let start = i.saturating_sub(80);
                    let end = (i + 220).min(text.len());
                    let snippet = text.get(start..end).unwrap_or("").replace('\n', " ");
                    out.push(json!({"rel_path": rel.to_string_lossy().to_string(), "snippet": snippet.trim()}));
                    if out.len() >= limit {
                        return Ok(ok(
                            json!({"results": out, "truncated": true, "source": "fs"}),
                        ));
                    }
                }
            }
        }
        Ok(ok(
            json!({"results": out, "truncated": false, "source": "fs"}),
        ))
    }
}

#[derive(Clone)]
pub struct StatTool {
    pub root: PathBuf,
}
#[derive(Deserialize, JsonSchema)]
pub struct StatArgs {
    path: String,
}
impl Tool for StatTool {
    const NAME: &'static str = "stat";
    type Args = StatArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<StatArgs>(Self::NAME, "Read metadata for a file or directory.")
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl StatTool {
    fn run(&self, args: StatArgs) -> Result<String, ToolError> {
        let abs = safe_join(&self.root, &args.path)?;
        let meta = fs::metadata(&abs)?;
        Ok(ok(json!({
            "path": args.path,
            "kind": if meta.is_dir() { "dir" } else { "file" },
            "size_bytes": meta.len(),
            "mtime_ms": mtime_ms(&meta),
            "is_markdown": meta.is_file() && utils::is_markdown_path(Path::new(&args.path)),
        })))
    }
}

#[derive(Clone)]
pub struct ReadFileTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct ReadFileArgs {
    path: String,
    offset: Option<usize>,
    length: Option<usize>,
    max_chars: Option<usize>,
}
impl Tool for ReadFileTool {
    const NAME: &'static str = "read_file";
    type Args = ReadFileArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<ReadFileArgs>(
            Self::NAME,
            "Read UTF-8 text from a file with optional offsets and length limits.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        self.ctx.save_before_reading().await;
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl ReadFileTool {
    fn run(&self, args: ReadFileArgs) -> Result<String, ToolError> {
        let abs = safe_join(&self.root, &args.path)?;
        let meta = fs::metadata(&abs)?;
        if meta.len() > MAX_READ_BYTES || !is_utf8_text(&abs) {
            return Ok(err_payload("binary or oversized file blocked"));
        }
        let text = fs::read_to_string(&abs)?;
        let start = text.floor_char_boundary(args.offset.unwrap_or(0));
        let end = args.length.map_or(text.len(), |len| {
            text.floor_char_boundary(start.saturating_add(len))
        });
        let window = &text[start..end];
        let cap = args.max_chars.unwrap_or(MAX_READ_CHARS).min(MAX_READ_CHARS);
        let total = window.chars().count();
        let shown = window
            .char_indices()
            .nth(cap)
            .map_or(window, |(at, _)| &window[..at]);
        let part = start..start + shown.len();
        self.ctx
            .seen
            .read(&abs, mtime_ms(&meta), part.clone(), text.len());
        Ok(ok(
            json!({"path": args.path, "text": shown, "truncated": total > cap, "total_chars": total, "next_offset": (part.end < text.len()).then_some(part.end)}),
        ))
    }
}

#[derive(Clone)]
pub struct ReadFilesBatchTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct ReadFilesBatchArgs {
    paths: Vec<String>,
    max_chars_each: Option<usize>,
}
impl Tool for ReadFilesBatchTool {
    const NAME: &'static str = "read_files_batch";
    type Args = ReadFilesBatchArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<ReadFilesBatchArgs>(
            Self::NAME,
            "Read multiple UTF-8 text files in one call.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        self.ctx.save_before_reading().await;
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl ReadFilesBatchTool {
    fn run(&self, args: ReadFilesBatchArgs) -> Result<String, ToolError> {
        let max_chars = args.max_chars_each.unwrap_or(3000).min(MAX_READ_CHARS);
        let mut results = Vec::new();
        for path in args.paths.into_iter().take(40) {
            let res = ReadFileTool {
                root: self.root.clone(),
                ctx: self.ctx.clone(),
            }
            .run(ReadFileArgs {
                path,
                offset: None,
                length: None,
                max_chars: Some(max_chars),
            })
            .unwrap_or_else(|e| err_payload(&e.to_string()));
            results.push(
                serde_json::from_str::<serde_json::Value>(&res)
                    .unwrap_or_else(|_| json!({"ok": false})),
            );
        }
        Ok(ok(json!({"results": results})))
    }
}

#[derive(Clone)]
pub struct WriteFileTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct WriteFileArgs {
    path: String,
    content: String,
    mode: Option<String>,
}
impl Tool for WriteFileTool {
    const NAME: &'static str = "write_file";
    type Args = WriteFileArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<WriteFileArgs>(Self::NAME, "Create a file, or overwrite one that you have read completely with read_file since it last changed.")
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        if let Err(refusal) = self.ctx.save_before_writing().await {
            return Ok(refusal);
        }
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl WriteFileTool {
    fn run(&self, args: WriteFileArgs) -> Result<String, ToolError> {
        let rel = normalize_rel_path(&args.path)?;
        let abs = safe_join(&self.root, &args.path)?;
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)?;
        }
        let exists = abs.exists();
        let mode = args.mode.unwrap_or_else(|| "overwrite".to_string());
        if exists && mode == "create_only" {
            return Ok(err_payload(ALREADY_EXISTS));
        }
        let known = match exists.then(|| self.ctx.seen.version_to_replace(&abs)) {
            Some(Err(refusal)) => return Ok(err_payload(refusal)),
            Some(Ok(known)) => Some(known),
            None => None,
        };
        let bytes = args.content.as_bytes();
        let written = self.ctx.while_no_note_is_written(|| {
            if utils::is_markdown_path(&abs) {
                let mode = known.map_or(PersistMode::CreateNew, |known| PersistMode::Replace {
                    expected_mtime_ms: Some(known),
                });
                return commit_markdown_tool(&self.root, &self.ctx, &rel, &args.content, mode);
            }
            let space = space_path(&self.root);
            let (mtime, change) = match known {
                Some(known) => (
                    replace_unchanged(&abs, bytes, Some(known))?,
                    SpaceChange::content(space, rel.clone()),
                ),
                None if io_atomic::write_atomic_create_new(&abs, bytes)? => (
                    mtime_ms(&fs::metadata(&abs)?),
                    SpaceChange::create(space, rel.clone()),
                ),
                None => return Err(ToolError(ALREADY_EXISTS.to_string())),
            };
            emit_changed(&self.ctx.core, &self.ctx.window_label, &change);
            Ok(mtime)
        });
        match written {
            Ok(mtime) => self.ctx.seen.written(&abs, mtime, bytes.len()),
            Err(error) if error.0 == ALREADY_EXISTS => return Ok(err_payload(ALREADY_EXISTS)),
            Err(error) if error.0.contains(CONFLICT) => return Ok(err_payload(CHANGED_SINCE_READ)),
            Err(error) => return Err(error),
        }
        Ok(ok(
            json!({"path": args.path, "bytes_written": args.content.len()}),
        ))
    }
}

#[derive(Clone)]
pub struct ApplyPatchTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct ApplyPatchArgs {
    path: String,
    find: String,
    replace: String,
    all: Option<bool>,
}
impl Tool for ApplyPatchTool {
    const NAME: &'static str = "apply_patch";
    type Args = ApplyPatchArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<ApplyPatchArgs>(
            Self::NAME,
            "Apply a simple find/replace patch to a text file.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        if let Err(refusal) = self.ctx.save_before_writing().await {
            return Ok(refusal);
        }
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl ApplyPatchTool {
    fn run(&self, args: ApplyPatchArgs) -> Result<String, ToolError> {
        if args.find.is_empty() {
            return Ok(err_payload("find is required"));
        }
        let abs = safe_join(&self.root, &args.path)?;
        let read_at = mtime_ms(&fs::metadata(&abs)?);
        let text = fs::read_to_string(&abs).map_err(|e| ToolError(e.to_string()))?;
        let updated = if args.all.unwrap_or(false) {
            text.replace(&args.find, &args.replace)
        } else {
            text.replacen(&args.find, &args.replace, 1)
        };
        if updated == text {
            return Ok(err_payload("no matching text for patch"));
        }
        let rel = normalize_rel_path(&args.path)?;
        let content = updated.as_bytes();
        let patched = self.ctx.while_no_note_is_written(|| {
            if utils::is_markdown_path(&abs) {
                let mode = PersistMode::Replace {
                    expected_mtime_ms: Some(read_at),
                };
                return commit_markdown_tool(&self.root, &self.ctx, &rel, &updated, mode);
            }
            let mtime = replace_unchanged(&abs, content, Some(read_at))?;
            let change = SpaceChange::content(space_path(&self.root), rel.clone());
            emit_changed(&self.ctx.core, &self.ctx.window_label, &change);
            Ok(mtime)
        });
        match patched {
            Ok(mtime) => self.ctx.seen.patched(&abs, read_at, mtime, content.len()),
            Err(error) if error.0.contains(CONFLICT) => return Ok(err_payload(CHANGED_SINCE_READ)),
            Err(error) => return Err(error),
        }
        Ok(ok(json!({"path": args.path, "patched": true})))
    }
}

#[derive(Clone)]
pub struct MoveTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct MoveArgs {
    src: String,
    dest: String,
    confirm_token: Option<String>,
}
impl Tool for MoveTool {
    const NAME: &'static str = "move";
    type Args = MoveArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<MoveArgs>(
            Self::NAME,
            "Move or rename a path within the space. Overwrites require confirmation.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        if let Err(refusal) = self.ctx.save_before_writing().await {
            return Ok(refusal);
        }
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl MoveTool {
    fn run(&self, args: MoveArgs) -> Result<String, ToolError> {
        let src = safe_join_below(&self.root, &args.src)?;
        let dest = safe_join_below(&self.root, &args.dest)?;
        let overwrites = dest.exists() && !is_same_file(&src, &dest);
        if overwrites && args.confirm_token.as_deref() != Some(CONFIRM_TOKEN) {
            return Ok(json!({"ok": false, "requires_confirmation": true, "preview": {"src": args.src, "dest": args.dest, "action": "overwrite_move"}}).to_string());
        }
        fs::symlink_metadata(&src)?;
        if dest != src && dest.starts_with(&src) || overwrites && src.starts_with(&dest) {
            return Ok(err_payload("a folder cannot be moved into or over itself"));
        }
        let from = normalize_rel_path(&args.src)?;
        let to = normalize_rel_path(&args.dest)?;
        self.ctx.while_no_note_is_written(|| {
            if overwrites {
                self.ctx.move_to_trash(&self.root, &to, &dest)?;
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&src, &dest)?;
            reindex_after_rename(
                &self.root,
                &from,
                &to,
                &dest,
                dest.is_dir(),
                &self.ctx.recent,
            );
            Ok(())
        })?;
        emit_changed(
            &self.ctx.core,
            &self.ctx.window_label,
            &SpaceChange::rename(space_path(&self.root), from, to, dest.is_dir()),
        );
        Ok(ok(json!({"src": args.src, "dest": args.dest})))
    }
}

#[derive(Clone)]
pub struct MkdirTool {
    pub root: PathBuf,
}
#[derive(Deserialize, JsonSchema)]
pub struct MkdirArgs {
    path: String,
    parents: Option<bool>,
}
impl Tool for MkdirTool {
    const NAME: &'static str = "mkdir";
    type Args = MkdirArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<MkdirArgs>(Self::NAME, "Create a directory path.")
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl MkdirTool {
    fn run(&self, args: MkdirArgs) -> Result<String, ToolError> {
        let abs = safe_join(&self.root, &args.path)?;
        if args.parents.unwrap_or(true) {
            fs::create_dir_all(&abs)?;
        } else {
            fs::create_dir(&abs)?;
        }
        Ok(ok(json!({"path": args.path})))
    }
}

#[derive(Clone)]
pub struct DeleteTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}
#[derive(Deserialize, JsonSchema)]
pub struct DeleteArgs {
    path: String,
    recursive: Option<bool>,
    confirm_token: Option<String>,
}
impl Tool for DeleteTool {
    const NAME: &'static str = "delete";
    type Args = DeleteArgs;
    type Output = String;
    type Error = ToolError;
    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<DeleteArgs>(
            Self::NAME,
            "Delete a file or directory. Recursive deletes require confirmation token.",
        )
    }
    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        if let Err(refusal) = self.ctx.save_before_writing().await {
            return Ok(refusal);
        }
        let tool = self.clone();
        in_background(move || tool.run(args)).await
    }
}
impl DeleteTool {
    fn run(&self, args: DeleteArgs) -> Result<String, ToolError> {
        let abs = safe_join_below(&self.root, &args.path)?;
        let recursive = args.recursive.unwrap_or(false);
        if (recursive || abs.is_dir()) && args.confirm_token.as_deref() != Some(CONFIRM_TOKEN) {
            return Ok(json!({"ok": false, "requires_confirmation": true, "preview": {"path": args.path, "recursive": recursive, "action": "delete"}}).to_string());
        }
        if fs::symlink_metadata(&abs).is_err() {
            return Ok(err_payload("path not found"));
        }
        if !recursive && abs.is_dir() && fs::read_dir(&abs)?.next().is_some() {
            return Ok(err_payload("the directory is not empty"));
        }
        let rel = normalize_rel_path(&args.path)?;
        self.ctx
            .while_no_note_is_written(|| self.ctx.move_to_trash(&self.root, &rel, &abs))?;
        Ok(ok(json!({"path": args.path, "deleted": true})))
    }
}

#[derive(Clone)]
pub struct CreateCanvasTool {
    pub root: PathBuf,
    ctx: SpaceWriteCtx,
}

#[derive(Deserialize, JsonSchema)]
pub struct CanvasNodeArgs {
    id: String,
    label: String,
    #[serde(rename = "notePath")]
    note_path: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct CanvasEdgeArgs {
    from: String,
    to: String,
    label: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct CreateCanvasArgs {
    path: String,
    nodes: Vec<CanvasNodeArgs>,
    edges: Vec<CanvasEdgeArgs>,
    overwrite: bool,
}

fn grid_position(index: usize) -> (f64, f64) {
    let column = (index % 3) as f64;
    let row = (index / 3) as f64;
    (80.0 + column * 420.0, 80.0 + row * 252.0)
}

impl Tool for CreateCanvasTool {
    const NAME: &'static str = "create_canvas";
    type Args = CreateCanvasArgs;
    type Output = String;
    type Error = ToolError;

    async fn definition(&self, _prompt: String) -> ToolDefinition {
        tool_definition::<CreateCanvasArgs>(
            Self::NAME,
            "Create a .excalidraw mind-map canvas. Each node is a 280x112 card at its x/y top-left corner; give every node x and y, or none of them for a grid layout. Set notePath to a space-relative Markdown path to create an openable note card; use null for a plain card. Edges connect node ids.",
        )
    }

    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let root = self.root.clone();
        let ctx = self.ctx.clone();
        if let Err(refusal) = ctx.save_before_writing().await {
            return Ok(refusal);
        }
        in_background(move || {
            let mut args = args;
            let rel = normalize_rel_path(&args.path)?;
            if !rel.to_ascii_lowercase().ends_with(".excalidraw") {
                return Ok(err_payload("canvas path must end in .excalidraw"));
            }
            if args.nodes.len() > 100 || args.edges.len() > 200 {
                return Ok(err_payload("canvas is limited to 100 nodes and 200 edges"));
            }
            let placed = args.nodes.iter().filter(|node| node.x.is_some()).count();
            let has_y = args.nodes.iter().filter(|node| node.y.is_some()).count();
            if placed != has_y || (placed != 0 && placed != args.nodes.len()) {
                return Ok(err_payload(
                    "set x and y on every node, or on none for automatic layout",
                ));
            }
            let mut node_ids = HashSet::new();
            for node in &mut args.nodes {
                if node.id.trim().is_empty() || node.label.trim().is_empty() {
                    return Ok(err_payload("every node requires a non-empty id and label"));
                }
                if node.id.len() > 120 || node.label.chars().count() > 240 {
                    return Ok(err_payload("node id or label is too long"));
                }
                if !node_ids.insert(node.id.clone()) {
                    return Ok(err_payload("node ids must be unique"));
                }
                if let Some(note_path) = &mut node.note_path {
                    let normalized = normalize_rel_path(note_path)?;
                    if !utils::is_markdown_path(Path::new(&normalized)) {
                        return Ok(err_payload("notePath must point to a Markdown file"));
                    }
                    *note_path = normalized;
                }
            }
            for edge in &args.edges {
                if !node_ids.contains(&edge.from) || !node_ids.contains(&edge.to) {
                    return Ok(err_payload("every edge endpoint must match a node id"));
                }
            }

            let abs = safe_join(&root, &rel)?;
            let existed = abs.exists();
            if existed && !args.overwrite {
                return Ok(err_payload(ALREADY_EXISTS));
            }
            let known = match existed.then(|| ctx.seen.version_to_replace(&abs)) {
                Some(Err(refusal)) => return Ok(err_payload(refusal)),
                Some(Ok(known)) => Some(known),
                None => None,
            };
            if let Some(parent) = abs.parent() {
                fs::create_dir_all(parent)?;
            }
            let nodes = args
                .nodes
                .into_iter()
                .enumerate()
                .map(|(index, node)| {
                    let (x, y) = node.x.zip(node.y).unwrap_or_else(|| grid_position(index));
                    json!({
                        "id": node.id,
                        "label": node.label,
                        "notePath": node.note_path,
                        "x": x,
                        "y": y,
                    })
                })
                .collect::<Vec<_>>();
            let edges = args
                .edges
                .into_iter()
                .map(|edge| {
                    json!({
                        "from": edge.from,
                        "to": edge.to,
                        "label": edge.label,
                    })
                })
                .collect::<Vec<_>>();
            let node_count = nodes.len();
            let edge_count = edges.len();
            let document = json!({
                "type": "excalidraw",
                "version": 2,
                "source": "glyph-agent",
                "elements": [],
                "appState": {},
                "files": {},
                "glyphCanvas": { "version": 1, "nodes": nodes, "edges": edges },
            });
            let bytes = serde_json::to_vec_pretty(&document)
                .map_err(|error| ToolError(error.to_string()))?;
            match replace_unchanged(&abs, &bytes, known) {
                Ok(mtime) => ctx.seen.written(&abs, mtime, bytes.len()),
                Err(error) if error.contains(CONFLICT) => {
                    return Ok(err_payload(CHANGED_SINCE_READ));
                }
                Err(error) => return Err(ToolError(error)),
            }
            mark_recent_local_change(&ctx.recent, &rel);
            let change = if existed {
                SpaceChange::content(space_path(&root), rel.clone())
            } else {
                SpaceChange::create(space_path(&root), rel.clone())
            };
            emit_changed(&ctx.core, &ctx.window_label, &change);
            Ok(ok(json!({
                "path": rel,
                "nodes_created": node_count,
                "edges_created": edge_count,
            })))
        })
        .await
    }
}

#[derive(Clone)]
pub struct ToolBundle {
    pub list_dir: ListDirTool,
    pub search: SearchTool,
    pub stat: StatTool,
    pub read_file: ReadFileTool,
    pub read_files_batch: ReadFilesBatchTool,
    pub write_file: WriteFileTool,
    pub apply_patch: ApplyPatchTool,
    pub move_path: MoveTool,
    pub mkdir: MkdirTool,
    pub delete: DeleteTool,
    pub create_canvas: CreateCanvasTool,
}

impl ToolBundle {
    pub fn new(
        root: PathBuf,
        core: Core,
        window_label: String,
        recent: RecentLocalChanges,
    ) -> Self {
        let ctx = SpaceWriteCtx {
            core,
            window_label,
            recent,
            seen: SeenFiles::default(),
        };
        Self {
            list_dir: ListDirTool { root: root.clone() },
            search: SearchTool { root: root.clone() },
            stat: StatTool { root: root.clone() },
            read_file: ReadFileTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            read_files_batch: ReadFilesBatchTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            write_file: WriteFileTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            apply_patch: ApplyPatchTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            move_path: MoveTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            mkdir: MkdirTool { root: root.clone() },
            create_canvas: CreateCanvasTool {
                root: root.clone(),
                ctx: ctx.clone(),
            },
            delete: DeleteTool { root, ctx },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    struct Space {
        core: TestCore,
        root: PathBuf,
        tools: ToolBundle,
    }

    impl Space {
        fn with(files: &[(&str, &str)]) -> Self {
            let core = TestCore::new();
            let root = core.open_space("main");
            for (path, text) in files {
                fs::write(root.join(path), text).unwrap();
            }
            let recent = core.space().recent_local_changes_for_window("main");
            let tools = ToolBundle::new(root.clone(), core.clone(), "main".into(), recent);
            Self { core, root, tools }
        }

        fn call<T: Tool>(&self, tool: &T, args: serde_json::Value) -> Result<String, String> {
            let args = serde_json::from_value(args).unwrap_or_else(|_| panic!("valid arguments"));
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let called = runtime.block_on(tool.call(args));
            called
                .map(|output| serde_json::to_value(output).unwrap().to_string())
                .map_err(|error| error.to_string())
        }

        fn text(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.root.join(path)).ok()
        }
    }

    fn take_from_trash(name: &str) -> Option<String> {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let trashed = home.join(".Trash").join(name);
        let text = fs::read_to_string(&trashed).ok()?;
        fs::remove_file(trashed).unwrap();
        Some(text)
    }

    #[test]
    fn deleted_and_replaced_notes_go_to_the_trash() {
        let id = uuid::Uuid::new_v4();
        let [gone, replaced] = ["gone", "replaced"].map(|name| format!("{name}-{id}.md"));
        let space = Space::with(&[(&gone, "one"), (&replaced, "two"), ("new.md", "three")]);
        space
            .call(&space.tools.delete, json!({"path": gone}))
            .unwrap();
        assert_eq!(space.text(&gone), None);
        assert_eq!(take_from_trash(&gone).as_deref(), Some("one"));
        let args = json!({"src": "new.md", "dest": replaced, "confirm_token": CONFIRM_TOKEN});
        space.call(&space.tools.move_path, args).unwrap();
        assert_eq!(space.text(&replaced).as_deref(), Some("three"));
        assert_eq!(take_from_trash(&replaced).as_deref(), Some("two"));
        let args = json!({"src": replaced, "dest": replaced, "confirm_token": CONFIRM_TOKEN});
        space.call(&space.tools.move_path, args).unwrap();
        assert_eq!(space.text(&replaced).as_deref(), Some("three"));
    }

    #[test]
    fn a_missing_file_moved_over_a_note_leaves_the_note() {
        let space = Space::with(&[("a.md", "one")]);
        let args = json!({"src": "none.md", "dest": "a.md", "confirm_token": CONFIRM_TOKEN});
        assert!(space.call(&space.tools.move_path, args).is_err());
        assert_eq!(space.text("a.md").as_deref(), Some("one"));
    }

    #[test]
    fn a_patch_needs_text_to_find() {
        let space = Space::with(&[("a.md", "one")]);
        let args = json!({"path": "a.md", "find": "", "replace": "-", "all": true});
        space.call(&space.tools.apply_patch, args).unwrap();
        assert_eq!(space.text("a.md").as_deref(), Some("one"));
    }

    #[test]
    fn a_file_is_only_overwritten_as_the_assistant_last_read_it() {
        let long = "word ".repeat(MAX_READ_CHARS / 4);
        let space = Space::with(&[("a.md", "one"), ("b.txt", "one"), ("long.md", &long)]);
        let write = |path: &str| {
            let args = json!({"path": path, "content": "mine"});
            space.call(&space.tools.write_file, args).unwrap()
        };
        let read = |path: &str, offset: usize| {
            let args = json!({"path": path, "offset": offset});
            space.call(&space.tools.read_file, args).unwrap();
        };
        for path in ["a.md", "b.txt"] {
            assert!(write(path).contains("read_file"));
            assert_eq!(space.text(path).as_deref(), Some("one"));
            read(path, 0);
            std::thread::sleep(std::time::Duration::from_millis(5));
            fs::write(space.root.join(path), "theirs").unwrap();
            assert!(write(path).contains("changed"));
            assert_eq!(space.text(path).as_deref(), Some("theirs"));
            read(path, 0);
            for _ in 0..2 {
                write(path);
                assert_eq!(space.text(path).as_deref(), Some("mine"));
            }
        }
        read("long.md", 0);
        assert!(write("long.md").contains("part"));
        read("long.md", MAX_READ_CHARS);
        write("long.md");
        assert_eq!(space.text("long.md").as_deref(), Some("mine"));
    }

    #[test]
    fn a_canvas_is_only_overwritten_after_it_was_read() {
        let space = Space::with(&[("a.excalidraw", "{}")]);
        let draw = || {
            let args = json!({"path": "a.excalidraw", "nodes": [], "edges": [], "overwrite": true});
            space.call(&space.tools.create_canvas, args).unwrap();
        };
        draw();
        assert_eq!(space.text("a.excalidraw").as_deref(), Some("{}"));
        let args = json!({"path": "a.excalidraw"});
        space.call(&space.tools.read_file, args).unwrap();
        draw();
        assert_ne!(space.text("a.excalidraw").as_deref(), Some("{}"));
    }

    #[test]
    fn unsaved_text_is_saved_before_a_file_is_written() {
        let space = Space::with(&[("a.md", "one")]);
        let args = json!({"path": "a.md"});
        space.call(&space.tools.read_file, args).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let mut requests = space.core.save_requests();
        let file = space.root.join("a.md");
        let editor = std::thread::spawn(move || {
            use futures_util::StreamExt as _;
            let runtime = tokio::runtime::Runtime::new().unwrap();
            for saved in [Ok(()), Err("the disk is full".to_string())] {
                let reply = runtime.block_on(requests.next()).unwrap();
                fs::write(&file, "typed").unwrap();
                reply.send(saved).unwrap();
            }
        });
        let write = || {
            let args = json!({"path": "a.md", "content": "mine"});
            space.call(&space.tools.write_file, args).unwrap()
        };
        assert!(write().contains("changed"));
        assert!(write().contains("the disk is full"));
        assert_eq!(space.text("a.md").as_deref(), Some("typed"));
        editor.join().unwrap();
    }

    #[test]
    fn file_work_never_holds_up_the_async_threads() {
        let space = Space::with(&[]);
        let mutex = space.core.space().note_mutation_mutex();
        let (locked, is_locked) = std::sync::mpsc::channel();
        let writer = std::thread::spawn(move || {
            let _guard = mutex.lock().unwrap();
            locked.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(400));
        });
        is_locked.recv().unwrap();
        let begun = std::time::Instant::now();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let args = serde_json::from_value(json!({"path": "a.md", "content": "mine"}));
        let args = args.unwrap_or_else(|_| panic!("valid arguments"));
        let limit = std::time::Duration::from_millis(50);
        let waited = runtime.block_on(async {
            tokio::time::timeout(limit, space.tools.write_file.call(args)).await
        });
        assert!(waited.is_err());
        assert!(begun.elapsed() < std::time::Duration::from_millis(300));
        writer.join().unwrap();
    }

    #[test]
    fn links_never_lead_out_of_the_space() {
        let space = Space::with(&[]);
        let outside = space.core.dir.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.md"), "secret").unwrap();
        std::os::unix::fs::symlink(&outside, space.root.join("folder")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.md"), space.root.join("b.md")).unwrap();
        for path in ["folder/secret.md", "b.md"] {
            let read = space.call(&space.tools.read_file, json!({"path": path}));
            assert!(read.is_err(), "{path} was read");
            let args = json!({"path": path, "content": "mine"});
            assert!(space.call(&space.tools.write_file, args).is_err());
        }
        let args = json!({"path": "folder/new/a.md", "content": "mine"});
        assert!(space.call(&space.tools.write_file, args).is_err());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
        let args = json!({"path": "made/new.md", "content": "mine"});
        space.call(&space.tools.write_file, args).unwrap();
        assert_eq!(space.text("made/new.md").as_deref(), Some("mine"));
        let kept = fs::read_to_string(outside.join("secret.md")).unwrap();
        assert_eq!(kept, "secret");
    }

    #[test]
    fn the_space_itself_is_never_deleted_or_moved() {
        let space = Space::with(&[("a.md", "one")]);
        for path in ["", ".", "./"] {
            let args = json!({"path": path, "recursive": true, "confirm_token": CONFIRM_TOKEN});
            assert!(space.call(&space.tools.delete, args).is_err());
            let args = json!({"src": path, "dest": "b", "confirm_token": CONFIRM_TOKEN});
            assert!(space.call(&space.tools.move_path, args).is_err());
        }
        assert_eq!(space.text("a.md").as_deref(), Some("one"));
    }
}
