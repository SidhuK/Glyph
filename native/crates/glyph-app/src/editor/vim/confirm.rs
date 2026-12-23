use std::{collections::VecDeque, ops::Range};

use regex::Regex;

use super::{
    engine::{Desk, Engine},
    key::Key,
    outcome::{Effect, Message},
    sheet::{Sheet, Spot, width},
};

pub struct Confirm {
    pub regex: Regex,
    pub with: String,
    pub pattern: String,
    pub every: bool,
    lines: VecDeque<Range<usize>>,
    says_count: bool,
    at: (usize, usize),
    hit: Option<(usize, Range<usize>)>,
    found: usize,
    last: Option<Spot>,
}

fn spot(sheet: &Sheet, line: usize, byte: usize) -> Spot {
    Spot::new(line, width(&sheet.line(line)[..byte]))
}

impl Confirm {
    pub fn new(regex: Regex, with: String, pattern: String, every: bool) -> Self {
        Self {
            regex,
            with,
            pattern,
            every,
            lines: VecDeque::new(),
            says_count: true,
            at: (0, 0),
            hit: None,
            found: 0,
            last: None,
        }
    }

    pub fn add(&mut self, lines: Range<usize>) {
        self.says_count = self.lines.is_empty();
        if self.says_count {
            self.at = (lines.start, 0);
        }
        self.lines.push_back(lines);
    }

    pub fn selected(&self, sheet: &Sheet) -> Option<(Spot, Spot)> {
        let (line, found) = self.hit.as_ref()?;
        let at = |byte| spot(sheet, *line, byte);
        Some((at(found.start), at(found.end)))
    }

    fn next(&mut self, sheet: &Sheet) -> bool {
        while let Some(lines) = self.lines.front() {
            let (line, byte) = self.at;
            if line >= lines.end {
                self.lines.pop_front();
                if let Some(next) = self.lines.front() {
                    self.at = (next.start, 0);
                }
                continue;
            }
            let text = sheet.line(line);
            let found = (byte <= text.len())
                .then(|| self.regex.find_at(text, byte))
                .flatten();
            match found {
                Some(found) => {
                    self.found += 1;
                    self.last = Some(spot(sheet, line, found.start()));
                    self.hit = Some((line, found.range()));
                    return true;
                }
                None => self.at = (line + 1, 0),
            }
        }
        self.hit = None;
        false
    }

    fn skip(&mut self, sheet: &Sheet) {
        if let Some((line, found)) = self.hit.take() {
            self.at = (line, past(sheet.line(line), &found));
        }
    }

    fn replace(&mut self, sheet: &mut Sheet) {
        let Some((line, found)) = self.hit.take() else {
            return;
        };
        let text = sheet.line(line).to_owned();
        let Some(parts) = self.regex.captures_at(&text, found.start) else {
            return;
        };
        let mut new = String::new();
        parts.expand(&self.with, &mut new);
        let added = new.matches('\n').count();
        let kept = text.len() - found.end;
        let step = past(&text, &found) - found.end;
        let whole = [&text[..found.start], &new, &text[found.end..]].concat();
        let whole: Vec<_> = whole.split('\n').map(str::to_owned).collect();
        let resume = whole.last().map_or(0, String::len) - kept + step;
        sheet.rewrite(line..line + 1, whole);
        for lines in &mut self.lines {
            if lines.start > line {
                lines.start += added;
            }
            lines.end += added;
        }
        self.at = match self.every {
            true => (line + added, resume),
            false => (line + added + 1, 0),
        };
    }
}

fn past(text: &str, found: &Range<usize>) -> usize {
    let next = text[found.end..].chars().next().map_or(1, char::len_utf8);
    match found.is_empty() {
        true => (found.end + next).min(text.len() + 1),
        false => found.end,
    }
}

impl Engine {
    pub(super) fn ask_first(&mut self, desk: &mut Desk) -> Result<(), Message> {
        let Some(mut confirm) = self.confirm.take() else {
            return Ok(());
        };
        if !confirm.next(desk.sheet) {
            return Err(Message::NotFound(confirm.pattern));
        }
        self.keep_asking(confirm, desk);
        Ok(())
    }

    fn keep_asking(&mut self, confirm: Confirm, desk: &mut Desk) {
        if let Some(last) = confirm.last {
            desk.sheet.cursor = last;
        }
        if confirm.hit.is_some() {
            self.confirm = Some(confirm);
        } else if confirm.says_count {
            let message = Message::Replaced(confirm.found, confirm.pattern);
            desk.out.effects.push(Effect::Say(message));
        }
    }

    pub fn selected_hit(&self, sheet: &Sheet) -> Option<(Spot, Spot)> {
        self.confirm.as_ref()?.selected(sheet)
    }

    pub fn asks(&self) -> Option<&str> {
        self.confirm.as_ref().map(|confirm| confirm.with.as_str())
    }

    pub(super) fn confirm_key(&mut self, mut confirm: Confirm, key: Key, desk: &mut Desk) {
        match key {
            Key::Char('y') => {
                confirm.replace(desk.sheet);
                confirm.next(desk.sheet);
            }
            Key::Char('n') => {
                confirm.skip(desk.sheet);
                confirm.next(desk.sheet);
            }
            Key::Char('a') => {
                while confirm.hit.is_some() {
                    confirm.replace(desk.sheet);
                    confirm.next(desk.sheet);
                }
            }
            Key::Char('l') => {
                confirm.replace(desk.sheet);
                confirm.says_count = false;
            }
            Key::Char('q') | Key::Escape => {
                confirm.hit = None;
                confirm.says_count = false;
            }
            _ => {}
        }
        self.keep_asking(confirm, desk);
    }
}
