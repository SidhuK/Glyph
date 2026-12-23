use super::{
    motion::{Span, balanced},
    prose::sentence,
    sheet::{Sheet, Spot},
    tag::tag,
    words::{Kind, kind},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    Word { big: bool },
    Quote(char),
    Pair(char, char),
    Paragraph,
    Sentence,
    Tag,
    Whole,
}

impl Object {
    pub fn named(letter: char) -> Option<Self> {
        Some(match letter {
            'w' => Self::Word { big: false },
            'W' => Self::Word { big: true },
            '"' | '\'' | '`' => Self::Quote(letter),
            '(' | ')' | 'b' => Self::Pair('(', ')'),
            '[' | ']' => Self::Pair('[', ']'),
            '{' | '}' | 'B' => Self::Pair('{', '}'),
            '<' | '>' => Self::Pair('<', '>'),
            'p' => Self::Paragraph,
            's' => Self::Sentence,
            't' => Self::Tag,
            'e' => Self::Whole,
            _ => return None,
        })
    }
}

pub type Region = (Spot, Spot, Span);

pub fn region(
    object: Object,
    around: bool,
    sheet: &Sheet,
    at: Spot,
    times: usize,
) -> Option<Region> {
    match object {
        Object::Word { big } => word(sheet, at, big, around, times),
        Object::Quote(mark) => quote(sheet, at, mark, around),
        Object::Pair(open, close) => pair(sheet, at, (open, close), around, times),
        Object::Paragraph => paragraph(sheet, at, around, times),
        Object::Sentence => {
            let next = Spot::new(at.line, sheet.next_column(at));
            let start = sentence(sheet, next, false)?;
            let end = (0..times).try_fold(start, |spot, _| sentence(sheet, spot, true))?;
            if around {
                return Some((start, end, Span::Exclusive));
            }
            let text = sheet.text(start, end);
            let blank = text
                .chars()
                .rev()
                .take_while(|letter| letter.is_whitespace());
            let back = blank.count();
            let end = match end.column.checked_sub(back) {
                Some(column) => Spot::new(end.line, column),
                None => Spot::new(end.line - 1, sheet.width(end.line - 1)),
            };
            Some((start, end, Span::Exclusive))
        }
        Object::Tag => tag(sheet, at, around),
        Object::Whole => Some((Spot::new(0, 0), sheet.end(), Span::Lines)),
    }
}

fn word(sheet: &Sheet, at: Spot, big: bool, around: bool, times: usize) -> Option<Region> {
    let letters = sheet.letters(at.line);
    let sort = |column: usize| letters.get(column).map(|letter| kind(*letter, big));
    let here = sort(at.column)?;
    let mut start = at.column;
    while start > 0 && sort(start - 1) == Some(here) {
        start -= 1;
    }
    let run = |from: usize| {
        let same = sort(from);
        let mut end = from;
        while same.is_some() && sort(end) == same {
            end += 1;
        }
        end
    };
    let mut end = start;
    for _ in 0..times {
        end = run(end);
        if around {
            let blank_first = here == Kind::Blank;
            if blank_first || sort(end) == Some(Kind::Blank) {
                end = run(end);
            } else {
                while start > 0 && sort(start - 1) == Some(Kind::Blank) {
                    start -= 1;
                }
            }
        }
    }
    let line = at.line;
    Some((
        Spot::new(line, start),
        Spot::new(line, end),
        Span::Exclusive,
    ))
}

fn quote(sheet: &Sheet, at: Spot, mark: char, around: bool) -> Option<Region> {
    let letters = sheet.letters(at.line);
    let mut marks = Vec::new();
    let mut escaped = false;
    for (column, letter) in letters.iter().enumerate() {
        if *letter == mark && !escaped {
            marks.push(column);
        }
        escaped = *letter == '\\' && !escaped;
    }
    let (open, close) = marks
        .as_chunks()
        .0
        .iter()
        .map(|&[open, close]| (open, close))
        .find(|(_, close)| at.column <= *close)?;
    let (mut start, mut end) = if around {
        (open, close + 1)
    } else {
        (open + 1, close)
    };
    if around {
        let blank = |column: usize| letters.get(column).is_some_and(|letter| *letter == ' ');
        if blank(end) {
            while blank(end) {
                end += 1;
            }
        } else {
            while start > 0 && blank(start - 1) {
                start -= 1;
            }
        }
    }
    let line = at.line;
    Some((
        Spot::new(line, start),
        Spot::new(line, end),
        Span::Exclusive,
    ))
}

fn pair(
    sheet: &Sheet,
    at: Spot,
    (open, close): (char, char),
    around: bool,
    times: usize,
) -> Option<Region> {
    let here = sheet.letter(at);
    let mut start = match here {
        Some(letter) if letter == open => at,
        _ => match balanced(sheet, at, (open, close), false) {
            Some(start) => start,
            None => {
                let letters = sheet.letters(at.line);
                let next = (at.column..letters.len()).find(|column| letters[*column] == open)?;
                Spot::new(at.line, next)
            }
        },
    };
    for _ in 1..times {
        start = balanced(sheet, start, (open, close), false)?;
    }
    let end = balanced(sheet, start, (open, close), true)?;
    if around {
        return Some((start, Spot::new(end.line, end.column + 1), Span::Exclusive));
    }
    let first = Spot::new(start.line, start.column + 1);
    let opens_line = first.column == sheet.width(start.line);
    let closes_line = sheet.first_text(end.line) == end.column;
    if opens_line && closes_line && end.line > start.line + 1 {
        let last = end.line - 1;
        return Some((
            Spot::new(start.line + 1, 0),
            Spot::new(last, sheet.width(last)),
            Span::Lines,
        ));
    }
    Some((first, end, Span::Exclusive))
}

fn paragraph(sheet: &Sheet, at: Spot, around: bool, times: usize) -> Option<Region> {
    let blank = |line: usize| sheet.line(line).trim().is_empty();
    let run = |from: usize| {
        let same = blank(from);
        (from..sheet.len())
            .take_while(|line| blank(*line) == same)
            .last()
            .unwrap_or(from)
    };
    let here = blank(at.line);
    let mut start = at.line;
    while start > 0 && blank(start - 1) == here {
        start -= 1;
    }
    let mut end = run(start);
    let more = if around { times * 2 - 1 } else { times - 1 };
    for step in 0..more {
        if end + 1 >= sheet.len() {
            if around && step == 0 && !here {
                while start > 0 && blank(start - 1) {
                    start -= 1;
                }
            }
            break;
        }
        end = run(end + 1);
    }
    Some((
        Spot::new(start, 0),
        Spot::new(end, sheet.width(end)),
        Span::Lines,
    ))
}
