use super::rules::apply_rules;
use fancy_regex::Regex as BackrefRegex;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const NOTE_PREVIEW_LINE_LIMIT: usize = 20;
const PREVIEW_LINE_LETTERS: usize = 4_000;

type Replacements = Vec<(Regex, &'static str)>;

fn replacements(patterns: &[(&str, &'static str)]) -> Replacements {
    patterns
        .iter()
        .map(|(pattern, replacement)| {
            (
                Regex::new(pattern).expect("preview pattern is valid"),
                *replacement,
            )
        })
        .collect()
}

static PLAIN_LINE: LazyLock<Replacements> = LazyLock::new(|| {
    replacements(&[
        (r"^#{1,6}\s+", ""),
        (r"^>\s?", ""),
        (r"^(?:[-*+]|[0-9]{1,9}[.)])\s+\[[ xX]\]\s+", ""),
        (r"^[-*+]\s+", ""),
        (r"^[0-9]+\.\s+", ""),
        (r"!\[([^\]]*)\]\([^)]+\)", "$1"),
        (r"\[([^\]]+)\]\([^)]+\)", "$1"),
        (r"[*_`~]", ""),
        (r"\s+", " "),
    ])
});

static INLINE_LINKS: LazyLock<Replacements> = LazyLock::new(|| {
    replacements(&[
        (r"!\[([^\]]*)\]\((?:[^()\\]|\\.)*\)", "$1"),
        (r"\[([^\]]+)\]\((?:[^()\\]|\\.)*\)", "$1"),
    ])
});

static WIKI_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"!?\[\[([^\[\]|]+)(?:\|([^\]]+))?\]\]").expect("wiki link pattern is valid")
});

static INLINE_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("`([^`]+)`").expect("inline code pattern is valid"));

static EMPHASIS: LazyLock<Vec<(BackrefRegex, &'static str)>> = LazyLock::new(|| {
    [
        (r"(\*\*|__)(.*?)\1", "$2"),
        (r"(\*|_)(.*?)\1", "$2"),
        (r"~~(.*?)~~", "$1"),
        (r"\s+", " "),
    ]
    .into_iter()
    .map(|(pattern, replacement)| {
        (
            BackrefRegex::new(pattern).expect("emphasis pattern is valid"),
            replacement,
        )
    })
    .collect()
});

fn unix_newlines(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

pub fn split_yaml_frontmatter(markdown: &str) -> (Option<String>, String) {
    let text = unix_newlines(markdown);
    let end = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
        .map(|index| index + 9);
    match end {
        Some(end) => (Some(text[..end].to_string()), text[end..].to_string()),
        None => (None, text.into_owned()),
    }
}

pub fn join_yaml_frontmatter(frontmatter: Option<&str>, body: &str) -> String {
    let frontmatter = frontmatter.map(str::trim_end).unwrap_or_default();
    if frontmatter.is_empty() {
        return body.to_string();
    }
    let content = body.trim_start_matches('\n');
    let gap = if content.len() < body.len() { "\n" } else { "" };
    format!("{frontmatter}\n{gap}{content}")
}

pub fn note_preview_content(text: &str) -> String {
    let (frontmatter, body) = split_yaml_frontmatter(text);
    let content = if frontmatter.is_some() {
        body.trim()
    } else {
        body.as_str()
    };
    match content.match_indices('\n').nth(NOTE_PREVIEW_LINE_LIMIT - 1) {
        Some((end, _)) => format!("{}\n…", &content[..end]),
        None => content.to_string(),
    }
}

fn replace_all(text: &str, replacements: &Replacements) -> String {
    replacements
        .iter()
        .fold(text.to_string(), |text, (pattern, replacement)| {
            pattern.replace_all(&text, *replacement).into_owned()
        })
}

pub fn markdown_preview_snippet(markdown: &str, line_limit: usize) -> String {
    let (_, body) = split_yaml_frontmatter(markdown);
    let mut lines = Vec::new();
    let mut in_fence = false;
    for raw_line in body.split('\n') {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.is_empty() {
            continue;
        }
        let line = replace_all(trimmed, &PLAIN_LINE).trim().to_string();
        if line.is_empty() {
            continue;
        }
        lines.push(line);
        if lines.len() >= line_limit {
            break;
        }
    }
    lines.join(" ")
}

const CODE_OPEN: char = '\u{e000}';
const CODE_CLOSE: char = '\u{e001}';

fn set_code_aside(text: &str) -> (String, Vec<String>) {
    let mut spans = Vec::new();
    let text = INLINE_CODE.replace_all(text, |captures: &regex::Captures<'_>| {
        spans.push(captures[1].to_string());
        format!("{CODE_OPEN}{}{CODE_CLOSE}", spans.len() - 1)
    });
    (text.into_owned(), spans)
}

fn put_code_back(text: &str, spans: &[String]) -> String {
    let mut parts = text.split(CODE_OPEN);
    let mut whole = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let span = part.split_once(CODE_CLOSE).and_then(|(index, rest)| {
            let code = spans.get(index.parse::<usize>().ok()?)?;
            Some((code, rest))
        });
        match span {
            Some((code, rest)) => whole.extend([code.as_str(), rest]),
            None => whole.push_str(part),
        }
    }
    whole
}

fn start_of(line: &str) -> &str {
    let end = line.char_indices().nth(PREVIEW_LINE_LETTERS);
    end.map_or(line, |(end, _)| &line[..end])
}

pub fn inline_markdown_text(text: &str) -> String {
    let (text, code) = set_code_aside(text);
    let without_links = replace_all(&text, &INLINE_LINKS);
    let without_wiki_links =
        WIKI_LINK.replace_all(&without_links, |captures: &regex::Captures<'_>| {
            captures
                .get(2)
                .or_else(|| captures.get(1))
                .map(|label| label.as_str().trim().to_string())
                .unwrap_or_default()
        });
    let plain = apply_rules(start_of(&without_wiki_links), &EMPHASIS);
    put_code_back(&plain, &code).trim().to_string()
}
