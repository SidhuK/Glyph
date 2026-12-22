use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};

use super::{
    extras,
    marks::{Edge, Marked, Quiet, RawCode, RawLine, RawMark, RowPart},
};
use crate::editor::present::CalloutKind;

#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub lines: Vec<RawLine>,
    pub marks: Vec<Marked>,
    pub quiet: Vec<Quiet>,
    pub codes: Vec<RawCode>,
    starts: Vec<usize>,
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_WIKILINKS
}

fn line_starts(text: &str) -> Vec<usize> {
    let breaks = text.bytes().enumerate();
    let after = breaks.filter_map(|(at, byte)| (byte == b'\n').then_some(at + 1));
    std::iter::once(0).chain(after).collect()
}

fn leading(text: &str, wanted: impl Fn(char) -> bool) -> usize {
    text.find(|letter| !wanted(letter)).unwrap_or(text.len())
}

impl Scan {
    pub fn of(text: &str) -> Self {
        let starts = line_starts(text);
        let mut scan = Self {
            lines: vec![RawLine::Text; starts.len()],
            starts,
            ..Self::default()
        };
        let body = extras::front_matter(&mut scan, text);
        let events = Parser::new_ext(&text[body..], options()).into_offset_iter();
        let mut cells = Vec::new();
        for (event, bytes) in events {
            scan.read(
                text,
                event,
                body + bytes.start..body + bytes.end,
                &mut cells,
            );
        }
        scan.sort();
        let first = scan.line_at(body.min(text.len()));
        extras::glyph_marks(&mut scan, text, first);
        scan.sort();
        scan
    }

    fn sort(&mut self) {
        self.marks
            .sort_by_key(|marked| (marked.bytes.start, usize::MAX - marked.bytes.end));
        self.quiet.sort_by_key(|quiet| quiet.bytes.start);
    }

    pub fn line_at(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start <= byte) - 1
    }

    pub fn bytes_of(&self, line: usize, text: &str) -> Range<usize> {
        let start = self.starts[line];
        let next = self.starts.get(line + 1).map(|next| next - 1);
        start..next.unwrap_or(text.len())
    }

    pub fn mark(&mut self, bytes: Range<usize>, mark: RawMark) {
        if bytes.is_empty() {
            return;
        }
        for line in self.line_at(bytes.start)..self.line_at(bytes.end - 1) + 1 {
            let start = self.starts[line].max(bytes.start);
            let next = self.starts.get(line + 1).map(|next| next - 1);
            let end = next.unwrap_or(bytes.end).min(bytes.end);
            if start < end {
                self.marks.push(Marked {
                    bytes: start..end,
                    mark,
                });
            }
        }
    }

    pub fn hush(&mut self, bytes: Range<usize>, owner: &Range<usize>) {
        if !bytes.is_empty() {
            self.quiet.push(Quiet {
                bytes,
                owner: owner.clone(),
                bullet: false,
            });
        }
    }

    pub fn marks_in(&self, bytes: &Range<usize>) -> &[Marked] {
        let from = (self.marks).partition_point(|marked| marked.bytes.start < bytes.start);
        let to = (self.marks).partition_point(|marked| marked.bytes.start < bytes.end);
        &self.marks[from..to]
    }

    pub fn quiet_in(&self, bytes: &Range<usize>) -> &[Quiet] {
        let from = (self.quiet).partition_point(|quiet| quiet.bytes.start < bytes.start);
        let to = (self.quiet).partition_point(|quiet| quiet.bytes.start < bytes.end);
        &self.quiet[from..to]
    }

    fn lines_of(&self, text: &str, bytes: &Range<usize>) -> Range<usize> {
        let trimmed = text[bytes.clone()].trim_end_matches('\n').len();
        let first = self.line_at(bytes.start);
        first..self.line_at(bytes.start + trimmed.saturating_sub(1)) + 1
    }

    fn read(&mut self, text: &str, event: Event<'_>, bytes: Range<usize>, cells: &mut Vec<usize>) {
        let source = &text[bytes.clone()];
        match event {
            Event::Start(tag) => self.open(text, tag, bytes, cells),
            Event::End(TagEnd::Table) => cells.clear(),
            Event::Code(_) => {
                let ticks = leading(source, |letter| letter == '`');
                self.wrapped(&bytes, ticks, RawMark::Code);
            }
            Event::InlineMath(_) | Event::DisplayMath(_) => self.mark(bytes, RawMark::Math),
            Event::TaskListMarker(done) => {
                let line = self.line_at(bytes.start);
                let rest = bytes.end..self.bytes_of(line, text).end;
                self.mark(bytes, RawMark::Task(done));
                if done {
                    self.mark(rest, RawMark::DoneText);
                }
            }
            Event::Rule => {
                let line = self.line_at(bytes.start);
                self.lines[line] = RawLine::Rule;
                let end = bytes.start + source.trim_end().len();
                self.mark(bytes.start..end, RawMark::Syntax);
                self.hush(bytes.start..end, &(bytes.start..end));
            }
            _ => {}
        }
    }

    fn wrapped(&mut self, bytes: &Range<usize>, width: usize, mark: RawMark) {
        let (open, close) = (
            bytes.start..bytes.start + width,
            bytes.end.saturating_sub(width)..bytes.end,
        );
        match mark {
            RawMark::Strong => self.mark(bytes.clone(), mark),
            RawMark::Code => {
                self.mark(open.clone(), RawMark::Syntax);
                self.mark(open.end..close.start, mark);
                self.mark(close.clone(), RawMark::Syntax);
            }
            _ => {
                self.mark(bytes.clone(), mark);
                self.mark(open.clone(), RawMark::Syntax);
                self.mark(close.clone(), RawMark::Syntax);
            }
        }
        self.hush(open, bytes);
        self.hush(close, bytes);
    }

    fn open(&mut self, text: &str, tag: Tag<'_>, bytes: Range<usize>, cells: &mut Vec<usize>) {
        let source = &text[bytes.clone()];
        match tag {
            Tag::Heading { level, .. } => self.heading(text, level as usize, bytes),
            Tag::BlockQuote(_) => self.quote(text, bytes),
            Tag::CodeBlock(kind) => self.code_block(text, kind, bytes),
            Tag::Item => {
                let digits = leading(source, |letter| letter.is_ascii_digit());
                let marker = bytes.start..bytes.start + digits + 1;
                self.mark(marker.clone(), RawMark::Syntax);
                if digits == 0 {
                    let line = self.line_at(bytes.start);
                    let end = self.bytes_of(line, text).end;
                    self.quiet.push(Quiet {
                        bytes: marker,
                        owner: bytes.start..end,
                        bullet: true,
                    });
                }
            }
            Tag::Emphasis => self.wrapped(&bytes, 1, RawMark::Emphasis),
            Tag::Strong => self.wrapped(&bytes, 2, RawMark::Strong),
            Tag::Strikethrough => {
                let width = leading(source, |letter| letter == '~').min(2);
                self.wrapped(&bytes, width, RawMark::Strike);
            }
            Tag::Link { link_type, .. } => self.link(source, link_type, bytes),
            Tag::Image { link_type, .. } => match link_type {
                LinkType::WikiLink { .. } => self.mark(bytes, RawMark::Wiki { embed: true }),
                _ => self.mark(bytes, RawMark::Link),
            },
            Tag::Table(_) => self.table(text, bytes, cells),
            _ => {}
        }
    }

    fn heading(&mut self, text: &str, level: usize, bytes: Range<usize>) {
        let lines = self.lines_of(text, &bytes);
        for line in lines.clone() {
            self.lines[line] = RawLine::Heading(level - 1);
        }
        let first = self.bytes_of(lines.start, text);
        let own = bytes.start..first.end.min(bytes.end);
        let hashes = leading(&text[own.clone()], |letter| letter == '#');
        if hashes > 0 {
            let after = &text[own.start + hashes..own.end];
            let gap = leading(after, |letter| matches!(letter, ' ' | '\t'));
            self.mark(own.start..own.start + hashes, RawMark::HeadingMark(level));
            self.hush(own.start..own.start + hashes + gap, &own);
        } else if lines.len() > 1 {
            let underline = self.bytes_of(lines.end - 1, text);
            self.mark(underline, RawMark::HeadingMark(level));
        }
    }

    fn quote(&mut self, text: &str, bytes: Range<usize>) {
        let lines = self.lines_of(text, &bytes);
        let title = &text[bytes.start..self.bytes_of(lines.start, text).end];
        let callout = extras::callout(title);
        for line in lines.clone() {
            let own = self.bytes_of(line, text);
            let marks = leading(&text[own.clone()], |letter| matches!(letter, '>' | ' '));
            if !matches!(self.lines[line], RawLine::Quote { .. }) || callout.is_some() {
                self.lines[line] = RawLine::Quote {
                    callout: callout.as_ref().map(|(kind, _)| *kind),
                    edge: Edge::of(line, &lines),
                };
            }
            let marker = own.start..own.start + marks;
            self.mark(marker.clone(), RawMark::Syntax);
            self.hush(marker, &bytes);
        }
        if let Some((kind, label)) = callout {
            let label = bytes.start + label.start..bytes.start + label.end;
            self.mark(label, RawMark::CalloutMark(kind));
        }
    }

    fn code_block(&mut self, text: &str, kind: CodeBlockKind<'_>, bytes: Range<usize>) {
        let lines = self.lines_of(text, &bytes);
        let block = self.codes.len();
        for line in lines.clone() {
            let edge = Edge::of(line, &lines);
            self.lines[line] = RawLine::Code { block, edge };
        }
        let CodeBlockKind::Fenced(info) = kind else {
            let all = self.bytes_of(lines.start, text).start..bytes.end;
            self.codes.push(RawCode {
                language: String::new(),
                first_line: lines.start,
                bytes: all,
            });
            return;
        };
        let language = info.split_whitespace().next().unwrap_or_default();
        let inner = lines.start + 1..(lines.end - 1).max(lines.start + 1);
        let inside = match inner.is_empty() {
            true => bytes.end..bytes.end,
            false => self.bytes_of(inner.start, text).start..self.bytes_of(inner.end - 1, text).end,
        };
        self.codes.push(RawCode {
            language: language.to_owned(),
            first_line: inner.start,
            bytes: inside,
        });
        for line in [lines.start, lines.end - 1] {
            let own = self.bytes_of(line, text);
            let fence = text[own.clone()].trim_start_matches([' ', '>', '\t']);
            if fence.starts_with("```") || fence.starts_with("~~~") {
                self.mark(own, RawMark::Fence);
            }
        }
    }

    fn link(&mut self, source: &str, kind: LinkType, bytes: Range<usize>) {
        match kind {
            LinkType::WikiLink { has_pothole } => {
                self.mark(bytes.clone(), RawMark::Wiki { embed: false });
                let label = match source.find('|').filter(|_| has_pothole) {
                    Some(bar) => bar + 1,
                    None => 2,
                };
                self.hush(bytes.start..bytes.start + label, &bytes);
                self.hush(bytes.end - 2..bytes.end, &bytes);
            }
            LinkType::Autolink | LinkType::Email => {
                self.mark(bytes.clone(), RawMark::BareLink);
                self.hush(bytes.start..bytes.start + 1, &bytes);
                self.hush(bytes.end - 1..bytes.end, &bytes);
            }
            LinkType::Inline => {
                self.mark(bytes.clone(), RawMark::Link);
                let Some(middle) = source.rfind("](") else {
                    return;
                };
                let address = bytes.start + middle + 2..bytes.end - 1;
                self.mark(address, RawMark::Address);
                if middle > 1 && !source.contains('\n') {
                    self.hush(bytes.start..bytes.start + 1, &bytes);
                    self.hush(bytes.start + middle..bytes.end, &bytes);
                }
            }
            _ => self.mark(bytes, RawMark::Link),
        }
    }

    fn table(&mut self, text: &str, bytes: Range<usize>, cells: &mut Vec<usize>) {
        let lines = self.lines_of(text, &bytes);
        cells.clear();
        for line in lines.clone() {
            let own = self.bytes_of(line, text);
            for (index, cell) in cell_widths(&text[own.clone()]).into_iter().enumerate() {
                match cells.get_mut(index) {
                    Some(width) => *width = (*width).max(cell),
                    None => cells.push(cell),
                }
            }
            for pipe in pipes(&text[own.clone()]) {
                self.mark(own.start + pipe..own.start + pipe + 1, RawMark::Pipe);
            }
        }
        let letters = cells.iter().sum::<usize>() + cells.len() + 1;
        for line in lines.clone() {
            let part = match line - lines.start {
                0 => RowPart::Header,
                1 => RowPart::Separator,
                _ => RowPart::Body,
            };
            let edge = Edge::of(line, &lines);
            self.lines[line] = RawLine::Row {
                part,
                edge,
                letters,
            };
        }
    }
}

const NARROWEST_CELL: usize = 7;
const WIDEST_CELL: usize = 38;

pub fn pipes(row: &str) -> Vec<usize> {
    let bytes = row.as_bytes();
    (0..bytes.len())
        .filter(|at| bytes[*at] == b'|' && (*at == 0 || bytes[at - 1] != b'\\'))
        .collect()
}

fn cell_widths(row: &str) -> Vec<usize> {
    let pipes = pipes(row);
    let mut from = usize::from(row.starts_with('|'));
    let mut widths = Vec::new();
    for end in pipes.into_iter().chain([row.len()]) {
        if end < from || (end == row.len() && end == from) {
            continue;
        }
        let letters = row[from..end].trim().chars().count() + 2;
        widths.push(letters.clamp(NARROWEST_CELL, WIDEST_CELL));
        from = end + 1;
    }
    widths
}

pub fn callout_kind(name: &str) -> CalloutKind {
    match name.to_ascii_lowercase().as_str() {
        "caution" => CalloutKind::Warning,
        "danger" | "failure" => CalloutKind::Error,
        "done" | "check" => CalloutKind::Success,
        name => CalloutKind::of(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(text: &str) -> Vec<(String, RawMark)> {
        let scan = Scan::of(text);
        scan.marks
            .iter()
            .map(|marked| (text[marked.bytes.clone()].to_owned(), marked.mark))
            .collect()
    }

    #[test]
    fn blocks_are_told_apart() {
        let text = "---\ntags: [a]\n---\n# One\n> [!tip] T\n> b\n\n```rs\nlet a;\n```\n\n***\n";
        let scan = Scan::of(text);
        let code = |edge| RawLine::Code { block: 0, edge };
        let quote = |edge| RawLine::Quote {
            callout: Some(CalloutKind::Tip),
            edge,
        };
        assert_eq!(
            scan.lines,
            [
                RawLine::Front(Edge::First),
                RawLine::Front(Edge::Middle),
                RawLine::Front(Edge::Last),
                RawLine::Heading(0),
                quote(Edge::First),
                quote(Edge::Last),
                RawLine::Text,
                code(Edge::First),
                code(Edge::Middle),
                code(Edge::Last),
                RawLine::Text,
                RawLine::Rule,
                RawLine::Text,
            ]
        );
        assert_eq!(&text[scan.codes[0].bytes.clone()], "let a;");
        assert_eq!(scan.codes[0].language, "rs");
    }

    #[test]
    fn inline_marks_keep_out_of_code() {
        let found = marks("a **b** `#no` #yes [[N|m]] ==h== %%c%% [^1] ^id");
        let has = |text: &str, mark| found.contains(&(text.to_owned(), mark));
        assert!(has("**b**", RawMark::Strong));
        assert!(has("#no", RawMark::Code));
        assert!(!has("#no", RawMark::Tag));
        assert!(has("#yes", RawMark::Tag));
        assert!(has("[[N|m]]", RawMark::Wiki { embed: false }));
        assert!(has("h", RawMark::Highlight));
        assert!(has("%%c%%", RawMark::Comment));
        assert!(has("[^1]", RawMark::Footnote));
        assert!(has("^id", RawMark::BlockId));
    }

    #[test]
    fn a_table_knows_its_rows_and_width() {
        let scan = Scan::of("| a | b |\n|---|---|\n| long cell | d |");
        let parts: Vec<_> = scan
            .lines
            .iter()
            .map(|line| match line {
                RawLine::Row { part, letters, .. } => Some((*part, *letters)),
                _ => None,
            })
            .collect();
        let width = 11 + 7 + 3;
        assert_eq!(
            parts,
            [
                Some((RowPart::Header, width)),
                Some((RowPart::Separator, width)),
                Some((RowPart::Body, width)),
            ]
        );
    }
}
