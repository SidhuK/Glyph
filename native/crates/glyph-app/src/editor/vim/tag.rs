use super::{
    motion::{Span, balanced},
    object::Region,
    sheet::{Sheet, Spot},
};

pub(super) fn tag(sheet: &Sheet, at: Spot, around: bool) -> Option<Region> {
    let mut open = match sheet.letter(at) {
        Some('<') => at,
        _ => opener(sheet, at)?,
    };
    loop {
        if let Some((start, inner, close, last)) = element(sheet, open)
            && last > at
        {
            return Some(match around {
                true => (start, last, Span::Exclusive),
                false => (inner, close, Span::Exclusive),
            });
        }
        open = opener(sheet, open)?;
    }
}

fn opener(sheet: &Sheet, before: Spot) -> Option<Spot> {
    (0..=before.line).rev().find_map(|line| {
        let mut letters = sheet.letters(line);
        if line == before.line {
            letters.truncate(before.column);
        }
        let column = letters.iter().rposition(|letter| *letter == '<')?;
        Some(Spot::new(line, column))
    })
}

fn element(sheet: &Sheet, open: Spot) -> Option<(Spot, Spot, Spot, Spot)> {
    let end = balanced(sheet, open, ('<', '>'), true)?;
    let text = sheet.text(Spot::new(open.line, open.column + 1), end);
    let named = |letter: &char| letter.is_alphanumeric() || *letter == '-';
    let name: String = text.chars().take_while(named).collect();
    if name.is_empty() || text.ends_with('/') {
        return None;
    }
    let inner = Spot::new(end.line, end.column + 1);
    let (close, last) = closing(sheet, inner, &name)?;
    Some((open, inner, close, last))
}

fn closing(sheet: &Sheet, from: Spot, name: &str) -> Option<(Spot, Spot)> {
    let text = sheet.text(from, sheet.end());
    let (opened, closed) = (format!("<{name}"), format!("</{name}>"));
    let mut depth = 0usize;
    let mut at = 0;
    while let Some(next) = text[at..].find('<') {
        at += next;
        let rest = &text[at..];
        if rest.starts_with(&closed) {
            if depth == 0 {
                let start = after(from, &text[..at]);
                return Some((start, after(start, &closed)));
            }
            depth -= 1;
        } else if rest.starts_with(&opened) {
            depth += 1;
        }
        at += 1;
    }
    None
}

fn after(from: Spot, text: &str) -> Spot {
    match text.rsplit_once('\n') {
        None => Spot::new(from.line, from.column + text.chars().count()),
        Some((above, last)) => Spot::new(
            from.line + above.matches('\n').count() + 1,
            last.chars().count(),
        ),
    }
}
