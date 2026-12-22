use glyph_core::{
    note_properties::tags::{normalize_tag_draft, normalize_tag_token},
    note_text::wiki_link::{WikiLinkQuery, split_wiki_link_query},
};
use gpui::SharedString;

use super::{
    slash::{SlashEntry, SlashItem},
    trigger::{Trigger, TriggerKind},
};
use crate::editor::space::{LinkChoice, NoteSpace};

const LIMIT: usize = 8;

#[derive(Clone, Debug)]
pub enum Choice {
    Slash(SlashEntry),
    Note(LinkChoice),
    Heading(LinkChoice),
    Create(String),
    Tag {
        name: String,
        count: Option<u32>,
    },
    Person {
        handle: String,
        count: Option<u32>,
    },
    Address(LinkChoice),
    Snippet {
        label: SharedString,
        detail: SharedString,
        display: bool,
    },
}

impl SlashEntry {
    pub fn item(&self) -> Option<&SlashItem> {
        match self {
            Self::Item { item, .. } | Self::Found { item, .. } => Some(item),
            Self::Group { .. } => None,
        }
    }
}

impl Choice {
    pub fn children(&self) -> &[SlashItem] {
        match self {
            Self::Slash(SlashEntry::Group { items, .. }) => items,
            _ => &[],
        }
    }
}

pub fn linked_name(query: &str) -> &str {
    let target = match split_wiki_link_query(query) {
        WikiLinkQuery::File(target) | WikiLinkQuery::Heading { target, .. } => target,
    };
    target.split('|').next().unwrap_or_default().trim()
}

pub fn matched_text(kind: TriggerKind, query: &str) -> &str {
    match kind {
        TriggerKind::WikiLink { .. } => match split_wiki_link_query(query) {
            WikiLinkQuery::Heading { query, .. } => query,
            WikiLinkQuery::File(_) => linked_name(query),
        },
        _ => query,
    }
}

fn comparable(name: &str) -> String {
    let name = name.trim().to_lowercase();
    let bare = name.strip_suffix(".md");
    let bare = bare.or_else(|| name.strip_suffix(".markdown"));
    bare.map(str::to_owned).unwrap_or(name)
}

fn links(space: &NoteSpace, query: &str, embed: bool) -> Result<Vec<Choice>, String> {
    if let WikiLinkQuery::Heading { target, query } = split_wiki_link_query(query) {
        let found = space.suggest_headings(target, query)?;
        return Ok(found.into_iter().map(Choice::Heading).collect());
    }
    let found = space.suggest_links(query, embed)?;
    let name = linked_name(query);
    let wanted = comparable(name);
    let exists = found.iter().any(|link| {
        [&link.title, &link.insert, &link.path]
            .into_iter()
            .any(|candidate| comparable(candidate) == wanted)
    });
    let create = (!embed && !wanted.is_empty() && !exists).then(|| Choice::Create(name.to_owned()));
    Ok(found.into_iter().map(Choice::Note).chain(create).collect())
}

fn tag_rank(tag: &str, query: &str) -> u8 {
    let family = format!("{}/", query.trim_end_matches('/'));
    match tag {
        tag if tag == query => 0,
        tag if tag.starts_with(&family) => 1,
        tag if tag.starts_with(query) => 2,
        _ => 3,
    }
}

fn tags(space: &NoteSpace, query: &str) -> Result<Vec<Choice>, String> {
    let query = normalize_tag_draft(query);
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = space.matching_tags(&query, LIMIT)?;
    found.sort_by(|(a, _), (b, _)| (tag_rank(a, &query), a).cmp(&(tag_rank(b, &query), b)));
    let new = normalize_tag_token(&query).filter(|new| found.iter().all(|(tag, _)| tag != new));
    let new = new.map(|name| Choice::Tag { name, count: None });
    let found = found.into_iter().map(|(name, count)| Choice::Tag {
        name,
        count: Some(count),
    });
    Ok(new.into_iter().chain(found).take(LIMIT).collect())
}

fn people(space: &NoteSpace, query: &str) -> Result<Vec<Choice>, String> {
    let is_handle = |letter: &char| letter.is_ascii_alphanumeric() || "_-".contains(*letter);
    let query: String = query.to_lowercase().chars().filter(is_handle).collect();
    let mut found = space.people_counts()?;
    found.retain(|(handle, _)| handle.contains(&query));
    found.sort();
    let valid = !query.is_empty() && !query.starts_with('-');
    let new = valid && found.iter().all(|(handle, _)| *handle != query);
    let new = new.then(|| Choice::Person {
        handle: query.clone(),
        count: None,
    });
    let found = found.into_iter().map(|(handle, count)| Choice::Person {
        handle,
        count: Some(count),
    });
    Ok(new.into_iter().chain(found).take(LIMIT).collect())
}

pub fn from_space(space: &NoteSpace, trigger: &Trigger) -> Result<Vec<Choice>, String> {
    match trigger.kind {
        TriggerKind::WikiLink { embed } => links(space, &trigger.query, embed),
        TriggerKind::Tag => tags(space, &trigger.query),
        TriggerKind::Person => people(space, &trigger.query),
        TriggerKind::Address => {
            let found = space.suggest_paths(&trigger.query)?;
            Ok(found.into_iter().map(Choice::Address).collect())
        }
        TriggerKind::Slash | TriggerKind::Latex => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_compared_without_its_ending() {
        assert_eq!(comparable(" Plan.MD "), "plan");
        assert_eq!(linked_name("Plan|the plan"), "Plan");
        let kind = TriggerKind::WikiLink { embed: false };
        assert_eq!(matched_text(kind, "Plan#Goa"), "Goa");
        assert_eq!(matched_text(kind, "Pla"), "Pla");
    }

    #[test]
    fn tags_are_ranked_by_how_close_they_are() {
        let mut tags = ["my-work", "workshop", "work/a", "work"];
        tags.sort_by_key(|tag| tag_rank(tag, "work"));
        assert_eq!(tags, ["work", "work/a", "workshop", "my-work"]);
    }
}
