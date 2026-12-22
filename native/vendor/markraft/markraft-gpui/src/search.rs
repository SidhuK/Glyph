//! Matching a find query against what the reader sees.
//!
//! A query matches the reading text, never the source: concealed delimiters
//! are absent and an atom reads as its label. Each hit is mapped back to the
//! document by [`ShownText::reading_match`]. No hit reaches from one textblock
//! into another, whatever a regular expression asks for.

use std::ops::Range;

use markraft_core::kind::reading::{ReadingMatch, ShownText};

use crate::word_boundary::{self, Intent};

/// What the find bar looks for, and how. Build one from [`FindQuery::plain`]
/// and the methods that set an option.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FindQuery {
    /// The text, or the pattern when [`FindQuery::regex`] is set. Empty finds
    /// nothing.
    pub text: String,
    /// Match letter case exactly. Otherwise case is folded per character.
    pub case_sensitive: bool,
    /// Match only where a hit starts and ends on the word boundaries a
    /// double-click selects by.
    pub whole_word: bool,
    /// Read [`FindQuery::text`] as a regular expression in the syntax of the
    /// `regex` crate.
    pub regex: bool,
}

impl FindQuery {
    /// `text` as plain text, with every option off.
    pub fn plain(text: impl Into<String>) -> FindQuery {
        FindQuery {
            text: text.into(),
            ..FindQuery::default()
        }
    }

    /// Match letter case exactly, or fold it.
    pub fn case_sensitive(mut self, on: bool) -> FindQuery {
        self.case_sensitive = on;
        self
    }

    /// Match whole words only, or anywhere.
    pub fn whole_word(mut self, on: bool) -> FindQuery {
        self.whole_word = on;
        self
    }

    /// Read the text as a regular expression, or as plain text.
    pub fn regex(mut self, on: bool) -> FindQuery {
        self.regex = on;
        self
    }
}

impl From<String> for FindQuery {
    fn from(text: String) -> FindQuery {
        FindQuery::plain(text)
    }
}

impl From<&str> for FindQuery {
    fn from(text: &str) -> FindQuery {
        FindQuery::plain(text)
    }
}

/// A pattern that does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Invalid;

/// One hit, and for a regular expression the text its groups matched, which a
/// replacement template refers to.
pub(crate) struct Found {
    pub(crate) hit: ReadingMatch,
    groups: Vec<Option<String>>,
    names: Vec<Option<String>>,
}

impl Found {
    /// `template` with `$1`, `${name}` and `$$` expanded from this hit's
    /// groups. A plain query has no groups, so its template stays as written.
    pub(crate) fn expand(&self, template: &str, regex: bool) -> String {
        if !regex {
            return template.to_owned();
        }
        expand(template, &self.groups, &self.names)
    }
}

/// Every hit of `query` in `shown`, in document order. An empty query finds
/// nothing; a pattern that does not compile is an error.
pub(crate) fn search(shown: &ShownText, query: &FindQuery) -> Result<Vec<Found>, Invalid> {
    if query.text.is_empty() {
        return Ok(Vec::new());
    }
    let text = shown.text();
    let pending = if query.regex {
        regex_hits(shown, query)?
    } else if query.case_sensitive {
        exact_hits(text, &query.text)
    } else {
        // Folding keeps its own character mapping (`İ` folds to two
        // characters), so the reading text answers for it.
        shown
            .mapped_matches(&query.text)
            .into_iter()
            .map(|hit| Pending {
                range: hit.shown.0,
                groups: Vec::new(),
                names: Vec::new(),
            })
            .collect()
    };
    let words = query.whole_word.then(|| Lines::new(text));
    Ok(pending
        .into_iter()
        .filter(|pending| {
            !shown.crosses_block(pending.range.clone())
                && words
                    .as_ref()
                    .is_none_or(|lines| lines.whole_word(pending.range.clone()))
        })
        .filter_map(|pending| {
            Some(Found {
                hit: shown.reading_match(pending.range)?,
                groups: pending.groups,
                names: pending.names,
            })
        })
        .collect())
}

fn compile(query: &FindQuery) -> Result<regex::Regex, Invalid> {
    regex::RegexBuilder::new(&query.text)
        .case_insensitive(!query.case_sensitive)
        .multi_line(true)
        .build()
        .map_err(|_| Invalid)
}

/// Hits for a regular expression, matched in one textblock at a time: a
/// match that ran on into the next block would be no hit, and would also
/// hide the hits it ran over. The text is in characters for the mapping and
/// in bytes for the expression, so every boundary is converted once.
fn regex_hits(shown: &ShownText, query: &FindQuery) -> Result<Vec<Pending>, Invalid> {
    let regex = compile(query)?;
    let text = shown.text();
    let chars = CharIndex::new(text);
    let names: Vec<Option<String>> = regex
        .capture_names()
        .map(|name| name.map(str::to_owned))
        .collect();
    let mut out = Vec::new();
    for block in shown.blocks() {
        let from = chars.byte(block.start);
        let block_text = &text[from..chars.byte(block.end)];
        for captures in regex.captures_iter(block_text) {
            let Some(whole) = captures.get(0) else {
                continue;
            };
            // An empty match selects nothing a replacement could stand in for.
            if whole.is_empty() {
                continue;
            }
            let range = chars.of(from + whole.start())..chars.of(from + whole.end());
            let groups = (0..captures.len())
                .map(|index| captures.get(index).map(|m| m.as_str().to_owned()))
                .collect();
            out.push(Pending {
                range,
                groups,
                names: names.clone(),
            });
        }
    }
    Ok(out)
}

/// Hits for plain text matched case for case.
fn exact_hits(text: &str, query: &str) -> Vec<Pending> {
    let chars = CharIndex::new(text);
    text.match_indices(query)
        .map(|(byte, matched)| Pending {
            range: chars.of(byte)..chars.of(byte + matched.len()),
            groups: Vec::new(),
            names: Vec::new(),
        })
        .collect()
}

/// A hit in reading-text characters, before it is mapped to the document.
struct Pending {
    range: Range<usize>,
    groups: Vec<Option<String>>,
    names: Vec<Option<String>>,
}

/// Character offsets for the byte offsets of one string.
struct CharIndex {
    /// The byte offset each character starts at, and the length at the end.
    starts: Vec<usize>,
}

impl CharIndex {
    fn new(text: &str) -> CharIndex {
        let mut starts: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
        starts.push(text.len());
        CharIndex { starts }
    }

    /// The character at `byte`, which must be a character boundary.
    fn of(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start < byte)
    }

    /// The byte character `index` starts at, or the length for the end.
    fn byte(&self, index: usize) -> usize {
        self.starts[index.min(self.starts.len() - 1)]
    }
}

/// The lines of the reading text, for word boundaries. A word never crosses
/// a line, and the platform reads boundaries one line at a time.
struct Lines<'a> {
    text: &'a str,
    /// The character each line starts at, and the byte it starts at.
    starts: Vec<(usize, usize)>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Lines<'a> {
        let mut starts = vec![(0, 0)];
        for (index, (byte, ch)) in text.char_indices().enumerate() {
            if ch == '\n' {
                starts.push((index + 1, byte + 1));
            }
        }
        Lines { text, starts }
    }

    /// Whether the characters `range` start where a word starts and end where
    /// one ends. A range over a line ending is never one word.
    fn whole_word(&self, range: Range<usize>) -> bool {
        let line = self
            .starts
            .partition_point(|(start, _)| *start <= range.start)
            - 1;
        let (first, byte) = self.starts[line];
        let end_byte = self
            .starts
            .get(line + 1)
            .map_or(self.text.len(), |(_, next)| next - 1);
        let text = &self.text[byte..end_byte];
        let (start, end) = (range.start - first, range.end - first);
        if end > text.chars().count() {
            return false;
        }
        let mut chars = text.chars();
        let before = start
            .checked_sub(1)
            .and_then(|index| text.chars().nth(index));
        let first = chars.nth(start);
        let last = if end - 1 == start {
            first
        } else {
            chars.nth(end - start - 2)
        };
        let after = chars.next();
        let (Some(first), Some(last)) = (first, last) else {
            return false;
        };
        // Most edges are settled by the two characters either side of them;
        // the platform's word breaker is asked only about the rest, as each
        // question builds its own text storage.
        let starts_word = edge(before, first).unwrap_or_else(|| {
            word_boundary::at(text, start, Intent::Pointer).is_some_and(|word| word.start == start)
        });
        starts_word
            && edge(after, last).unwrap_or_else(|| {
                word_boundary::at(text, end - 1, Intent::Pointer)
                    .is_some_and(|word| word.end == end)
            })
    }
}

/// Whether a word edge lies between `inside`, the hit's own character at one
/// end, and `outside`, the character next to it, where two characters are
/// enough to say: the end of the line or white space beside a character
/// that is not white space is an edge, and two ASCII letters or digits side
/// by side are one word. `None` leaves it to the word breaker.
fn edge(outside: Option<char>, inside: char) -> Option<bool> {
    if inside.is_whitespace() {
        return None;
    }
    match outside {
        None => Some(true),
        Some(outside) if outside.is_whitespace() => Some(true),
        Some(outside) if outside.is_ascii_alphanumeric() && inside.is_ascii_alphanumeric() => {
            Some(false)
        }
        Some(_) => None,
    }
}

/// `template` with each `$n`, `${n}`, `${name}` replaced by what that group
/// matched (nothing for a group that did not take part) and `$$` by `$`. A `$`
/// that names nothing stays as written.
fn expand(template: &str, groups: &[Option<String>], names: &[Option<String>]) -> String {
    let group = |name: &str| -> Option<&str> {
        let index = match name.parse::<usize>() {
            Ok(index) => index,
            Err(_) => names
                .iter()
                .position(|candidate| candidate.as_deref() == Some(name))?,
        };
        Some(groups.get(index)?.as_deref().unwrap_or(""))
    };
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            out.push('$');
            rest = tail;
            continue;
        }
        let (name, tail) = if let Some(braced) = after.strip_prefix('{') {
            match braced.find('}') {
                Some(close) => (&braced[..close], &braced[close + 1..]),
                None => ("", after),
            }
        } else {
            let digits = after
                .find(|ch: char| !ch.is_ascii_digit())
                .unwrap_or(after.len());
            (&after[..digits], &after[digits..])
        };
        match (!name.is_empty()).then(|| group(name)).flatten() {
            Some(value) => {
                out.push_str(value);
                rest = tail;
            }
            None => {
                out.push('$');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_template_expands_numbered_named_and_escaped_groups() {
        let groups = vec![Some("2026-12-18".to_owned()), Some("2026".to_owned()), None];
        let names = vec![None, Some("year".to_owned()), None];
        assert_eq!(expand("$1/${year}", &groups, &names), "2026/2026");
        assert_eq!(expand("[$2]", &groups, &names), "[]");
        assert_eq!(expand("$$1 costs $", &groups, &names), "$1 costs $");
        assert_eq!(
            expand("$9 ${nope} ${open", &groups, &names),
            "$9 ${nope} ${open"
        );
        assert_eq!(expand("${1}0", &groups, &names), "20260");
    }

    #[test]
    fn character_offsets_follow_multibyte_text() {
        let index = CharIndex::new("a中🙂b");
        assert_eq!(index.of(0), 0);
        assert_eq!(index.of(1), 1);
        assert_eq!(index.of(4), 2);
        assert_eq!(index.of(8), 3);
        assert_eq!(index.of(9), 4);
    }

    #[test]
    fn whole_words_are_read_line_by_line() {
        let lines = Lines::new("cat catalog\nconcat cat");
        assert!(lines.whole_word(0..3));
        assert!(!lines.whole_word(4..7));
        assert!(!lines.whole_word(12..15));
        assert!(!lines.whole_word(15..18));
        assert!(lines.whole_word(19..22));
        assert!(!lines.whole_word(8..15), "a range over a line ending");
    }

    #[test]
    fn an_edge_two_characters_settle_agrees_with_the_word_breaker() {
        for text in ["cat catalog concat cat", "a1 b2", "x  y", "end."] {
            let count = text.chars().count();
            for start in 0..count {
                let inside = text.chars().nth(start).unwrap();
                let before = start.checked_sub(1).and_then(|at| text.chars().nth(at));
                if let Some(quick) = edge(before, inside) {
                    let slow = word_boundary::at(text, start, Intent::Pointer)
                        .is_some_and(|word| word.start == start);
                    assert_eq!(quick, slow, "start of {start} in {text:?}");
                }
                let after = text.chars().nth(start + 1);
                if let Some(quick) = edge(after, inside) {
                    let slow = word_boundary::at(text, start, Intent::Pointer)
                        .is_some_and(|word| word.end == start + 1);
                    assert_eq!(quick, slow, "end of {start} in {text:?}");
                }
            }
        }
    }
}
