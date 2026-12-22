use std::sync::LazyLock;

use regex::Regex;

use crate::index::search_advanced::SearchAdvancedRequest;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteScope {
    #[default]
    All,
    Commands,
    Settings,
    Folders,
    Tags,
    People,
    Templates,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteQuery {
    pub text: String,
    pub scope: PaletteScope,
}

static SCOPE_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:([>#@])|(settings|folder|template):)\s*").expect("scope prefix compiles")
});
static SEARCH_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""[^"]*"|\S+"#).expect("search token compiles"));

pub fn split_scope_prefix(raw: &str) -> (&str, &str) {
    let leading = raw.trim_start();
    match SCOPE_PREFIX.find(leading) {
        Some(prefix) => leading.split_at(prefix.end()),
        None => ("", raw),
    }
}

pub fn parse_palette_query(raw: &str) -> PaletteQuery {
    let (prefix, rest) = split_scope_prefix(raw.trim());
    let scope = match prefix.trim_end().to_lowercase().as_str() {
        "" => PaletteScope::All,
        ">" => PaletteScope::Commands,
        "#" => PaletteScope::Tags,
        "@" => PaletteScope::People,
        "settings:" => PaletteScope::Settings,
        "folder:" => PaletteScope::Folders,
        _ => PaletteScope::Templates,
    };
    PaletteQuery {
        text: rest.trim().to_string(),
        scope,
    }
}

fn unquoted(value: &str) -> &str {
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(value)
}

fn with_sigil(value: &str, sigil: char) -> String {
    if value.starts_with(sigil) {
        value.to_string()
    } else {
        format!("{sigil}{value}")
    }
}

fn strip_name<'a>(token: &'a str, name: &str) -> Option<&'a str> {
    let head = token.get(..name.len())?;
    head.eq_ignore_ascii_case(name)
        .then(|| unquoted(&token[name.len()..]))
}

pub fn parse_search_query(raw: &str, has_people: bool) -> SearchAdvancedRequest {
    let mut request = SearchAdvancedRequest::default();
    let mut words = Vec::new();
    for token in SEARCH_TOKEN
        .find_iter(raw.trim())
        .map(|token| token.as_str())
    {
        if token.eq_ignore_ascii_case("title:only") {
            request.title_only = true;
        } else if token.eq_ignore_ascii_case("tag:only") {
            request.tag_only = true;
        } else if token.starts_with('#') {
            request.tags.push(token.to_string());
        } else if has_people && token.starts_with('@') {
            request.people.push(token.to_string());
        } else if let Some(tag) = strip_name(token, "tag:") {
            if !tag.is_empty() {
                request.tags.push(with_sigil(tag, '#'));
            }
        } else if let Some(person) = strip_name(token, "person:").filter(|_| has_people) {
            if !person.is_empty() {
                request.people.push(with_sigil(person, '@'));
            }
        } else {
            words.push(unquoted(token));
        }
    }
    let text = words.join(" ").trim().to_string();
    request.query = (!text.is_empty()).then_some(text);
    request
}

pub fn build_search_query(request: &SearchAdvancedRequest) -> String {
    let mut parts: Vec<String> = request
        .tags
        .iter()
        .map(|tag| with_sigil(tag, '#'))
        .chain(request.people.iter().map(|person| with_sigil(person, '@')))
        .collect();
    if request.tag_only {
        parts.push("tag:only".to_string());
    }
    if request.title_only {
        parts.push("title:only".to_string());
    }
    let text = request.query.as_deref().unwrap_or_default().trim();
    if text.contains(char::is_whitespace) {
        parts.push(format!("\"{text}\""));
    } else if !text.is_empty() {
        parts.push(text.to_string());
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_people_and_tags_from_a_mixed_query() {
        let request = parse_search_query("@alice #project roadmap", true);
        assert_eq!(request.tags, ["#project"]);
        assert_eq!(request.people, ["@alice"]);
        assert_eq!(request.query.as_deref(), Some("roadmap"));
        assert!(!request.title_only && !request.tag_only);

        let plain = parse_search_query("@alice Tag:plan title:ONLY \"two words\"", false);
        assert_eq!(plain.tags, ["#plan"]);
        assert!(plain.people.is_empty() && plain.title_only);
        assert_eq!(plain.query.as_deref(), Some("@alice two words"));
    }

    #[test]
    fn builds_people_and_tag_tokens_back_into_a_query() {
        let request = SearchAdvancedRequest {
            tags: vec!["project".into()],
            people: vec!["alice".into()],
            query: Some("roadmap".into()),
            ..SearchAdvancedRequest::default()
        };
        assert_eq!(build_search_query(&request), "#project @alice roadmap");
    }

    #[test]
    fn parses_every_scope_prefix() {
        for (raw, scope, text) in [
            ("> open note", PaletteScope::Commands, "open note"),
            ("#project", PaletteScope::Tags, "project"),
            ("@alice", PaletteScope::People, "alice"),
            ("settings: theme", PaletteScope::Settings, "theme"),
            ("folder: projects", PaletteScope::Folders, "projects"),
            ("template: meeting", PaletteScope::Templates, "meeting"),
            (" plain ", PaletteScope::All, "plain"),
        ] {
            let query = parse_palette_query(raw);
            assert_eq!((query.scope, query.text.as_str()), (scope, text), "{raw}");
        }
        assert_eq!(split_scope_prefix(" >  open"), (">  ", "open"));
        assert_eq!(split_scope_prefix(" open"), ("", " open"));
    }
}
