use std::{ops::Range, sync::LazyLock};

use glyph_core::note_text::{DiffSegment, DiffSegmentKind};
use regex::Regex;

static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\*\*(?P<bold>.+?)\*\*|\[\[(?P<wiki>[^\]|]+)(?:\|(?P<alias>[^\]]+))?\]\]|\[(?P<link>[^\]]+)\]\([^)]*\)|\*(?P<emphasis>[^*\s][^*]*)\*)",
    )
    .expect("inline markup pattern is valid")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineStyle {
    Plain,
    Code,
    Bold,
    Emphasis,
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineRun {
    pub range: Range<usize>,
    pub style: InlineStyle,
    pub mark: DiffSegmentKind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineText {
    pub text: String,
    pub runs: Vec<InlineRun>,
}

struct Markup {
    whole: usize,
    inner: Range<usize>,
    style: InlineStyle,
}

fn code_at(text: &str) -> Option<Markup> {
    let ticks = text.bytes().take_while(|byte| *byte == b'`').count();
    if ticks == 0 {
        return None;
    }
    let fence = &text[..ticks];
    let first = text[ticks..].chars().next()?;
    let from = ticks + first.len_utf8();
    let close = from + text[from..].find(fence)?;
    let inner = &text[ticks..close];
    let start = ticks + usize::from(inner.len() > 1 && inner.starts_with(' '));
    let end = close - usize::from(close > start + 1 && inner.ends_with(' '));
    Some(Markup {
        whole: close + ticks,
        inner: start..end,
        style: InlineStyle::Code,
    })
}

fn is_word_or_star(letter: Option<char>) -> bool {
    letter.is_some_and(|letter| letter == '*' || letter == '_' || letter.is_ascii_alphanumeric())
}

fn markup_at(text: &str, before: Option<char>) -> Option<Markup> {
    if !text.starts_with(['`', '*', '[']) {
        return None;
    }
    if let Some(code) = code_at(text) {
        return Some(code);
    }
    let found = MARKUP.captures(text)?;
    let whole = found.get(0)?.end();
    let part = |name| found.name(name).map(|part| part.range());
    let (inner, style) = if let Some(inner) = part("bold") {
        (inner, InlineStyle::Bold)
    } else if let Some(inner) = part("emphasis") {
        if is_word_or_star(before) || is_word_or_star(text[whole..].chars().next()) {
            return None;
        }
        (inner, InlineStyle::Emphasis)
    } else {
        let inner = part("link").or(part("alias")).or(part("wiki"))?;
        (inner, InlineStyle::Link)
    };
    Some(Markup {
        whole,
        inner,
        style,
    })
}

impl InlineText {
    pub fn plain(segments: &[DiffSegment]) -> String {
        segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }

    pub fn of(segments: &[DiffSegment], is_marked: bool) -> Self {
        let source = Self::plain(segments);
        let mut shown = Self::default();
        let mut push = |range: Range<usize>, style| {
            let mut offset = 0;
            for segment in segments {
                let from = range.start.max(offset);
                offset += segment.text.len();
                let to = range.end.min(offset);
                if from < to {
                    let mark = match is_marked {
                        true => segment.kind,
                        false => DiffSegmentKind::Same,
                    };
                    shown.push(&source[from..to], style, mark);
                }
            }
        };
        let (mut cursor, mut position, mut before) = (0, 0, None);
        while let Some(letter) = source[position..].chars().next() {
            match markup_at(&source[position..], before) {
                Some(markup) => {
                    push(cursor..position, InlineStyle::Plain);
                    let inner = position + markup.inner.start..position + markup.inner.end;
                    push(inner, markup.style);
                    position += markup.whole;
                    cursor = position;
                    before = source[..position].chars().next_back();
                }
                None => {
                    position += letter.len_utf8();
                    before = Some(letter);
                }
            }
        }
        push(cursor..source.len(), InlineStyle::Plain);
        shown
    }

    fn push(&mut self, text: &str, style: InlineStyle, mark: DiffSegmentKind) {
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        match self.runs.last_mut() {
            Some(last) if last.style == style && last.mark == mark => last.range.end = end,
            _ => self.runs.push(InlineRun {
                range: start..end,
                style,
                mark,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(kind: DiffSegmentKind, text: &str) -> DiffSegment {
        DiffSegment {
            kind,
            text: text.into(),
        }
    }

    fn styles(source: &str) -> (String, Vec<InlineStyle>) {
        let shown = InlineText::of(&[segment(DiffSegmentKind::Same, source)], true);
        let styles = shown.runs.iter().map(|run| run.style).collect();
        (shown.text, styles)
    }

    #[test]
    fn markup_is_drawn_without_its_marks() {
        use InlineStyle::{Bold, Code, Emphasis, Link, Plain};
        let cases = [
            ("a **b** c", "a b c", vec![Plain, Bold, Plain]),
            ("`` a`b ``", "a`b", vec![Code]),
            ("[[Note|shown]]", "shown", vec![Link]),
            ("[[Note]] and [x](y)", "Note and x", vec![Link, Plain, Link]),
            ("an *aside*.", "an aside.", vec![Plain, Emphasis, Plain]),
            ("2*3*4 and * x *", "2*3*4 and * x *", vec![Plain]),
            ("`open", "`open", vec![Plain]),
            ("é **ü**", "é ü", vec![Plain, Bold]),
        ];
        for (source, text, expected) in cases {
            assert_eq!(styles(source), (text.to_owned(), expected), "{source}");
        }
    }

    #[test]
    fn changed_words_are_marked_inside_bold_text() {
        use DiffSegmentKind::{Add, Delete, Same};
        let segments = [
            segment(Same, "**one "),
            segment(Delete, "two"),
            segment(Add, "three"),
            segment(Same, "**"),
        ];
        let shown = InlineText::of(&segments, true);
        assert_eq!(shown.text, "one twothree");
        let marks: Vec<_> = shown.runs.iter().map(|run| run.mark).collect();
        assert_eq!(marks, [Same, Delete, Add]);
        assert!(shown.runs.iter().all(|run| run.style == InlineStyle::Bold));
    }
}
