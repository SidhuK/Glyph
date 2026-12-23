use super::sheet::{Sheet, Spot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Blank,
    Word,
    Sign,
}

pub fn kind(letter: char, big: bool) -> Kind {
    if letter.is_whitespace() {
        Kind::Blank
    } else if big || letter.is_alphanumeric() || letter == '_' {
        Kind::Word
    } else {
        Kind::Sign
    }
}

pub fn forward(sheet: &Sheet, from: Spot, big: bool) -> Option<Spot> {
    let mut line = from.line;
    let mut column = from.column;
    let mut letters = sheet.letters(line);
    if let Some(here) = letters.get(column).map(|letter| kind(*letter, big)) {
        while letters
            .get(column)
            .is_some_and(|letter| kind(*letter, big) == here)
        {
            column += 1;
        }
    }
    loop {
        while letters
            .get(column)
            .is_some_and(|letter| kind(*letter, big) == Kind::Blank)
        {
            column += 1;
        }
        if column < letters.len() {
            return Some(Spot::new(line, column));
        }
        if line + 1 >= sheet.len() {
            return None;
        }
        line += 1;
        column = 0;
        letters = sheet.letters(line);
        if letters.is_empty() {
            return Some(Spot::new(line, 0));
        }
    }
}

pub fn end(sheet: &Sheet, from: Spot, big: bool) -> Option<Spot> {
    let mut line = from.line;
    let mut column = from.column + 1;
    let mut letters = sheet.letters(line);
    loop {
        while letters
            .get(column)
            .is_some_and(|letter| kind(*letter, big) == Kind::Blank)
        {
            column += 1;
        }
        if let Some(here) = letters.get(column).map(|letter| kind(*letter, big)) {
            while letters
                .get(column + 1)
                .is_some_and(|letter| kind(*letter, big) == here)
            {
                column += 1;
            }
            return Some(Spot::new(line, column));
        }
        if line + 1 >= sheet.len() {
            return None;
        }
        line += 1;
        column = 0;
        letters = sheet.letters(line);
    }
}

pub fn backward(sheet: &Sheet, from: Spot, big: bool) -> Option<Spot> {
    let mut line = from.line;
    let mut letters = sheet.letters(line);
    let mut column = from.column.min(letters.len());
    loop {
        while column > 0 && kind(letters[column - 1], big) == Kind::Blank {
            column -= 1;
        }
        if column > 0 {
            let here = kind(letters[column - 1], big);
            while column > 0 && kind(letters[column - 1], big) == here {
                column -= 1;
            }
            return Some(Spot::new(line, column));
        }
        if line == 0 {
            return (from != Spot::new(0, 0)).then(|| Spot::new(0, 0));
        }
        line -= 1;
        letters = sheet.letters(line);
        column = letters.len();
        if letters.is_empty() {
            return Some(Spot::new(line, 0));
        }
    }
}

pub fn end_backward(sheet: &Sheet, from: Spot, big: bool) -> Option<Spot> {
    let mut line = from.line;
    let mut letters = sheet.letters(line);
    let mut column = from.column.min(letters.len());
    if let Some(here) = letters.get(column).map(|letter| kind(*letter, big))
        && here != Kind::Blank
    {
        while column > 0 && kind(letters[column - 1], big) == here {
            column -= 1;
        }
    }
    loop {
        while column > 0 && kind(letters[column - 1], big) == Kind::Blank {
            column -= 1;
        }
        if column > 0 {
            return Some(Spot::new(line, column - 1));
        }
        if line == 0 {
            return (from != Spot::new(0, 0)).then(|| Spot::new(0, 0));
        }
        line -= 1;
        letters = sheet.letters(line);
        column = letters.len();
        if letters.is_empty() {
            return Some(Spot::new(line, 0));
        }
    }
}

pub fn under(sheet: &Sheet, spot: Spot) -> Option<(usize, usize)> {
    let letters = sheet.letters(spot.line);
    let word = |at: usize| {
        letters
            .get(at)
            .is_some_and(|letter| kind(*letter, false) == Kind::Word)
    };
    let solid = |at: usize| {
        letters
            .get(at)
            .is_some_and(|letter| kind(*letter, false) != Kind::Blank)
    };
    let mut rest = spot.column..letters.len();
    let at = rest.clone().find(|at| word(*at));
    let (at, same): (usize, &dyn Fn(usize) -> bool) = match at {
        Some(at) => (at, &word),
        None => (rest.find(|at| solid(*at))?, &solid),
    };
    let mut start = at;
    while start > 0 && same(start - 1) {
        start -= 1;
    }
    let mut end = at + 1;
    while same(end) {
        end += 1;
    }
    Some((start, end))
}
