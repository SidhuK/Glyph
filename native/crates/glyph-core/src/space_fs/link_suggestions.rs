use super::link_ops::{
    space_resolve_wikilink, space_suggest_links, LinkSuggestRequest, LinkSuggestionItem,
};
use super::read_write::text::space_read_text;
use crate::app_core::Core;
use crate::note_text::headings::note_headings;
use crate::note_text::split_yaml_frontmatter;
use crate::rel_path::{is_image_path, is_markdown_path};

const EMBED_CANDIDATES_PER_RESULT: usize = 4;
const MAX_EMBED_CANDIDATES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WikiLinkTargets {
    Notes,
    NotesAndAttachments,
    Embeds,
}

pub fn suggest_wiki_links(
    core: &Core,
    window: &str,
    query: &str,
    targets: WikiLinkTargets,
    limit: usize,
) -> Result<Vec<LinkSuggestionItem>, String> {
    let is_embed = targets == WikiLinkTargets::Embeds;
    let candidates = if is_embed {
        (limit * EMBED_CANDIDATES_PER_RESULT).min(MAX_EMBED_CANDIDATES)
    } else {
        limit
    };
    let request = LinkSuggestRequest {
        query: query.to_string(),
        source_path: None,
        markdown_only: Some(true),
        include_pdf: Some(targets == WikiLinkTargets::NotesAndAttachments),
        include_images: Some(targets != WikiLinkTargets::Notes),
        strip_markdown_ext: Some(true),
        relative_to_source: Some(false),
        limit: Some(candidates as u32),
    };
    let mut items = space_suggest_links(core, window, request)?;
    if is_embed {
        items.retain(|item| is_image_path(&item.path) || is_markdown_path(&item.path));
    }
    items.truncate(limit);
    Ok(items)
}

pub fn suggest_markdown_links(
    core: &Core,
    window: &str,
    query: &str,
    source_path: Option<&str>,
    limit: usize,
) -> Result<Vec<LinkSuggestionItem>, String> {
    let request = LinkSuggestRequest {
        query: query.to_string(),
        source_path: source_path.map(str::to_string),
        markdown_only: Some(false),
        include_pdf: None,
        include_images: None,
        strip_markdown_ext: Some(false),
        relative_to_source: Some(true),
        limit: Some(limit as u32),
    };
    space_suggest_links(core, window, request)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingSuggestion {
    pub path: String,
    pub title: String,
    pub insert_text: String,
}

pub fn suggest_wiki_link_headings(
    core: &Core,
    window: &str,
    target: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<HeadingSuggestion>, String> {
    if target.is_empty() || query.trim_start().starts_with('^') {
        return Ok(Vec::new());
    }
    let resolved = space_resolve_wikilink(core, window, target.to_string())?;
    let Some(path) = resolved.filter(|path| is_markdown_path(path)) else {
        return Ok(Vec::new());
    };
    let document = space_read_text(core, window, path.clone())?;
    let (_, body) = split_yaml_frontmatter(&document.text);
    let terms = query.to_lowercase();
    Ok(note_headings(&body)
        .into_iter()
        .filter(|heading| {
            let searched = format!("{} {}", heading.text, heading.slug).to_lowercase();
            terms.split_whitespace().all(|term| searched.contains(term))
        })
        .take(limit)
        .map(|heading| HeadingSuggestion {
            path: path.clone(),
            insert_text: format!("{target}#{}", heading.slug),
            title: heading.text,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    #[test]
    fn suggests_only_embeddable_files_for_embeds() {
        let core = TestCore::new();
        let root = core.open_space("main");
        for name in ["plan.md", "plan.png", "plan.pdf"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let paths = |targets| -> Vec<String> {
            let mut paths: Vec<String> = suggest_wiki_links(&core, "main", "plan", targets, 10)
                .unwrap()
                .into_iter()
                .map(|item| item.path)
                .collect();
            paths.sort();
            paths
        };
        assert_eq!(paths(WikiLinkTargets::Notes), ["plan.md"]);
        assert_eq!(paths(WikiLinkTargets::Embeds), ["plan.md", "plan.png"]);
        assert_eq!(
            paths(WikiLinkTargets::NotesAndAttachments),
            ["plan.md", "plan.pdf", "plan.png"]
        );
    }

    #[test]
    fn suggests_headings_of_the_linked_note() {
        let core = TestCore::new();
        let root = core.open_space("main");
        std::fs::write(
            root.join("plan.md"),
            "---\na: b\n---\n# Next Steps\n## Risks\n",
        )
        .unwrap();
        let suggest = |target, query| -> Vec<String> {
            suggest_wiki_link_headings(&core, "main", target, query, 10)
                .unwrap()
                .into_iter()
                .map(|heading| heading.insert_text)
                .collect()
        };
        assert_eq!(suggest("plan", "step"), ["plan#next-steps"]);
        assert_eq!(suggest("plan", "").len(), 2);
        assert!(suggest("plan", "^block").is_empty());
        assert!(suggest("missing", "").is_empty());
    }
}
