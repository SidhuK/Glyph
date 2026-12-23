use std::ops::RangeInclusive;

use super::{
    command::{Mode, Operator},
    motion::{Motion, Span},
    registers::{Held, Shape},
    sheet::{Sheet, Spot, byte_at},
    words::{self, Kind, kind},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Area {
    Letters(Spot, Spot),
    Lines(usize, usize),
    Block {
        first: usize,
        last: usize,
        left: usize,
        right: usize,
    },
}

impl Area {
    pub fn between(sheet: &Sheet, one: Spot, other: Spot, span: Span) -> Self {
        let (from, mut to) = (one.min(other), one.max(other));
        match span {
            Span::Lines => Self::Lines(from.line, to.line),
            Span::Inclusive => {
                to.column = sheet.next_column(to);
                Self::Letters(from, to)
            }
            Span::Exclusive if to.column == 0 && to.line > from.line => {
                if from.column <= sheet.first_text(from.line) && sheet.width(from.line) > 0 {
                    return Self::Lines(from.line, to.line - 1);
                }
                Self::Letters(from, Spot::new(to.line - 1, sheet.width(to.line - 1)))
            }
            Span::Exclusive => Self::Letters(from, to),
        }
    }

    pub fn words(sheet: &Sheet, from: Spot, mut to: Spot) -> Self {
        if to.line > from.line && to.column <= sheet.first_text(to.line) {
            to.line -= 1;
            while to.line > from.line && sheet.line(to.line).trim().is_empty() {
                to.line -= 1;
            }
            to.column = sheet.width(to.line);
        }
        Self::Letters(from, to)
    }

    pub fn changed_words(sheet: &Sheet, from: Spot, big: bool, times: usize) -> Option<Self> {
        let letters = sheet.letters(from.line);
        let sort = |column: usize| letters.get(column).map(|letter| kind(*letter, big));
        let here = sort(from.column)?;
        let mut end = from.column;
        while sort(end + 1) == Some(here) {
            end += 1;
        }
        let start = Spot::new(from.line, end);
        let more = if here == Kind::Blank { 0 } else { times - 1 };
        let last = (0..more).try_fold(start, |spot, _| words::end(sheet, spot, big));
        let last = last.unwrap_or(start);
        Some(Self::between(sheet, from, last, Span::Inclusive))
    }

    pub fn selected(
        sheet: &Sheet,
        mode: Mode,
        anchor: Spot,
        cursor: Spot,
        to_line_end: bool,
    ) -> Self {
        match mode {
            Mode::VisualLine => Self::between(sheet, anchor, cursor, Span::Lines),
            Mode::VisualBlock => {
                let left = anchor.column.min(cursor.column);
                let right = if to_line_end {
                    usize::MAX
                } else {
                    anchor.column.max(cursor.column) + 1
                };
                Self::Block {
                    first: anchor.line.min(cursor.line),
                    last: anchor.line.max(cursor.line),
                    left,
                    right,
                }
            }
            _ => {
                let (from, to) = (anchor.min(cursor), anchor.max(cursor));
                if to.column >= sheet.width(to.line) && to.line + 1 < sheet.len() {
                    return Self::Letters(from, Spot::new(to.line + 1, 0));
                }
                Self::between(sheet, from, to, Span::Inclusive)
            }
        }
    }

    pub fn lines(&self) -> RangeInclusive<usize> {
        match self {
            Self::Letters(from, to) => {
                let ends_above = to.column == 0 && to.line > from.line;
                from.line..=to.line - usize::from(ends_above)
            }
            Self::Lines(first, last) | Self::Block { first, last, .. } => *first..=*last,
        }
    }

    pub fn start(&self) -> Spot {
        match self {
            Self::Letters(from, _) => *from,
            Self::Lines(first, _) => Spot::new(*first, 0),
            Self::Block { first, left, .. } => Spot::new(*first, *left),
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Letters(from, to) if from >= to)
    }

    pub fn parts(&self, sheet: &Sheet) -> Vec<(Spot, Spot)> {
        match self {
            Self::Letters(from, to) => vec![(*from, *to)],
            Self::Lines(first, last) => {
                vec![(Spot::new(*first, 0), Spot::new(*last, sheet.width(*last)))]
            }
            Self::Block {
                first,
                last,
                left,
                right,
            } => (*first..=*last)
                .map(|line| {
                    let width = sheet.width(line);
                    let start = Spot::new(line, (*left).min(width));
                    (start, Spot::new(line, (*right).min(width)))
                })
                .collect(),
        }
    }

    pub fn held(&self, sheet: &Sheet) -> Held {
        let texts: Vec<_> = self
            .parts(sheet)
            .into_iter()
            .map(|(from, to)| sheet.text(from, to))
            .collect();
        let mut text = texts.join("\n");
        let shape = match self {
            Self::Letters(..) => Shape::Letters,
            Self::Block { .. } => Shape::Block,
            Self::Lines(..) => {
                text.push('\n');
                Shape::Lines
            }
        };
        Held { text, shape }
    }

    pub fn map(&self, sheet: &mut Sheet, change: impl Fn(&str) -> String) {
        for (from, to) in self.parts(sheet) {
            if from >= to {
                continue;
            }
            let text = change(&sheet.text(from, to));
            let (first, last) = (sheet.line(from.line), sheet.line(to.line));
            let whole = [
                &first[..byte_at(first, from.column)],
                text.as_str(),
                &last[byte_at(last, to.column)..],
            ]
            .concat();
            let lines = whole.split('\n').map(str::to_owned).collect();
            sheet.rewrite(from.line..to.line + 1, lines);
        }
    }
}

pub fn of_motion(sheet: &Sheet, operator: Operator, motion: Motion, from: Spot, to: Spot) -> Area {
    match motion {
        Motion::Word { .. } => Area::words(sheet, from, to),
        Motion::WordEndBack { .. } | Motion::Pair => {
            Area::between(sheet, from, to, Span::Inclusive)
        }
        Motion::LineEnd if sheet.width(from.line) == 0 && from.line == to.line => {
            Area::Letters(from, from)
        }
        Motion::Paragraph { .. } if operator == Operator::Change => {
            match Area::between(sheet, from, to, motion.span()) {
                Area::Lines(first, last) => {
                    Area::Letters(Spot::new(first, 0), Spot::new(last, sheet.width(last)))
                }
                area => area,
            }
        }
        _ => Area::between(sheet, from, to, motion.span()),
    }
}
