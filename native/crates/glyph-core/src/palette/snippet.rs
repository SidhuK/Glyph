use std::ops::Range;
use std::sync::LazyLock;

use fancy_regex::Regex;

const ESCAPE: char = '\u{1b}';
const MATCH_START: char = '\u{1c}';
const MATCH_END: char = '\u{1d}';

const MARKDOWN_RULES: [(&str, &str); 20] = [
    (r"!?\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", "$1"),
    (r"!?\[\[|\]\]", ""),
    (r"!?\[([^\]]*)\]\([^)]*\)", "$1"),
    (r"\[![\w-]+\][+-]?", ""),
    (r"(^|[\s…])(?:[-*+]\s+)?\[[ xX]\](?=\s|$)", "${1}·"),
    (r"(^|[\s…])#{1,6}(?=\s|$)", "${1}·"),
    (r"(^|[\s…])>(?=\s|$)", "$1"),
    (r"\|?(?:\s*:?-{3,}:?\s*\|)+(?:\s*:?-{3,}:?)?", " "),
    (r"(^|[\s…])(?:-{3,}|\*{3,}|_{3,})(?=\s|$)", "$1"),
    (r"(^|\s)\|(?=\s|$)", "$1"),
    (r"^(…?\s*)[-*+](?=\s)", "$1"),
    (r"(\s)[-*+](?=\s)", "${1}·"),
    (r"\*\*|__|~~|`", ""),
    (r"(^|[\s(])==(?=[^\s=])", "$1"),
    (r"([^\s=])==(?=$|[\s).,;:!?])", "$1"),
    (r"(^|[\s(])[*_](?=[^\s*_])", "$1"),
    (r"([^\s*_])[*_](?=$|[\s).,;:!?])", "$1"),
    (r"\s{2,}", " "),
    (r"·(?:\s*·)+", "·"),
    (r"^(…?)\s*(?:·\s*)?", "$1"),
];

static RULES: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    MARKDOWN_RULES
        .iter()
        .map(|(pattern, replacement)| {
            let pattern = Regex::new(pattern).expect("snippet rule compiles");
            (pattern, *replacement)
        })
        .collect()
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetPart {
    pub text: String,
    pub is_match: bool,
}

fn strip_markdown(snippet: &str) -> String {
    let text = RULES
        .iter()
        .fold(snippet.to_string(), |text, (pattern, replacement)| {
            pattern.replace_all(&text, *replacement).into_owned()
        });
    let text = text.trim_end();
    text.strip_suffix('·').unwrap_or(text).trim().to_string()
}

pub fn snippet_parts(snippet: &str) -> Vec<SnippetPart> {
    let source = strip_markdown(snippet);
    let mut parts: Vec<SnippetPart> = Vec::new();
    let mut is_match = false;
    let mut chars = source.chars();
    while let Some(next) = chars.next() {
        let letter = match next {
            MATCH_START => {
                is_match = true;
                continue;
            }
            MATCH_END => {
                is_match = false;
                continue;
            }
            ESCAPE => chars.next().unwrap_or(ESCAPE),
            letter => letter,
        };
        match parts.last_mut() {
            Some(part) if part.is_match == is_match => part.text.push(letter),
            _ => parts.push(SnippetPart {
                text: letter.to_string(),
                is_match,
            }),
        }
    }
    parts
}

fn word_start(label: &str, word: &str) -> Option<usize> {
    let is_boundary = |start: usize| {
        let before = label[..start].chars().next_back();
        before.is_none_or(|letter| letter.is_whitespace() || "-_/.(".contains(letter))
    };
    let mut starts = label.match_indices(word).map(|(start, _)| start);
    starts
        .find(|start| is_boundary(*start))
        .or_else(|| label.find(word))
}

pub fn label_matches(label: &str, query: &str) -> Vec<Range<usize>> {
    let lower = label.to_lowercase();
    if lower.len() != label.len() {
        return Vec::new();
    }
    let mut ranges: Vec<Range<usize>> = query
        .to_lowercase()
        .split_whitespace()
        .filter_map(|word| {
            let start = word_start(&lower, word)?;
            let end = start + word.len();
            (label.is_char_boundary(start) && label.is_char_boundary(end)).then_some(start..end)
        })
        .collect();
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(snippet: &str) -> String {
        snippet_parts(snippet)
            .into_iter()
            .map(|part| part.text)
            .collect()
    }

    #[test]
    fn drops_markdown_and_keeps_the_words() {
        assert_eq!(
            plain("## Plan - [ ] Ship **it** - [x] Call [[People/Ana|Ana]]"),
            "Plan · Ship it · Call Ana"
        );
        assert_eq!(
            plain("…> quoted ==mark== and a == b"),
            "…quoted mark and a == b"
        );
        assert_eq!(plain("| A | B | --- | --- | 1 | 2 |"), "A B 1 2");
        assert_eq!(
            plain("[!note] See [docs](https://x.y) _now_"),
            "See docs now"
        );
    }

    #[test]
    fn marks_the_found_words() {
        let parts = snippet_parts("a \u{1c}hit\u{1d} \u{1b}\u{1c}");
        let marked: Vec<(&str, bool)> = parts
            .iter()
            .map(|part| (part.text.as_str(), part.is_match))
            .collect();
        assert_eq!(marked, [("a ", false), ("hit", true), (" \u{1c}", false)]);
    }

    #[test]
    fn label_matches_prefer_word_starts_and_merge() {
        let only = |label, query| match label_matches(label, query).as_slice() {
            [range] => Some(range.clone()),
            _ => None,
        };
        assert_eq!(only("Reopen open", "open"), Some(7..11));
        assert_eq!(only("Reopened", "open"), Some(2..6));
        assert_eq!(only("New note", "new new n"), Some(0..3));
        assert!(label_matches("New", "x").is_empty());
    }
}
