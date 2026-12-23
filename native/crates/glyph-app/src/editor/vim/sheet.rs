use std::{borrow::Cow, ops::Range};

use unicode_segmentation::UnicodeSegmentation as _;

pub use crate::editor::raw::Spot;

pub struct Sheet<'a> {
    lines: Vec<Cow<'a, str>>,
    before: usize,
    after: usize,
    old: usize,
    pub cursor: Spot,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub lines: Range<usize>,
    pub text: Vec<String>,
}

pub fn width(text: &str) -> usize {
    text.chars().count()
}

pub fn byte_at(text: &str, column: usize) -> usize {
    text.char_indices()
        .nth(column)
        .map_or(text.len(), |(at, _)| at)
}

pub fn indent_of(text: &str) -> &str {
    &text[..text.len() - text.trim_start().len()]
}

impl<'a> Sheet<'a> {
    pub fn new(lines: impl Iterator<Item = &'a str>, cursor: Spot) -> Self {
        let mut lines: Vec<_> = lines.map(Cow::Borrowed).collect();
        if lines.is_empty() {
            lines.push(Cow::Borrowed(""));
        }
        let old = lines.len();
        Self {
            lines,
            before: old,
            after: old,
            old,
            cursor,
        }
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, index: usize) -> &str {
        self.lines.get(index).map_or("", |line| line)
    }

    pub fn letters(&self, index: usize) -> Vec<char> {
        self.line(index).chars().collect()
    }

    pub fn width(&self, index: usize) -> usize {
        width(self.line(index))
    }

    pub fn first_text(&self, index: usize) -> usize {
        let line = self.line(index);
        let inside = width(indent_of(line));
        inside.min(self.last_column(index))
    }

    fn graphemes(&self, index: usize) -> impl DoubleEndedIterator<Item = usize> {
        let mut column = 0;
        let starts: Vec<_> = self
            .line(index)
            .graphemes(true)
            .map(|cluster| {
                let start = column;
                column += width(cluster);
                start
            })
            .collect();
        starts.into_iter()
    }

    pub fn last_column(&self, index: usize) -> usize {
        self.graphemes(index).next_back().unwrap_or(0)
    }

    pub fn next_column(&self, spot: Spot) -> usize {
        let after = self.graphemes(spot.line).find(|at| *at > spot.column);
        after.unwrap_or_else(|| self.width(spot.line))
    }

    pub fn previous_column(&self, spot: Spot) -> usize {
        let before = self
            .graphemes(spot.line)
            .take_while(|at| *at < spot.column)
            .last();
        before.unwrap_or(0)
    }

    pub fn resting(&self, spot: Spot) -> Spot {
        let line = spot.line.min(self.len() - 1);
        let column = self.graphemes(line).take_while(|at| *at <= spot.column);
        Spot::new(line, column.last().unwrap_or(0))
    }

    pub fn inside(&self, spot: Spot) -> Spot {
        let line = spot.line.min(self.len() - 1);
        Spot::new(line, spot.column.min(self.width(line)))
    }

    pub fn end(&self) -> Spot {
        let last = self.len() - 1;
        Spot::new(last, self.width(last))
    }

    pub fn letter(&self, spot: Spot) -> Option<char> {
        self.line(spot.line).chars().nth(spot.column)
    }

    pub fn text(&self, from: Spot, to: Spot) -> String {
        if from.line == to.line {
            let line = self.line(from.line);
            let (start, end) = (byte_at(line, from.column), byte_at(line, to.column));
            return line[start..end.max(start)].to_owned();
        }
        let first = self.line(from.line);
        let mut text = first[byte_at(first, from.column)..].to_owned();
        for line in from.line + 1..to.line {
            text.push('\n');
            text.push_str(self.line(line));
        }
        let last = self.line(to.line);
        text.push('\n');
        text.push_str(&last[..byte_at(last, to.column)]);
        text
    }

    pub fn rewrite(&mut self, lines: Range<usize>, text: Vec<String>) {
        let kept = self.lines.len() - lines.end;
        self.before = self.before.min(lines.start);
        self.after = self.after.min(kept);
        self.lines.splice(lines, text.into_iter().map(Cow::Owned));
        if self.lines.is_empty() {
            self.lines.push(Cow::Owned(String::new()));
        }
    }

    pub fn cut(&mut self, from: Spot, to: Spot) {
        if from >= to {
            return;
        }
        let (first, last) = (self.line(from.line), self.line(to.line));
        let joined = [
            &first[..byte_at(first, from.column)],
            &last[byte_at(last, to.column)..],
        ]
        .concat();
        self.rewrite(from.line..to.line + 1, vec![joined]);
    }

    pub fn put(&mut self, spot: Spot, text: &str) -> Spot {
        let line = self.line(spot.line);
        let (head, tail) = line.split_at(byte_at(line, spot.column));
        let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        let added = lines.len() - 1;
        let last = width(&lines[added]);
        let end = match added {
            0 => Spot::new(spot.line, spot.column + last),
            added => Spot::new(spot.line + added, last),
        };
        lines[0].insert_str(0, head);
        lines[added].push_str(tail);
        self.rewrite(spot.line..spot.line + 1, lines);
        end
    }

    pub fn change(&self) -> Option<Rewrite> {
        if self.before == self.old && self.after == self.old && self.lines.len() == self.old {
            return None;
        }
        let shorter = self.old.min(self.lines.len());
        let mut before = self.before.min(shorter);
        let mut after = self.after.min(shorter - before);
        if before + after == shorter {
            match before {
                0 => after = after.saturating_sub(1),
                _ => before -= 1,
            }
        }
        let text = &self.lines[before..self.lines.len() - after];
        Some(Rewrite {
            lines: before..self.old - after,
            text: text.iter().map(|line| line.to_string()).collect(),
        })
    }
}
