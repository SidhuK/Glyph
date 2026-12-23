use super::{
    prose::{paragraph, sentence},
    sheet::{Sheet, Spot},
    words,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sought {
    pub letter: char,
    pub forward: bool,
    pub till: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Down,
    Up,
    LineStart,
    FirstText,
    LineEnd,
    LastText,
    Column,
    Word { big: bool },
    WordBack { big: bool },
    WordEnd { big: bool },
    WordEndBack { big: bool },
    Seek(Sought),
    SeekAgain { same_way: bool },
    Paragraph { forward: bool },
    Sentence { forward: bool },
    Pair,
    Symbol { letter: char, forward: bool },
    Top,
    Bottom,
    NextLine,
    LineAbove,
    ThisLine,
    Mark { name: char, line: bool },
    Found { same_way: bool },
    Under { forward: bool, whole: bool },
    Asked { forward: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Exclusive,
    Inclusive,
    Lines,
}

impl Motion {
    pub fn span(self) -> Span {
        match self {
            Self::Down
            | Self::Up
            | Self::Top
            | Self::Bottom
            | Self::NextLine
            | Self::LineAbove
            | Self::ThisLine
            | Self::Mark { line: true, .. } => Span::Lines,
            Self::LineEnd | Self::LastText | Self::WordEnd { .. } | Self::WordEndBack { .. } => {
                Span::Inclusive
            }
            Self::Pair | Self::Seek(Sought { forward: true, .. }) => Span::Inclusive,
            _ => Span::Exclusive,
        }
    }

    pub fn jumps(self) -> bool {
        matches!(
            self,
            Self::Top
                | Self::Bottom
                | Self::Paragraph { .. }
                | Self::Pair
                | Self::Symbol { .. }
                | Self::Mark { .. }
                | Self::Found { .. }
                | Self::Under { .. }
        )
    }
}

fn repeat(from: Spot, times: usize, step: impl Fn(Spot) -> Option<Spot>) -> Option<Spot> {
    let mut spot = from;
    for time in 0..times {
        match step(spot) {
            Some(next) => spot = next,
            None => return (time > 0).then_some(spot),
        }
    }
    Some(spot)
}

pub fn seek(sheet: &Sheet, from: Spot, sought: Sought, times: usize, again: bool) -> Option<Spot> {
    let letters = sheet.letters(from.line);
    let skip = usize::from(again && sought.till && times == 1);
    let is_it = |at: &usize| letters[*at] == sought.letter;
    let found = if sought.forward {
        (from.column + 1 + skip..letters.len())
            .filter(is_it)
            .nth(times - 1)
    } else {
        (0..from.column.saturating_sub(skip))
            .rev()
            .filter(is_it)
            .nth(times - 1)
    };
    let column = match (sought.till, sought.forward) {
        (false, _) => found?,
        (true, true) => found? - 1,
        (true, false) => found? + 1,
    };
    Some(Spot::new(from.line, column))
}

const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

pub fn balanced(
    sheet: &Sheet,
    from: Spot,
    (open, close): (char, char),
    forward: bool,
) -> Option<Spot> {
    let (deeper, wanted) = if forward {
        (open, close)
    } else {
        (close, open)
    };
    let mut depth = 0usize;
    let mut check = |line: usize, column: usize, letter: char| {
        if letter == wanted {
            if depth == 0 {
                return Some(Spot::new(line, column));
            }
            depth -= 1;
        } else if letter == deeper {
            depth += 1;
        }
        None
    };
    if forward {
        for line in from.line..sheet.len() {
            let start = if line == from.line {
                from.column + 1
            } else {
                0
            };
            for (column, letter) in sheet.line(line).chars().enumerate().skip(start) {
                if let Some(spot) = check(line, column, letter) {
                    return Some(spot);
                }
            }
        }
    } else {
        for line in (0..=from.line).rev() {
            let mut letters = sheet.letters(line);
            if line == from.line {
                letters.truncate(from.column);
            }
            for (column, letter) in letters.into_iter().enumerate().rev() {
                if let Some(spot) = check(line, column, letter) {
                    return Some(spot);
                }
            }
        }
    }
    None
}

fn pair(sheet: &Sheet, from: Spot) -> Option<Spot> {
    let letters = sheet.letters(from.line);
    (from.column..letters.len())
        .find_map(|column| {
            let letter = letters[column];
            let kind = PAIRS
                .into_iter()
                .find(|(open, close)| letter == *open || letter == *close)?;
            Some((Spot::new(from.line, column), kind, letter == kind.0))
        })
        .and_then(|(spot, kind, forward)| balanced(sheet, spot, kind, forward))
}

fn symbol(sheet: &Sheet, from: Spot, letter: char, forward: bool) -> Option<Spot> {
    let kind = PAIRS
        .into_iter()
        .find(|(open, close)| [*open, *close].contains(&letter))?;
    balanced(sheet, from, kind, forward)
}

pub fn resolve(
    motion: Motion,
    sheet: &Sheet,
    from: Spot,
    count: Option<usize>,
    waiting: bool,
) -> Option<Spot> {
    let times = count.unwrap_or(1);
    let line = |line: usize| Some(Spot::new(line, sheet.first_text(line)));
    match motion {
        Motion::Left => repeat(from, times, |spot| {
            (spot.column > 0).then(|| Spot::new(spot.line, sheet.previous_column(spot)))
        }),
        Motion::Right => repeat(from, times, |spot| {
            let next = sheet.next_column(spot);
            let room = next < sheet.width(spot.line) || (waiting && spot.column < next);
            room.then(|| Spot::new(spot.line, next))
        }),
        Motion::LineStart => Some(Spot::new(from.line, 0)),
        Motion::FirstText => line(from.line),
        Motion::LineEnd => {
            let last = from.line + times - 1;
            (last < sheet.len()).then(|| Spot::new(last, sheet.last_column(last)))
        }
        Motion::LastText => {
            let last = (from.line + times - 1).min(sheet.len() - 1);
            let text = sheet.line(last).trim_end().chars().count();
            Some(Spot::new(last, text.saturating_sub(1)))
        }
        Motion::Column => Some(sheet.resting(Spot::new(from.line, times - 1))),
        Motion::Word { big } => {
            let steps = (0..times).try_fold(from, |spot, _| words::forward(sheet, spot, big));
            let reached = steps.unwrap_or_else(|| sheet.end());
            (reached != from).then_some(reached)
        }
        Motion::WordBack { big } => repeat(from, times, |spot| words::backward(sheet, spot, big)),
        Motion::WordEnd { big } => {
            let moved = repeat(from, times, |spot| words::end(sheet, spot, big));
            moved.or_else(|| {
                let end = sheet.resting(sheet.end());
                (end != from).then_some(end)
            })
        }
        Motion::WordEndBack { big } => {
            repeat(from, times, |spot| words::end_backward(sheet, spot, big))
        }
        Motion::Paragraph { forward } => {
            repeat(from, times, |spot| paragraph(sheet, spot, forward))
        }
        Motion::Sentence { forward } => repeat(from, times, |spot| sentence(sheet, spot, forward)),
        Motion::Pair => match count {
            Some(percent) if percent <= 100 => {
                line((percent * sheet.len()).div_ceil(100).max(1) - 1)
            }
            Some(_) => None,
            None => pair(sheet, from),
        },
        Motion::Symbol { letter, forward } => {
            repeat(from, times, |spot| symbol(sheet, spot, letter, forward))
        }
        Motion::Top => line(count.unwrap_or(1).min(sheet.len()) - 1),
        Motion::Bottom => line(count.unwrap_or(sheet.len()).min(sheet.len()) - 1),
        Motion::NextLine => (from.line + times < sheet.len())
            .then(|| from.line + times)
            .and_then(line),
        Motion::LineAbove => from.line.checked_sub(times).and_then(line),
        Motion::ThisLine => line((from.line + times - 1).min(sheet.len() - 1)),
        Motion::Down
        | Motion::Up
        | Motion::Seek(_)
        | Motion::SeekAgain { .. }
        | Motion::Mark { .. }
        | Motion::Found { .. }
        | Motion::Under { .. }
        | Motion::Asked { .. } => None,
    }
}
