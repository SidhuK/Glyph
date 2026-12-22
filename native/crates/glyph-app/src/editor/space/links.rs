use std::collections::{HashMap, HashSet};

use glyph_core::{
    api::{
        LinkSuggestionItem, WikiEmbedDocument, WikiLinkTargets, deeplink_open, markdown_link_open,
        people_list, space_missing_wikilinks_batch, space_read_wiki_embeds_batch,
        suggest_markdown_links, suggest_wiki_link_headings, suggest_wiki_links, tags_list,
        wiki_link_open,
    },
    note_text::wiki_link::WikiLink,
};

use super::NoteSpace;

const SUGGESTION_LIMIT: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Embed {
    Note { path: String, text: String },
    Missing,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkChoice {
    pub title: String,
    pub path: String,
    pub insert: String,
}

impl From<LinkSuggestionItem> for LinkChoice {
    fn from(item: LinkSuggestionItem) -> Self {
        Self {
            title: item.title,
            path: item.path,
            insert: item.insert_text,
        }
    }
}

impl NoteSpace {
    pub fn missing_links(&self, targets: Vec<String>) -> Result<HashSet<String>, String> {
        if targets.is_empty() {
            return Ok(HashSet::new());
        }
        let missing = space_missing_wikilinks_batch(&self.core, &self.window, targets)?;
        Ok(missing.into_iter().collect())
    }

    pub fn embeds(&self, targets: Vec<String>) -> Result<HashMap<String, Embed>, String> {
        let documents = space_read_wiki_embeds_batch(&self.core, &self.window, targets)?;
        let embeds = documents.into_iter().map(|document| match document {
            WikiEmbedDocument::Ready { target, path, text } => (target, Embed::Note { path, text }),
            WikiEmbedDocument::Missing { target } => (target, Embed::Missing),
            WikiEmbedDocument::Error { target, message } => (target, Embed::Failed(message)),
        });
        Ok(embeds.collect())
    }

    pub fn suggest_links(&self, query: &str, embed: bool) -> Result<Vec<LinkChoice>, String> {
        let targets = if embed {
            WikiLinkTargets::Embeds
        } else {
            WikiLinkTargets::Notes
        };
        let found = suggest_wiki_links(&self.core, &self.window, query, targets, SUGGESTION_LIMIT)?;
        Ok(found.into_iter().map(LinkChoice::from).collect())
    }

    pub fn suggest_headings(&self, target: &str, query: &str) -> Result<Vec<LinkChoice>, String> {
        let found =
            suggest_wiki_link_headings(&self.core, &self.window, target, query, SUGGESTION_LIMIT)?;
        let choices = found.into_iter().map(|heading| LinkChoice {
            title: heading.title,
            path: heading.path,
            insert: heading.insert_text,
        });
        Ok(choices.collect())
    }

    pub fn suggest_paths(&self, query: &str) -> Result<Vec<LinkChoice>, String> {
        let found = suggest_markdown_links(
            &self.core,
            &self.window,
            query,
            Some(&self.path),
            SUGGESTION_LIMIT,
        )?;
        Ok(found.into_iter().map(LinkChoice::from).collect())
    }

    pub fn matching_tags(&self, query: &str, limit: usize) -> Result<Vec<(String, u32)>, String> {
        let limit = u32::try_from(limit).ok();
        let tags = tags_list(
            &self.core,
            &self.window,
            limit,
            None,
            Some(query.to_owned()),
        )?;
        let explicit = tags.into_iter().filter(|count| count.is_explicit);
        Ok(explicit
            .map(|count| (count.tag, count.direct_count))
            .collect())
    }

    pub fn people_counts(&self) -> Result<Vec<(String, u32)>, String> {
        let people = people_list(&self.core, &self.window, None, None)?;
        Ok(people
            .into_iter()
            .map(|person| (person.handle, person.count))
            .collect())
    }

    pub fn open_wiki_link(&self, target: &str) -> Result<String, String> {
        let link = WikiLink::parse(&format!("[[{target}]]"))
            .ok_or_else(|| format!("[[{target}]] is not a link"))?;
        wiki_link_open(&self.core, &self.window, &link, Some(&self.path))
            .map(|file| file.path)
            .map_err(|error| error.to_string())
    }

    pub fn open_path_link(&self, href: &str) -> Result<String, String> {
        markdown_link_open(&self.core, &self.window, href, &self.path)
            .map(|file| file.path)
            .map_err(|error| error.to_string())
    }

    pub fn open_deeplink(&self, url: &str) -> Result<(), String> {
        deeplink_open(&self.core, url)
    }
}
