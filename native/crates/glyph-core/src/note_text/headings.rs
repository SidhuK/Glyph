use std::collections::HashMap;
use std::sync::LazyLock;

use percent_encoding::percent_decode_str;
use regex::Regex;

use super::code_fence::CodeFenceTracker;
use super::preview::count_words;

const WORDS_PER_MINUTE: usize = 200;

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("heading pattern compiles")
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(#{1,6})[\t ]+(.+?)[\t ]*#*[\t ]*$"));
static NOT_IN_SLUG: LazyLock<Regex> = LazyLock::new(|| pattern(r"[^\p{L}\p{N}_\s-]"));
static SLUG_GAP: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\s-]+"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteHeading {
    pub level: u8,
    pub text: String,
    pub slug: String,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteStats {
    pub words: usize,
    pub characters: usize,
    pub lines: usize,
}

impl NoteStats {
    pub fn of(markdown: &str, body: &str) -> Self {
        Self {
            words: count_words(body),
            characters: body.chars().count(),
            lines: if markdown.is_empty() {
                0
            } else {
                markdown.split('\n').count()
            },
        }
    }

    pub fn reading_seconds(&self) -> usize {
        (self.words * 60).div_ceil(WORDS_PER_MINUTE)
    }

    pub fn reading_time(&self) -> String {
        let seconds = self.reading_seconds();
        match (seconds / 60, seconds % 60) {
            (0, seconds) => format!("{seconds}s"),
            (minutes, 0) => format!("{minutes}m"),
            (minutes, seconds) => format!("{minutes}m {seconds}s"),
        }
    }
}

pub fn heading_slug(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    let kept = NOT_IN_SLUG.replace_all(&lower, "");
    SLUG_GAP
        .replace_all(&kept, "-")
        .trim_matches('-')
        .to_string()
}

pub fn note_headings(markdown: &str) -> Vec<NoteHeading> {
    let mut headings = Vec::new();
    let mut slugs: HashMap<String, usize> = HashMap::new();
    let mut fence = CodeFenceTracker::default();
    let mut offset = 0;
    for raw in markdown.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let line = raw.trim_end_matches(['\n', '\r']);
        if fence.is_code_line(line) {
            continue;
        }
        let Some(found) = HEADING.captures(line) else {
            continue;
        };
        let text = found[2].trim().to_string();
        let slug = heading_slug(&text);
        let seen = slugs.entry(slug.clone()).or_default();
        let unique = if *seen == 0 {
            slug
        } else {
            format!("{slug}-{seen}")
        };
        *seen += 1;
        headings.push(NoteHeading {
            level: found[1].len() as u8,
            text,
            slug: unique,
            offset: start,
        });
    }
    headings
}

pub fn heading_for_anchor<'a>(
    headings: &'a [NoteHeading],
    anchor: &str,
) -> Option<&'a NoteHeading> {
    let anchor = anchor.trim();
    let anchor = anchor.strip_prefix('#').unwrap_or(anchor);
    let decoded = percent_decode_str(anchor)
        .decode_utf8()
        .map_or_else(|_| anchor.to_string(), |text| text.into_owned());
    let wanted = decoded.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    headings
        .iter()
        .find(|heading| heading.slug == wanted)
        .or_else(|| {
            headings
                .iter()
                .find(|heading| heading.text.to_lowercase() == wanted)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_headings_get_their_own_slugs() {
        let markdown = "# Heading 1\r\ntext\n## Été, c'est! ##\n```\n# code\n```\n# Heading 1\n";
        let headings = note_headings(markdown);
        let slugs: Vec<&str> = headings.iter().map(|found| found.slug.as_str()).collect();
        assert_eq!(slugs, ["heading-1", "été-cest", "heading-1-1"]);
        assert_eq!(headings[1].text, "Été, c'est!");
        assert!(markdown[headings[1].offset..].starts_with("## "));
        let find = |anchor| heading_for_anchor(&headings, anchor).map(|found| found.offset);
        assert_eq!(find("#Heading%201"), Some(0));
        assert_eq!(find("heading-1-1"), Some(headings[2].offset));
        assert_eq!(find("#"), None);
    }

    #[test]
    fn stats_describe_the_body() {
        let stats = NoteStats::of("---\na: b\n---\none two", "one two");
        assert_eq!((stats.words, stats.lines), (2, 4));
        assert_eq!(stats.reading_time(), "1s");
        let long = NoteStats {
            words: 450,
            ..stats
        };
        assert_eq!(long.reading_time(), "2m 15s");
    }
}
