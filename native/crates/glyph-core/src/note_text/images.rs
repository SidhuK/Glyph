use crate::app_core::Core;
use crate::rel_path::is_image_path;
use crate::space_fs::link_ops::{space_resolve_image_wikilink, space_resolve_markdown_link};
use crate::space_fs::read_write::preview::space_read_text_previews_batch;
use fancy_regex::Regex as BackrefRegex;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const NOTE_THUMBNAIL_MAX_BYTES: u64 = 4 * 1024 * 1024;
const NOTE_SCAN_MAX_BYTES: u32 = 2 * 1024 * 1024;

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("image pattern is valid")
}

static DIRECT_SOURCE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(?:https?:|data:|blob:)"));
static WIKI_EMBED: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[\[([^\]\n]+)\]\]"));
static MARKDOWN_IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[[^\]\n]*\]\(([^)\n]+)\)"));
static REFERENCE_IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[[^\]\n]*\]\[([^\]\n]+)\]"));
static REFERENCE_DEFINITION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*\[([^\]\n]+)\]:\s*(<[^>\n]+>|\S+)"));
static IMAGE_URL: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)https?://[^\s<>)"]+"#));
static BRACKETED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^<([^>\n]*)>"));
static TITLED: LazyLock<Regex> = LazyLock::new(|| pattern(r#"^(.+?)(?:\s+["'][^"'\n]*["'])$"#));
static HTML_IMAGE: LazyLock<BackrefRegex> = LazyLock::new(|| {
    BackrefRegex::new(r#"(?i)<img\b[^>]*\bsrc=(["'])(.*?)\1[^>]*>"#)
        .expect("image tag pattern is valid")
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteImageRef {
    MarkdownLink(String),
    WikiLink(String),
    Direct(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteThumbnail {
    SpaceFile(String),
    Url(String),
}

fn is_image_href(href: &str) -> bool {
    is_image_path(href.split(['#', '?']).next().unwrap_or(href))
}

fn image_href(raw: &str) -> &str {
    let href = raw.trim();
    BRACKETED
        .captures(href)
        .or_else(|| TITLED.captures(href))
        .and_then(|captures| captures.get(1))
        .map_or(href, |inner| inner.as_str().trim())
}

fn image_ref(href: &str) -> Option<NoteImageRef> {
    if DIRECT_SOURCE.is_match(href) {
        return Some(NoteImageRef::Direct(href.to_string()));
    }
    is_image_href(href).then(|| NoteImageRef::MarkdownLink(href.to_string()))
}

fn wiki_ref(target: &str) -> Option<NoteImageRef> {
    let target = target.split(['|', '#']).next().unwrap_or(target).trim();
    is_image_href(target).then(|| NoteImageRef::WikiLink(target.to_string()))
}

pub fn first_image_ref(markdown: &str) -> Option<NoteImageRef> {
    let definitions: HashMap<String, &str> = REFERENCE_DEFINITION
        .captures_iter(markdown)
        .filter_map(|captures| {
            let (_, [label, href]) = captures.extract();
            let label = label.trim().to_lowercase();
            let href = image_href(href);
            (!label.is_empty() && !href.is_empty()).then_some((label, href))
        })
        .collect();
    let group = |pattern: &Regex, resolve: &dyn Fn(&str) -> Option<NoteImageRef>| {
        pattern.captures_iter(markdown).find_map(|captures| {
            let (whole, [inner]) = (captures.get(0)?, [captures.get(1)?.as_str()]);
            Some((whole.start(), resolve(inner)?))
        })
    };
    let html_image = HTML_IMAGE
        .captures_iter(markdown)
        .filter_map(Result::ok)
        .find_map(|captures| {
            let start = captures.get(0)?.start();
            Some((start, image_ref(captures.get(2)?.as_str().trim())?))
        });
    let bare_url = IMAGE_URL
        .find_iter(markdown)
        .find(|url| is_image_href(url.as_str()))
        .map(|url| (url.start(), NoteImageRef::Direct(url.as_str().to_string())));
    [
        group(&WIKI_EMBED, &wiki_ref),
        group(&MARKDOWN_IMAGE, &|inner| image_ref(image_href(inner))),
        html_image,
        group(&REFERENCE_IMAGE, &|label| {
            image_ref(definitions.get(&label.trim().to_lowercase())?)
        }),
        bare_url,
    ]
    .into_iter()
    .flatten()
    .min_by_key(|(start, _)| *start)
    .map(|(_, image)| image)
}

fn resolve_thumbnail(
    core: &Core,
    window: &str,
    note_path: &str,
    image: NoteImageRef,
) -> Result<Option<NoteThumbnail>, String> {
    let rel_path = match image {
        NoteImageRef::Direct(url) => return Ok(Some(NoteThumbnail::Url(url))),
        NoteImageRef::WikiLink(target) => space_resolve_image_wikilink(core, window, target)?,
        NoteImageRef::MarkdownLink(href) => {
            space_resolve_markdown_link(core, window, href, note_path.to_string())?
        }
    };
    Ok(rel_path.map(NoteThumbnail::SpaceFile))
}

pub fn note_thumbnails(
    core: &Core,
    window: &str,
    note_paths: Vec<String>,
) -> Result<Vec<Result<Option<NoteThumbnail>, String>>, String> {
    let documents =
        space_read_text_previews_batch(core, window, note_paths, Some(NOTE_SCAN_MAX_BYTES))?;
    Ok(documents
        .into_iter()
        .map(|document| {
            let text = document.text.ok_or_else(|| {
                document
                    .error
                    .unwrap_or_else(|| format!("Could not read {}", document.rel_path))
            })?;
            match first_image_ref(&text) {
                Some(image) => resolve_thumbnail(core, window, &document.rel_path, image),
                None => Ok(None),
            }
        })
        .collect())
}
