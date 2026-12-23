use fancy_regex::Regex as BackrefRegex;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const NOTE_PREVIEW_LINE_LIMIT: usize = 20;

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

pub fn inline_markdown_text(text: &str) -> String {
    let without_links = replace_all(text, &INLINE_LINKS);
    let without_wiki_links =
        WIKI_LINK.replace_all(&without_links, |captures: &regex::Captures<'_>| {
            captures
                .get(2)
                .or_else(|| captures.get(1))
                .map(|label| label.as_str().trim().to_string())
                .unwrap_or_default()
        });
    let without_code = INLINE_CODE.replace_all(&without_wiki_links, "$1");
    EMPHASIS
        .iter()
        .fold(without_code.into_owned(), |text, (pattern, replacement)| {
            pattern.replace_all(&text, *replacement).into_owned()
        })
        .trim()
        .to_string()
}
