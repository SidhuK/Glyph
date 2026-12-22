use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::rel_path::basename;

static WIKI_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[\[[^\]\n]+\]\]").expect("wiki link pattern compiles"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WikiLinkAnchor {
    Heading(String),
    Block(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WikiLink {
    pub target: String,
    pub alias: Option<String>,
    pub anchor: Option<WikiLinkAnchor>,
    pub is_embed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WikiLinkQuery<'a> {
    File(&'a str),
    Heading { target: &'a str, query: &'a str },
}

fn split_unescaped(text: &str, separator: char) -> (&str, Option<&str>) {
    let found = text
        .match_indices(separator)
        .find(|(index, _)| !text[..*index].ends_with('\\'));
    match found {
        Some((index, _)) => (&text[..index], Some(&text[index + 1..])),
        None => (text, None),
    }
}

impl WikiLink {
    pub fn parse(raw: &str) -> Option<Self> {
        let is_embed = raw.starts_with('!');
        let inner = raw
            .strip_prefix('!')
            .unwrap_or(raw)
            .strip_prefix("[[")?
            .strip_suffix("]]")?
            .trim();
        if inner.contains("[[") || inner.contains("]]") {
            return None;
        }
        let (left, alias) = split_unescaped(inner, '|');
        let (target, anchor) = split_unescaped(left.trim(), '#');
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        let anchor = match anchor.map(str::trim).filter(|anchor| !anchor.is_empty()) {
            None => None,
            Some("^") => return None,
            Some(anchor) => Some(match anchor.strip_prefix('^') {
                Some(block) => WikiLinkAnchor::Block(block.trim().to_string()),
                None => WikiLinkAnchor::Heading(anchor.to_string()),
            }),
        };
        Some(Self {
            target: target.to_string(),
            alias: alias
                .map(str::trim)
                .filter(|alias| !alias.is_empty())
                .map(str::to_string),
            anchor,
            is_embed,
        })
    }

    fn with_anchor(&self, target: &str) -> String {
        match &self.anchor {
            None => target.to_string(),
            Some(WikiLinkAnchor::Heading(heading)) => format!("{target}#{heading}"),
            Some(WikiLinkAnchor::Block(block)) => format!("{target}#^{block}"),
        }
    }

    pub fn display_name(&self) -> String {
        if let Some(alias) = &self.alias {
            return alias.clone();
        }
        let name = basename(&self.target);
        let name = strip_extension(name, &["md"]);
        self.with_anchor(name)
    }

    pub fn to_markdown(&self) -> String {
        let embed = if self.is_embed { "!" } else { "" };
        let target = self.with_anchor(&self.target);
        match &self.alias {
            Some(alias) => format!("{embed}[[{target}|{alias}]]"),
            None => format!("{embed}[[{target}]]"),
        }
    }

    fn to_standard_markdown(&self) -> String {
        let destination = self.with_anchor(&self.target);
        if self.is_embed {
            let name = self.alias.as_deref().unwrap_or(basename(&self.target));
            return format!("![{name}](<{destination}>)");
        }
        let name = self
            .alias
            .as_deref()
            .unwrap_or_else(|| strip_extension(&self.target, &["md", "markdown"]));
        format!("[{name}](<{destination}>)")
    }
}

fn strip_extension<'a>(name: &'a str, extensions: &[&str]) -> &'a str {
    match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && extensions
                    .iter()
                    .any(|known| extension.eq_ignore_ascii_case(known)) =>
        {
            stem
        }
        _ => name,
    }
}

pub fn split_wiki_link_query(query: &str) -> WikiLinkQuery<'_> {
    match split_unescaped(query, '#') {
        (target, None) => WikiLinkQuery::File(target.trim()),
        (target, Some(query)) => WikiLinkQuery::Heading {
            target: target.trim(),
            query,
        },
    }
}

pub fn wiki_link_spans(text: &str) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    WIKI_LINK
        .find_iter(text)
        .map(|found| (found.range(), found.as_str()))
}

pub fn wiki_links_to_standard_markdown(markdown: &str) -> String {
    WIKI_LINK
        .replace_all(markdown, |found: &Captures| {
            WikiLink::parse(&found[0])
                .map_or_else(|| found[0].to_string(), |link| link.to_standard_markdown())
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> WikiLink {
        WikiLink::parse(raw).unwrap()
    }

    #[test]
    fn parses_targets_aliases_and_embeds() {
        assert_eq!(parse("[[Daily Note]]").target, "Daily Note");
        assert_eq!(
            parse("[[Daily Note|Today]]").alias.as_deref(),
            Some("Today")
        );
        let embed = parse("![[assets/cover.webp|Cover]]");
        assert!(embed.is_embed);
        assert_eq!(embed.target, "assets/cover.webp");
        assert_eq!(embed.alias.as_deref(), Some("Cover"));
    }

    #[test]
    fn parses_heading_and_block_anchors() {
        assert_eq!(
            parse("[[Note#Section]]").anchor,
            Some(WikiLinkAnchor::Heading("Section".into()))
        );
        assert_eq!(
            parse("[[Note#^abc123]]").anchor,
            Some(WikiLinkAnchor::Block("abc123".into()))
        );
    }

    #[test]
    fn splits_an_unfinished_query_at_its_heading() {
        assert_eq!(
            split_wiki_link_query("Daily Note"),
            WikiLinkQuery::File("Daily Note")
        );
        let heading = |target, query| WikiLinkQuery::Heading { target, query };
        assert_eq!(
            split_wiki_link_query("Daily Note#"),
            heading("Daily Note", "")
        );
        assert_eq!(
            split_wiki_link_query("link#heading-3"),
            heading("link", "heading-3")
        );
    }

    #[test]
    fn rejects_malformed_links() {
        for raw in ["[[No end", "[[]]", "[[#Heading]]", "[[Note#^]]"] {
            assert_eq!(WikiLink::parse(raw), None, "{raw}");
        }
    }

    #[test]
    fn writes_links_back() {
        for raw in ["[[Note|Alias]]", "[[Note#^x1]]", "![[image.png]]"] {
            assert_eq!(parse(raw).to_markdown(), raw);
        }
        assert_eq!(
            parse("[[a/link.md#heading-3]]").display_name(),
            "link#heading-3"
        );
    }

    #[test]
    fn finds_and_converts_every_link() {
        let text = "A [[One]] and [[Two.md|2]] ![[a/b.png]]";
        assert_eq!(wiki_link_spans(text).count(), 3);
        assert_eq!(wiki_link_spans(text).next(), Some((2..9, "[[One]]")));
        assert_eq!(
            wiki_links_to_standard_markdown(text),
            "A [One](<One>) and [2](<Two.md>) ![b.png](<a/b.png>)"
        );
    }
}
