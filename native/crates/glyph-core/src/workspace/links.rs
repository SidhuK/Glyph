use std::sync::LazyLock;

use regex::Regex;

use crate::app_core::Core;
use crate::file_tree::note_create_at;
use crate::note_text::wiki_link::{WikiLink, WikiLinkAnchor};
use crate::rel_path::{
    is_image_path, is_markdown_creatable_path, is_pdf_path, join_rel_path, normalize_rel_path,
    parent_dir,
};
use crate::space_fs::link_ops::{
    space_resolve_image_wikilink, space_resolve_markdown_link, space_resolve_wikilink,
};

static PDF_PAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^page=(\d+)$").expect("PDF page pattern compiles"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkPlace {
    Heading(String),
    PdfPage(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedFile {
    pub path: String,
    pub place: Option<LinkPlace>,
    pub is_new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkOpenError {
    #[error("Could not find {0}")]
    NotFound(String),
    #[error("{0} is not a note, so it can’t be created from a link")]
    NotCreatable(String),
    #[error("{0}")]
    Failed(String),
}

pub fn pdf_page_from_anchor(anchor: &str) -> Option<u32> {
    let page = PDF_PAGE.captures(anchor.trim())?[1].parse().ok()?;
    (page >= 1).then_some(page)
}

pub fn pdf_page_link(rel_path: &str, page: u32) -> String {
    format!("[[{rel_path}#page={page}]]")
}

pub fn tag_search_query(tag: &str, is_tag_only: bool) -> String {
    let tag = tag.trim_start_matches('#');
    if is_tag_only {
        format!("#{tag} tag:only")
    } else {
        format!("#{tag}")
    }
}

pub fn person_search_query(handle: &str) -> String {
    format!("@{}", handle.trim_start_matches('@'))
}

fn existing(path: String, place: Option<LinkPlace>) -> LinkedFile {
    LinkedFile {
        path,
        place,
        is_new: false,
    }
}

pub fn wiki_link_open(
    core: &Core,
    window: &str,
    link: &WikiLink,
    source_path: Option<&str>,
) -> Result<LinkedFile, LinkOpenError> {
    let target = normalize_rel_path(link.target.split('#').next().unwrap_or_default());
    let not_found = || LinkOpenError::NotFound(link.target.clone());
    if target.is_empty() {
        return Err(not_found());
    }
    if is_image_path(&target) {
        return space_resolve_image_wikilink(core, window, target)
            .map_err(LinkOpenError::Failed)?
            .map(|path| existing(path, None))
            .ok_or_else(not_found);
    }
    let resolved =
        space_resolve_wikilink(core, window, target.clone()).map_err(LinkOpenError::Failed)?;
    if is_pdf_path(&target) {
        let page = match &link.anchor {
            Some(WikiLinkAnchor::Heading(anchor)) => pdf_page_from_anchor(anchor),
            None | Some(WikiLinkAnchor::Block(_)) => None,
        };
        return resolved
            .map(|path| existing(path, page.map(LinkPlace::PdfPage)))
            .ok_or_else(not_found);
    }
    if !is_markdown_creatable_path(&target) {
        return Err(LinkOpenError::NotCreatable(link.target.clone()));
    }
    let place = match &link.anchor {
        Some(WikiLinkAnchor::Heading(anchor)) => Some(LinkPlace::Heading(anchor.clone())),
        None | Some(WikiLinkAnchor::Block(_)) => None,
    };
    if let Some(path) = resolved {
        return Ok(existing(path, place));
    }
    let folder = if target.contains('/') {
        ""
    } else {
        source_path.map_or("", parent_dir)
    };
    let path = note_create_at(core, window, &join_rel_path(&[folder, &target]), "")
        .map_err(LinkOpenError::Failed)?;
    Ok(LinkedFile {
        path,
        place: None,
        is_new: true,
    })
}

pub fn markdown_link_open(
    core: &Core,
    window: &str,
    href: &str,
    source_path: &str,
) -> Result<LinkedFile, LinkOpenError> {
    let resolved =
        space_resolve_markdown_link(core, window, href.to_string(), source_path.to_string())
            .map_err(LinkOpenError::Failed)?;
    let path = match resolved {
        Some(path) => path,
        None => space_resolve_wikilink(core, window, href.to_string())
            .map_err(LinkOpenError::Failed)?
            .ok_or_else(|| LinkOpenError::NotFound(href.to_string()))?,
    };
    let place = match href.split_once('#') {
        Some((_, anchor)) if is_pdf_path(&path) => {
            pdf_page_from_anchor(anchor).map(LinkPlace::PdfPage)
        }
        _ => None,
    };
    Ok(existing(path, place))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    fn open(core: &Core, link: &str) -> Result<LinkedFile, LinkOpenError> {
        let link = WikiLink::parse(link).unwrap();
        wiki_link_open(core, "main", &link, Some("Work/a.md"))
    }

    #[test]
    fn missing_notes_are_created_beside_the_source() {
        let core = TestCore::new();
        let root = core.open_space("main");
        std::fs::create_dir_all(root.join("Work")).unwrap();
        std::fs::write(root.join("Work/a.md"), "[[New]]").unwrap();
        std::fs::write(root.join("Work/doc.pdf"), "").unwrap();

        let created = open(&core, "[[New#Later]]").unwrap();
        assert_eq!((&*created.path, created.is_new), ("Work/New.md", true));
        let again = open(&core, "[[New#Later]]").unwrap();
        assert!(!again.is_new);
        assert_eq!(again.place, Some(LinkPlace::Heading("Later".to_string())));
        assert_eq!(open(&core, "[[Other/Plan]]").unwrap().path, "Other/Plan.md");

        let pdf = open(&core, "[[Work/doc.pdf#page=3]]").unwrap();
        assert_eq!(pdf.place, Some(LinkPlace::PdfPage(3)));
        assert!(matches!(
            open(&core, "[[gone.pdf]]"),
            Err(LinkOpenError::NotFound(_))
        ));
        assert!(matches!(
            open(&core, "[[data.csv]]"),
            Err(LinkOpenError::NotCreatable(_))
        ));
        assert!(!root.join("Work/data.csv.md").exists());

        let linked = markdown_link_open(&core, "main", "doc.pdf#page=2", "Work/a.md").unwrap();
        assert_eq!(linked.path, "Work/doc.pdf");
        assert_eq!(linked.place, Some(LinkPlace::PdfPage(2)));
        assert!(markdown_link_open(&core, "main", "nope.md", "Work/a.md").is_err());
    }

    #[test]
    fn pages_and_searches_from_links() {
        assert_eq!(pdf_page_from_anchor(" Page=12 "), Some(12));
        assert_eq!(pdf_page_from_anchor("page=0"), None);
        assert_eq!(tag_search_query("#work", true), "#work tag:only");
        assert_eq!(person_search_query("ada"), "@ada");
    }
}
