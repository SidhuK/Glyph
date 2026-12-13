use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{State, WebviewWindow};

use crate::{paths, space::SpaceState, utils};

use super::link_rewrite::percent_decode_utf8;

const LINK_CATALOG_TTL: Duration = Duration::from_secs(2);
const LINK_CATALOG_LIMIT: usize = 100_000;

#[derive(Clone)]
pub(crate) struct FileEntry {
    pub(crate) rel_path: String,
    pub(crate) is_markdown: bool,
}

pub(crate) struct IndexedSuggestEntry {
    rel_path: String,
    is_markdown: bool,
    is_pdf: bool,
    is_image: bool,
    title: String,
    title_norm: String,
    path_norm: String,
    stripped_norm: String,
}

pub(crate) struct LinkCatalog {
    created_at: Instant,
    suggest_entries: Vec<IndexedSuggestEntry>,
    all_by_path_lower: HashMap<String, String>,
    standard_by_path_lower: HashMap<String, String>,
    standard_by_basename_lower: HashMap<String, Option<String>>,
    md_by_rel_no_ext_lower: HashMap<String, String>,
    md_by_title_lower: HashMap<String, String>,
    image_by_path_lower: HashMap<String, String>,
    image_by_basename_lower: HashMap<String, Option<String>>,
    image_by_stem_lower: HashMap<String, Option<String>>,
}

impl LinkCatalog {
    pub(crate) fn from_entries(entries: Vec<FileEntry>) -> Self {
        let cap = entries.len();
        let mut suggest_entries = Vec::with_capacity(cap);
        let mut all_by_path_lower = HashMap::with_capacity(cap);
        let mut standard_by_path_lower = HashMap::with_capacity(cap);
        let mut standard_by_basename_lower: HashMap<String, Option<String>> =
            HashMap::with_capacity(cap);
        let mut md_by_rel_no_ext_lower = HashMap::with_capacity(cap);
        let mut md_by_title_lower = HashMap::with_capacity(cap);
        let mut image_by_path_lower = HashMap::new();
        let mut image_by_basename_lower: HashMap<String, Option<String>> = HashMap::new();
        let mut image_by_stem_lower: HashMap<String, Option<String>> = HashMap::new();

        for entry in entries {
            let norm_path_lower = normalize_path(&entry.rel_path).to_lowercase();
            all_by_path_lower
                .entry(norm_path_lower.clone())
                .or_insert_with(|| entry.rel_path.clone());

            let is_pdf = is_pdf_rel_path(&entry.rel_path);
            let is_image = is_image_rel_path(&entry.rel_path);
            let is_standard = entry.is_markdown || is_pdf || is_image;

            if is_standard {
                standard_by_path_lower
                    .entry(norm_path_lower.clone())
                    .or_insert_with(|| entry.rel_path.clone());
                let base_lower = basename(&entry.rel_path).to_lowercase();
                standard_by_basename_lower
                    .entry(base_lower)
                    .and_modify(|slot| *slot = None)
                    .or_insert_with(|| Some(entry.rel_path.clone()));
            }

            let title = title_from_rel(&entry.rel_path);
            let title_norm = normalize(&title);
            let path_norm = normalize(&entry.rel_path);
            let stripped_norm = if path_norm.ends_with(".md") {
                path_norm[..path_norm.len().saturating_sub(3)].to_string()
            } else {
                path_norm.clone()
            };

            if entry.is_markdown {
                let rel_no_ext = normalize(entry.rel_path.trim_end_matches(".md"));
                md_by_rel_no_ext_lower
                    .entry(rel_no_ext)
                    .or_insert_with(|| entry.rel_path.clone());
                md_by_title_lower
                    .entry(title_norm.clone())
                    .or_insert_with(|| entry.rel_path.clone());
            }

            if is_image {
                image_by_path_lower
                    .entry(norm_path_lower)
                    .or_insert_with(|| entry.rel_path.clone());
                let base_lower = basename(&entry.rel_path).to_lowercase();
                image_by_basename_lower
                    .entry(base_lower)
                    .and_modify(|slot| *slot = None)
                    .or_insert_with(|| Some(entry.rel_path.clone()));
                let stem_lower = basename_without_extension(&entry.rel_path).to_lowercase();
                image_by_stem_lower
                    .entry(stem_lower)
                    .and_modify(|slot| *slot = None)
                    .or_insert_with(|| Some(entry.rel_path.clone()));
            }

            suggest_entries.push(IndexedSuggestEntry {
                rel_path: entry.rel_path,
                is_markdown: entry.is_markdown,
                is_pdf,
                is_image,
                title,
                title_norm,
                path_norm,
                stripped_norm,
            });
        }

        Self {
            created_at: Instant::now(),
            suggest_entries,
            all_by_path_lower,
            standard_by_path_lower,
            standard_by_basename_lower,
            md_by_rel_no_ext_lower,
            md_by_title_lower,
            image_by_path_lower,
            image_by_basename_lower,
            image_by_stem_lower,
        }
    }

    pub(crate) fn resolve_standard_wikilink(&self, target: &str) -> Option<String> {
        let raw = target
            .split('#')
            .next()
            .unwrap_or("")
            .split('|')
            .next()
            .unwrap_or("")
            .trim()
            .replace('\\', "/");
        if raw.is_empty() {
            return None;
        }

        let pre_normalized = raw.trim_start_matches("./");
        let is_explicit_path = pre_normalized.starts_with('/') || pre_normalized.contains('/');
        let normalized = normalize_segments(pre_normalized)?;
        if normalized.is_empty() {
            return None;
        }

        if is_explicit_path {
            let path_query = normalized.trim_start_matches('/').to_lowercase();
            if let Some(hit) = self.standard_by_path_lower.get(&path_query) {
                return Some(hit.clone());
            }
            if !utils::has_explicit_file_extension(&path_query) {
                let markdown_query = format!("{path_query}.md");
                return self.standard_by_path_lower.get(&markdown_query).cloned();
            }
            return None;
        }

        let file_name_query = normalized.trim_start_matches('/');
        if utils::has_explicit_file_extension(file_name_query) {
            return self
                .standard_by_basename_lower
                .get(&file_name_query.to_lowercase())
                .and_then(|v| v.clone());
        }

        let lowered = normalize(file_name_query);
        if let Some(hit) = self.md_by_rel_no_ext_lower.get(&lowered) {
            return Some(hit.clone());
        }
        if let Some(hit) = self.md_by_title_lower.get(&lowered) {
            return Some(hit.clone());
        }
        let suffix = format!("/{lowered}");
        self.suggest_entries
            .iter()
            .find(|entry| entry.is_markdown && entry.stripped_norm.ends_with(&suffix))
            .map(|entry| entry.rel_path.clone())
    }

    pub(crate) fn resolve_image_wikilink(&self, target: &str) -> Option<String> {
        let encoded_raw = target
            .split('#')
            .next()
            .unwrap_or("")
            .split('|')
            .next()
            .unwrap_or("")
            .trim()
            .replace('\\', "/");
        let raw = percent_decode_utf8(&encoded_raw).unwrap_or(encoded_raw);
        if raw.is_empty() {
            return None;
        }

        let pre_normalized = raw.trim_start_matches("./");
        let is_explicit_path = pre_normalized.starts_with('/') || pre_normalized.contains('/');
        let normalized = normalize_segments(pre_normalized)?;
        if normalized.is_empty() {
            return None;
        }

        if is_explicit_path {
            let path_query = normalized.trim_start_matches('/').to_lowercase();
            return self.image_by_path_lower.get(&path_query).cloned();
        }

        let file_name_query = normalized.trim_start_matches('/');
        let key = file_name_query.to_lowercase();
        if let Some(slot) = self.image_by_basename_lower.get(&key) {
            return slot.clone();
        }

        if utils::has_explicit_file_extension(file_name_query) {
            return None;
        }

        self.image_by_stem_lower
            .get(&key)
            .and_then(|slot| slot.clone())
    }

    pub(crate) fn resolve_markdown_link(&self, source_path: &str, href: &str) -> Option<String> {
        let encoded_raw = href
            .split('#')
            .next()
            .unwrap_or("")
            .trim()
            .replace('\\', "/");
        let raw = percent_decode_utf8(&encoded_raw).unwrap_or(encoded_raw);
        if raw.is_empty() || raw.starts_with("http://") || raw.starts_with("https://") {
            return None;
        }
        let source_dir = parent_dir(source_path);
        let normalized_raw = raw.trim_start_matches("./");
        let mut candidates = Vec::<String>::new();
        if raw.starts_with('/') {
            candidates.push(normalize_segments(&raw)?);
        } else {
            if let Some(candidate) = normalize_segments(&format!("{source_dir}/{normalized_raw}")) {
                candidates.push(candidate);
            }
            if let Some(candidate) = normalize_segments(normalized_raw) {
                candidates.push(candidate);
            }
            if candidates.is_empty() {
                return None;
            }
        }
        let mut expanded = candidates.clone();
        for candidate in &candidates {
            if !candidate.to_lowercase().ends_with(".md") {
                expanded.push(format!("{candidate}.md"));
            }
        }
        for candidate in expanded {
            let key = candidate.trim_matches('/').to_lowercase();
            if let Some(hit) = self.all_by_path_lower.get(&key) {
                return Some(hit.clone());
            }
        }
        None
    }
}

fn link_catalog_cache() -> &'static Mutex<HashMap<PathBuf, Arc<LinkCatalog>>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<LinkCatalog>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn invalidate_link_catalog(root: &Path) {
    let mut cache = link_catalog_cache()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    cache.remove(root);
}

const MAX_CACHED_LINK_CATALOGS: usize = 4;

pub(crate) fn cached_link_catalog(root: &Path) -> Result<Arc<LinkCatalog>, String> {
    {
        let cache = link_catalog_cache()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Some(existing) = cache.get(root) {
            if existing.created_at.elapsed() < LINK_CATALOG_TTL {
                return Ok(Arc::clone(existing));
            }
        }
    }
    let entries = list_files(root, false, LINK_CATALOG_LIMIT)?;
    let catalog = Arc::new(LinkCatalog::from_entries(entries));
    let mut cache = link_catalog_cache()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    cache.retain(|_, existing| existing.created_at.elapsed() < LINK_CATALOG_TTL);
    if !cache.contains_key(root) && cache.len() >= MAX_CACHED_LINK_CATALOGS {
        if let Some(oldest_key) = cache
            .iter()
            .min_by_key(|(_, existing)| existing.created_at)
            .map(|(key, _)| key.clone())
        {
            cache.remove(&oldest_key);
        }
    }
    cache.insert(root.to_path_buf(), Arc::clone(&catalog));
    Ok(catalog)
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LinkSuggestionItem {
    pub path: String,
    pub title: String,
    pub insert_text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinkSuggestRequest {
    pub query: String,
    pub source_path: Option<String>,
    pub markdown_only: Option<bool>,
    pub include_pdf: Option<bool>,
    pub include_images: Option<bool>,
    pub strip_markdown_ext: Option<bool>,
    pub relative_to_source: Option<bool>,
    pub limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSourceRequest {
    pub href: String,
    pub wiki_embed: bool,
}

fn normalize(input: &str) -> String {
    input.to_lowercase().trim().replace('\\', "/")
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_matches('/').to_string()
}

fn should_hide(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("node_modules")
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

fn basename_without_extension(path: &str) -> String {
    let name = basename(path);
    match name.rsplit_once('.') {
        Some((stem, _)) => stem.to_string(),
        None => name,
    }
}

fn title_from_rel(path: &str) -> String {
    basename(path)
        .trim_end_matches(".md")
        .trim_end_matches(".MD")
        .to_string()
}

fn normalize_segments(path: &str) -> Option<String> {
    let mut stack: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            stack.pop()?;
            continue;
        }
        stack.push(part);
    }
    Some(stack.join("/"))
}

fn parent_dir(path: &str) -> String {
    let p = normalize_path(path);
    match p.rsplit_once('/') {
        Some((left, _)) => left.to_string(),
        None => String::new(),
    }
}

fn relative_path(from_dir: &str, to_path: &str) -> String {
    let from: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let to: Vec<&str> = to_path.split('/').filter(|s| !s.is_empty()).collect();
    let mut i = 0;
    while i < from.len() && i < to.len() && from[i] == to[i] {
        i += 1;
    }
    let mut out: Vec<String> = vec!["..".to_string(); from.len().saturating_sub(i)];
    out.extend(to[i..].iter().map(|s| s.to_string()));
    if out.is_empty() {
        ".".to_string()
    } else {
        out.join("/")
    }
}

pub(crate) fn list_files(root: &Path, markdown_only: bool, limit: usize) -> Result<Vec<FileEntry>, String> {
    let mut out: Vec<FileEntry> = Vec::new();
    let mut stack: Vec<PathBuf> = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        let abs = paths::join_under(root, &rel_dir)?;
        let entries = match std::fs::read_dir(abs) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if should_hide(&name) {
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let child_rel = rel_dir.join(&name);
            if file_type.is_dir() {
                stack.push(child_rel);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let rel = utils::to_slash(&child_rel);
            let md = utils::is_markdown_path(Path::new(&rel));
            if markdown_only && !md {
                continue;
            }
            out.push(FileEntry {
                rel_path: rel,
                is_markdown: md,
            });
            if out.len() >= limit {
                break;
            }
        }
        if out.len() >= limit {
            break;
        }
    }
    out.sort_by_cached_key(|e| e.rel_path.to_lowercase());
    Ok(out)
}

fn is_image_rel_path(path: &str) -> bool {
    utils::is_image_path(path)
}

fn is_pdf_rel_path(path: &str) -> bool {
    utils::is_pdf_path(path)
}

#[cfg(test)]
fn resolve_image_wikilink_target(entries: &[FileEntry], target: &str) -> Option<String> {
    LinkCatalog::from_entries(entries.to_vec()).resolve_image_wikilink(target)
}

#[cfg(test)]
fn resolve_standard_wikilink_target(entries: &[FileEntry], target: &str) -> Option<String> {
    LinkCatalog::from_entries(entries.to_vec()).resolve_standard_wikilink(target)
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WikiEmbedDocument {
    Ready {
        target: String,
        path: String,
        text: String,
    },
    Missing {
        target: String,
    },
    Error {
        target: String,
        message: String,
    },
}

fn read_embed_text(root: &Path, path: &str) -> Result<String, String> {
    let rel = Path::new(path);
    super::helpers::deny_hidden_rel_path(rel)?;
    std::fs::read_to_string(paths::join_under(root, rel)?).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn space_read_wiki_embeds_batch(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    targets: Vec<String>,
) -> Result<Vec<WikiEmbedDocument>, String> {
    let root = state.root_for_window(&window)?;
    let read_root = root.clone();
    let documents = tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&read_root)?;
        let documents = targets
            .into_iter()
            .map(|target| {
                let Some(path) = catalog
                    .resolve_standard_wikilink(&target)
                    .filter(|path| utils::is_markdown_path(Path::new(path)))
                else {
                    return WikiEmbedDocument::Missing { target };
                };
                match read_embed_text(&read_root, &path) {
                    Ok(text) => WikiEmbedDocument::Ready { target, path, text },
                    Err(message) => WikiEmbedDocument::Error { target, message },
                }
            })
            .collect::<Vec<_>>();
        Ok::<_, String>(documents)
    })
    .await
    .map_err(|error| error.to_string())??;
    if state.root_for_window(&window)? != root {
        return Err("The active space changed while loading embeds.".to_string());
    }
    Ok(documents)
}

#[tauri::command]
pub async fn space_missing_wikilinks_batch(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    targets: Vec<String>,
) -> Result<Vec<String>, String> {
    let root = state.root_for_window(&window)?;
    let read_root = root.clone();
    let missing = tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&read_root)?;
        Ok::<_, String>(
            targets
                .into_iter()
                .filter(|target| catalog.resolve_standard_wikilink(target).is_none())
                .collect::<Vec<_>>(),
        )
    })
    .await
    .map_err(|error| error.to_string())??;
    if state.root_for_window(&window)? != root {
        return Err("The active space changed while resolving links.".to_string());
    }
    Ok(missing)
}

#[tauri::command]
pub async fn space_resolve_wikilink(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    target: String,
) -> Result<Option<String>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&root)?;
        Ok(catalog.resolve_standard_wikilink(&target))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn space_resolve_image_wikilink(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    target: String,
) -> Result<Option<String>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&root)?;
        Ok(catalog.resolve_image_wikilink(&target))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn space_resolve_markdown_link(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    href: String,
    source_path: String,
) -> Result<Option<String>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&root)?;
        Ok(catalog.resolve_markdown_link(&source_path, &href))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn space_resolve_image_sources_batch(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    expected_space_path: String,
    source_path: String,
    sources: Vec<ImageSourceRequest>,
) -> Result<Vec<Option<String>>, String> {
    let root = state.root_for_window(&window)?;
    if root != Path::new(&expected_space_path) {
        return Err("The active space changed during document export.".to_string());
    }
    let resolved = tauri::async_runtime::spawn_blocking(move || {
        let catalog = cached_link_catalog(&root)?;
        Ok::<Vec<Option<String>>, String>(
            sources
                .iter()
                .map(|source| {
                    if source.wiki_embed {
                        catalog.resolve_image_wikilink(&source.href)
                    } else {
                        catalog.resolve_markdown_link(&source_path, &source.href)
                    }
                })
                .collect(),
        )
    })
    .await
    .map_err(|error| error.to_string())??;
    if state.root_for_window(&window)? != Path::new(&expected_space_path) {
        return Err("The active space changed during document export.".to_string());
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::{resolve_image_wikilink_target, resolve_standard_wikilink_target, FileEntry};

    fn entry(path: &str) -> FileEntry {
        FileEntry {
            rel_path: path.to_string(),
            is_markdown: path.to_ascii_lowercase().ends_with(".md"),
        }
    }

    #[test]
    fn image_wikilink_resolves_root_relative_path() {
        let entries = vec![entry("images/cover.png"), entry("docs/note.md")];
        let resolved = resolve_image_wikilink_target(&entries, "/images/cover.png");
        assert_eq!(resolved, Some("images/cover.png".to_string()));
    }

    #[test]
    fn image_wikilink_resolves_nested_path_from_space_root() {
        let entries = vec![
            entry("assets/logo.png"),
            entry("docs/assets/logo.png"),
            entry("docs/note.md"),
        ];
        let resolved = resolve_image_wikilink_target(&entries, "assets/logo.png");
        assert_eq!(resolved, Some("assets/logo.png".to_string()));
    }

    #[test]
    fn image_wikilink_resolves_unique_filename() {
        let entries = vec![entry("images/hero.webp"), entry("docs/note.md")];
        let resolved = resolve_image_wikilink_target(&entries, "hero.webp");
        assert_eq!(resolved, Some("images/hero.webp".to_string()));
    }

    #[test]
    fn image_wikilink_resolves_extensionless_unique_stem() {
        let entries = vec![
            entry("images/diagram.png"),
            entry("images/other.jpg"),
            entry("docs/note.md"),
        ];
        let resolved = resolve_image_wikilink_target(&entries, "diagram");
        assert_eq!(resolved, Some("images/diagram.png".to_string()));
    }

    #[test]
    fn image_wikilink_ambiguous_filename_does_not_prefer_root_file() {
        let entries = vec![
            entry("photo.png"),
            entry("assets/photo.png"),
            entry("z/photo.png"),
            entry("docs/note.md"),
        ];
        let resolved = resolve_image_wikilink_target(&entries, "photo.png");
        assert_eq!(resolved, None);
    }

    #[test]
    fn image_wikilink_ambiguous_filename_does_not_guess() {
        let entries = vec![
            entry("zeta/photo.png"),
            entry("alpha/photo.png"),
            entry("docs/note.md"),
        ];
        let resolved = resolve_image_wikilink_target(&entries, "photo.png");
        assert_eq!(resolved, None);
    }

    #[test]
    fn standard_wikilink_resolves_pdf_and_image_paths_without_guessing_duplicates() {
        let entries = vec![
            entry("assets/logo.png"),
            entry("archive/logo.png"),
            entry("docs/spec.pdf"),
            entry("docs/note.md"),
        ];

        assert_eq!(
            resolve_standard_wikilink_target(&entries, "assets/logo.png"),
            Some("assets/logo.png".to_string())
        );
        assert_eq!(
            resolve_standard_wikilink_target(&entries, "spec.pdf"),
            Some("docs/spec.pdf".to_string())
        );
        assert_eq!(resolve_standard_wikilink_target(&entries, "logo.png"), None);
    }

    #[test]
    fn standard_wikilink_resolves_dotted_markdown_title_without_extension() {
        let entries = vec![entry("0.5.6 project hail mary.md"), entry("docs/note.md")];

        let resolved = resolve_standard_wikilink_target(&entries, "0.5.6 project hail mary");

        assert_eq!(resolved, Some("0.5.6 project hail mary.md".to_string()));
    }

    #[test]
    fn standard_wikilink_resolves_dotted_nested_markdown_path_without_extension() {
        let entries = vec![
            entry("projects/0.5.6 project hail mary.md"),
            entry("docs/note.md"),
        ];

        let resolved =
            resolve_standard_wikilink_target(&entries, "projects/0.5.6 project hail mary");

        assert_eq!(
            resolved,
            Some("projects/0.5.6 project hail mary.md".to_string())
        );
    }

    #[test]
    fn standard_wikilink_does_not_resolve_unsupported_extension_as_markdown_stem() {
        let entries = vec![entry("assets/archive.zip.md"), entry("data.csv.md")];

        assert_eq!(
            resolve_standard_wikilink_target(&entries, "assets/archive.zip"),
            None
        );
        assert_eq!(resolve_standard_wikilink_target(&entries, "data.csv"), None);
    }

    #[test]
    fn image_wikilink_does_not_fallback_for_missing_explicit_nested_path() {
        let entries = vec![entry("images/photo.png"), entry("photo.png")];
        let resolved = resolve_image_wikilink_target(&entries, "assets/photo.png");
        assert_eq!(resolved, None);
    }

    #[test]
    fn image_wikilink_does_not_fallback_for_normalized_explicit_path() {
        let entries = vec![entry("images/photo.png"), entry("docs/note.md")];
        let resolved = resolve_image_wikilink_target(&entries, "assets/../photo.png");
        assert_eq!(resolved, None);
    }

    #[test]
    fn image_wikilink_ignores_non_images() {
        let entries = vec![entry("image.md"), entry("docs/note.md")];
        let resolved = resolve_image_wikilink_target(&entries, "image");
        assert_eq!(resolved, None);
    }
}

#[tauri::command]
pub async fn space_suggest_links(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    request: LinkSuggestRequest,
) -> Result<Vec<LinkSuggestionItem>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let markdown_only = request.markdown_only.unwrap_or(false);
        let include_pdf = request.include_pdf.unwrap_or(false);
        let include_images = request.include_images.unwrap_or(false);
        let strip_md = request.strip_markdown_ext.unwrap_or(false);
        let relative = request.relative_to_source.unwrap_or(false);
        let limit = request.limit.unwrap_or(10).clamp(1, 200) as usize;
        let source_dir = request
            .source_path
            .as_deref()
            .map(parent_dir)
            .unwrap_or_default();
        let catalog = cached_link_catalog(&root)?;
        let q = normalize(&request.query);

        let mut rows: Vec<(i32, LinkSuggestionItem)> = Vec::new();
        for entry in &catalog.suggest_entries {
            if markdown_only
                && !entry.is_markdown
                && !(include_pdf && entry.is_pdf)
                && !(include_images && entry.is_image)
            {
                continue;
            }

            let (score, insert_text) = if q.is_empty() {
                let mut insert_text = if relative {
                    relative_path(&source_dir, &entry.rel_path)
                } else {
                    entry.rel_path.clone()
                };
                if strip_md && insert_text.to_lowercase().ends_with(".md") {
                    let len = insert_text.len().saturating_sub(3);
                    insert_text.truncate(len);
                }
                (1, insert_text)
            } else if !relative {
                let insert_n = if strip_md {
                    entry.stripped_norm.as_str()
                } else {
                    entry.path_norm.as_str()
                };
                let score = (if entry.title_norm.starts_with(&q) { 20 } else { 0 })
                    + (if insert_n.starts_with(&q) { 16 } else { 0 })
                    + (if entry.path_norm.starts_with(&q) { 12 } else { 0 })
                    + (if entry.title_norm.contains(&q) { 6 } else { 0 })
                    + (if insert_n.contains(&q) { 4 } else { 0 })
                    + (if entry.path_norm.contains(&q) { 2 } else { 0 });
                if score <= 0 {
                    continue;
                }
                let mut insert_text = entry.rel_path.clone();
                if strip_md && insert_text.to_lowercase().ends_with(".md") {
                    let len = insert_text.len().saturating_sub(3);
                    insert_text.truncate(len);
                }
                (score, insert_text)
            } else {
                let mut insert_text = relative_path(&source_dir, &entry.rel_path);
                if strip_md && insert_text.to_lowercase().ends_with(".md") {
                    let len = insert_text.len().saturating_sub(3);
                    insert_text.truncate(len);
                }
                let insert_n = normalize(&insert_text);
                let score = (if entry.title_norm.starts_with(&q) { 20 } else { 0 })
                    + (if insert_n.starts_with(&q) { 16 } else { 0 })
                    + (if entry.path_norm.starts_with(&q) { 12 } else { 0 })
                    + (if entry.title_norm.contains(&q) { 6 } else { 0 })
                    + (if insert_n.contains(&q) { 4 } else { 0 })
                    + (if entry.path_norm.contains(&q) { 2 } else { 0 });
                if score <= 0 {
                    continue;
                }
                (score, insert_text)
            };

            rows.push((
                score,
                LinkSuggestionItem {
                    path: entry.rel_path.clone(),
                    title: entry.title.clone(),
                    insert_text,
                },
            ));
            if q.is_empty() && rows.len() >= limit {
                break;
            }
        }

        rows.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(rows.into_iter().take(limit).map(|r| r.1).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
