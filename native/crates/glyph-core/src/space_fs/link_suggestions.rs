use super::link_ops::{space_suggest_links, LinkSuggestRequest, LinkSuggestionItem};
use crate::app_core::Core;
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
}
