use std::ops::Range;

use glyph_core::{
    Core,
    note_text::wiki_link::{WikiLinkQuery, split_wiki_link_query},
    space_fs::link_suggestions::{WikiLinkTargets, suggest_wiki_link_headings, suggest_wiki_links},
};
use gpui::Task;

const LIMIT: usize = 8;
const OPEN: &str = "[[";
const CLOSE: &str = "]]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkOption {
    pub title: String,
    pub path: String,
    pub insert_text: String,
    pub is_heading: bool,
}

#[derive(Default)]
pub struct LinkMenu {
    pub range: Range<usize>,
    pub options: Vec<LinkOption>,
    pub active: usize,
    pub search: Option<Task<()>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insertion {
    pub value: String,
    pub cursor: usize,
    pub is_closed: bool,
}

pub fn typed_link(value: &str, cursor: usize) -> Option<(Range<usize>, String)> {
    let before = value.get(..cursor)?;
    let start = before.rfind(OPEN)?;
    let query = &before[start + OPEN.len()..];
    let is_open = !query.contains(['[', ']', '\n']);
    is_open.then(|| (start..cursor, query.trim().to_owned()))
}

pub fn insertion(
    value: &str,
    range: &Range<usize>,
    option: &LinkOption,
    completes: bool,
) -> Insertion {
    let is_closed = !completes || option.is_heading;
    let close = if is_closed { CLOSE } else { "" };
    let start = format!(
        "{}{OPEN}{}{close}",
        &value[..range.start],
        option.insert_text
    );
    Insertion {
        cursor: start.len(),
        value: start + &value[range.end..],
        is_closed,
    }
}

pub fn link_options(
    core: &Core,
    window: &str,
    query: &str,
    notes_only: bool,
) -> Result<Vec<LinkOption>, String> {
    if let (false, WikiLinkQuery::Heading { target, query }) =
        (notes_only, split_wiki_link_query(query))
    {
        let headings = suggest_wiki_link_headings(core, window, target, query, LIMIT)?;
        return Ok(headings
            .into_iter()
            .map(|heading| LinkOption {
                title: heading.title,
                path: heading.path,
                insert_text: heading.insert_text,
                is_heading: true,
            })
            .collect());
    }
    let target = match split_wiki_link_query(query) {
        WikiLinkQuery::Heading { target, .. } => target,
        WikiLinkQuery::File(target) => target,
    };
    let notes = suggest_wiki_links(core, window, target, WikiLinkTargets::Notes, LIMIT)?;
    Ok(notes
        .into_iter()
        .map(|note| LinkOption {
            title: note.title,
            path: note.path,
            insert_text: note.insert_text,
            is_heading: false,
        })
        .collect())
}

pub fn linked_note_target(value: &str) -> String {
    let value = value.trim();
    let inner = value
        .strip_prefix(OPEN)
        .and_then(|inner| inner.strip_suffix(CLOSE))
        .unwrap_or(value);
    let end = inner.find(['|', '#']).unwrap_or(inner.len());
    inner[..end].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(is_heading: bool) -> LinkOption {
        LinkOption {
            title: "Plan".to_owned(),
            path: "Work/Plan.md".to_owned(),
            insert_text: "Plan".to_owned(),
            is_heading,
        }
    }

    #[test]
    fn only_an_open_link_before_the_cursor_is_completed() {
        assert_eq!(typed_link("see [[Pl", 8), Some((4..8, "Pl".to_owned())));
        assert_eq!(typed_link("see [[Pl", 5), None);
        assert_eq!(typed_link("[[Plan]] and", 12), None);
        assert_eq!(typed_link("plain", 5), None);
    }

    #[test]
    fn completing_leaves_a_note_open_for_a_heading() {
        let completed = insertion("see [[Pl now", &(4..8), &option(false), true);
        assert_eq!(completed.value, "see [[Plan now");
        assert_eq!(completed.cursor, 10);
        let chosen = insertion("see [[Pl now", &(4..8), &option(false), false);
        assert_eq!(chosen.value, "see [[Plan]] now");
        assert!(insertion("[[P", &(0..3), &option(true), true).is_closed);
    }

    #[test]
    fn linked_notes_drop_their_alias_and_heading() {
        assert_eq!(linked_note_target(" [[Work/Plan|the plan]] "), "Work/Plan");
        assert_eq!(linked_note_target("Plan#Goals"), "Plan");
    }
}
