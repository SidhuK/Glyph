use std::ops::Range;

use chrono::NaiveDate;

use super::natural_date::parse_natural_date;
use crate::note_properties::tags::{inline_tag_pattern, is_hex_color_code};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAddTokenKind {
    Due(NaiveDate),
    Priority(u8),
    Tag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickAddToken {
    pub kind: QuickAddTokenKind,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickAddDraft {
    pub title: String,
    pub due: Option<NaiveDate>,
    pub priority: Option<u8>,
    pub tokens: Vec<QuickAddToken>,
    pub has_name: bool,
}

fn word_ranges(input: &str) -> Vec<Range<usize>> {
    let start = input.as_ptr() as usize;
    input
        .split_whitespace()
        .map(|word| {
            let from = word.as_ptr() as usize - start;
            from..from + word.len()
        })
        .collect()
}

fn last_due(input: &str, words: &[Range<usize>], today: NaiveDate) -> Option<QuickAddToken> {
    let due = |range: Range<usize>| {
        parse_natural_date(&input[range.clone()], today).map(|date| QuickAddToken {
            kind: QuickAddTokenKind::Due(date),
            range,
        })
    };
    let mut latest = None;
    let mut index = 0;
    while let Some(word) = words.get(index) {
        let pair = words
            .get(index + 1)
            .and_then(|next| due(word.start..next.end));
        index += if pair.is_some() { 2 } else { 1 };
        latest = pair.or_else(|| due(word.clone())).or(latest);
    }
    latest
}

fn last_priority(input: &str, words: &[Range<usize>]) -> Option<QuickAddToken> {
    words.iter().rev().find_map(|range| {
        let word = &input[range.clone()];
        let is_mark = word.len() <= 4 && word.bytes().all(|byte| byte == b'!');
        is_mark.then(|| QuickAddToken {
            kind: QuickAddTokenKind::Priority(word.len() as u8),
            range: range.clone(),
        })
    })
}

fn tags(input: &str) -> impl Iterator<Item = QuickAddToken> + '_ {
    inline_tag_pattern()
        .captures_iter(input)
        .filter_map(|found| found.get(2))
        .filter(|name| !is_hex_color_code(name.as_str()))
        .map(|name| QuickAddToken {
            kind: QuickAddTokenKind::Tag,
            range: name.start() - 1..name.end(),
        })
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn without(input: &str, ranges: &[Range<usize>]) -> String {
    let mut rest = String::with_capacity(input.len());
    let mut cursor = 0;
    for range in ranges {
        rest.push_str(&input[cursor..range.start]);
        rest.push(' ');
        cursor = range.end;
    }
    rest.push_str(&input[cursor..]);
    collapsed(&rest)
}

pub fn parse_quick_add(input: &str, today: NaiveDate) -> QuickAddDraft {
    let words = word_ranges(input);
    let due = last_due(input, &words, today);
    let priority = last_priority(input, &words);
    let mut fields: Vec<QuickAddToken> = [due, priority].into_iter().flatten().collect();
    fields.sort_by_key(|token| token.range.start);
    let mut tokens: Vec<QuickAddToken> = fields.iter().cloned().chain(tags(input)).collect();
    tokens.sort_by_key(|token| token.range.start);
    let ranges = |tokens: &[QuickAddToken]| -> Vec<Range<usize>> {
        tokens.iter().map(|token| token.range.clone()).collect()
    };
    QuickAddDraft {
        title: without(input, &ranges(&fields)),
        due: fields.iter().find_map(|token| match token.kind {
            QuickAddTokenKind::Due(date) => Some(date),
            _ => None,
        }),
        priority: fields.iter().find_map(|token| match token.kind {
            QuickAddTokenKind::Priority(priority) => Some(priority),
            _ => None,
        }),
        has_name: !without(input, &ranges(&tokens)).is_empty(),
        tokens,
    }
}

pub fn without_token(input: &str, token: &QuickAddToken) -> String {
    let joined = format!(
        "{}{}",
        &input[..token.range.start],
        &input[token.range.end..]
    );
    let mut result = String::with_capacity(joined.len());
    let mut rest = joined.trim_start();
    while let Some(start) = rest.find(char::is_whitespace) {
        let (word, tail) = rest.split_at(start);
        result.push_str(word);
        let next = tail.trim_start();
        let gap = &tail[..tail.len() - next.len()];
        result.push_str(if gap.chars().count() > 1 { " " } else { gap });
        rest = next;
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::{iso_date, parse_iso_date};

    fn parse(input: &str) -> QuickAddDraft {
        parse_quick_add(input, parse_iso_date("2026-08-19").unwrap())
    }

    #[test]
    fn pulls_the_date_and_priority_out_of_the_title() {
        let draft = parse("Pay rent tomorrow !! #home today or next week");
        assert_eq!(draft.title, "Pay rent tomorrow #home today or");
        assert_eq!(draft.due.map(iso_date).as_deref(), Some("2026-08-24"));
        assert_eq!(draft.priority, Some(2));
        assert_eq!(
            draft
                .tokens
                .iter()
                .map(|token| token.kind)
                .collect::<Vec<_>>(),
            [
                QuickAddTokenKind::Priority(2),
                QuickAddTokenKind::Tag,
                QuickAddTokenKind::Due(parse_iso_date("2026-08-24").unwrap()),
            ]
        );
        assert!(draft.has_name);
    }

    #[test]
    fn only_tags_and_marks_do_not_make_a_name() {
        assert!(!parse("#home !! today").has_name);
        assert!(!parse("  ").has_name);
        assert!(parse("#ff0011 swatch").tokens.is_empty());
        assert_eq!(parse("wow !!!!!").priority, None);
    }

    #[test]
    fn removing_a_token_closes_the_gap() {
        let input = "Zażółć tomorrow now ";
        let draft = parse(input);
        assert_eq!(without_token(input, &draft.tokens[0]), "Zażółć now ");
        let leading = "today plan";
        assert_eq!(without_token(leading, &parse(leading).tokens[0]), "plan");
    }
}
