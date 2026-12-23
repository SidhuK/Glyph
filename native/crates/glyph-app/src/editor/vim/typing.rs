use super::{
    command::{InsertAt, Mode},
    engine::{Desk, Engine},
    key::{Key, keys_of},
    operate::{STEP, shifted},
    sheet::{Spot, indent_of, width},
    words,
};

#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub first: usize,
    pub last: usize,
    pub at: Option<usize>,
    pub pads: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Typing {
    pub from: Spot,
    pub times: usize,
    pub line: Option<InsertAt>,
    pub block: Option<Column>,
    pub is_recorded: bool,
}

impl Engine {
    pub(super) fn type_on(&mut self, desk: &mut Desk) {
        self.begin_typing(1, None, None, desk);
    }

    pub(super) fn begin_typing(
        &mut self,
        times: usize,
        line: Option<InsertAt>,
        block: Option<Column>,
        desk: &mut Desk,
    ) {
        if self.mode != Mode::Replace {
            self.mode = Mode::Insert;
        }
        self.typing = Some(Typing {
            from: desk.sheet.cursor,
            times,
            line,
            block,
            is_recorded: self.depth == 0 && self.replay.is_none(),
        });
        self.forget_heard();
        desk.out.begin();
        if let Some(text) = self.replay.clone() {
            self.put_typed(&text, desk);
            self.finish_typing(desk);
        }
    }

    fn put_typed(&mut self, text: &str, desk: &mut Desk) {
        let spot = desk.sheet.cursor;
        if self.mode == Mode::Replace && !text.contains('\n') {
            let end = (spot.column + width(text)).min(desk.sheet.width(spot.line));
            desk.sheet.cut(spot, Spot::new(spot.line, end));
        }
        desk.sheet.cursor = desk.sheet.put(spot, text);
    }

    pub(super) fn finish_typing(&mut self, desk: &mut Desk) {
        let Some(typing) = self.typing.take() else {
            self.mode = Mode::Normal;
            return;
        };
        let from = desk.sheet.inside(typing.from);
        let cursor = desk.sheet.inside(desk.sheet.cursor);
        let typed = match from <= cursor {
            true => desk.sheet.text(from, cursor),
            false => String::new(),
        };
        self.repeat_typed(typing, &typed, desk);
        if let Some(block) = typing.block {
            spread(block, &typed, desk);
            desk.sheet.cursor = from;
        }
        if typing.line.is_some() && typed.is_empty() {
            let line = desk.sheet.cursor.line;
            let text = desk.sheet.line(line);
            if !text.is_empty() && text.trim().is_empty() {
                desk.sheet.rewrite(line..line + 1, vec![String::new()]);
                desk.sheet.cursor.column = 0;
            }
        }
        self.placed.push(('^', desk.sheet.cursor));
        self.placed.push(('.', from));
        if self.replay.is_none() {
            self.registers.note('.', &typed);
            if let Some(done) = &mut self.done {
                done.typed.clone_from(&typed);
            }
        }
        if typing.is_recorded
            && let Some((_, keys)) = &mut self.recording
        {
            keys.extend(typed.chars().map(typed_key));
            keys.push(Key::Escape);
        }
        self.mode = Mode::Normal;
        desk.out.end();
        let at = desk.sheet.cursor;
        if at.column > 0 && typing.block.is_none() {
            desk.sheet.cursor = Spot::new(at.line, desk.sheet.previous_column(at));
        }
    }

    fn repeat_typed(&mut self, typing: Typing, typed: &str, desk: &mut Desk) {
        for _ in 1..typing.times {
            if typing.line.is_some() {
                let line = desk.sheet.cursor.line;
                let lead = indent_of(desk.sheet.line(line)).to_owned();
                let end = Spot::new(line, desk.sheet.width(line));
                desk.sheet.cursor = desk.sheet.put(end, &format!("\n{lead}"));
            }
            self.put_typed(typed, desk);
        }
    }

    pub(super) fn type_key(&mut self, key: Key, desk: &mut Desk) {
        if self.waits_for_register {
            self.waits_for_register = false;
            let Key::Char(name) = key else {
                return;
            };
            if let Some(held) = self.registers.get(Some(name), desk.clipboard) {
                self.put_typed(&held.text, desk);
            }
            return;
        }
        if self.finish_heard(key, desk) {
            return;
        }
        let cursor = desk.sheet.cursor;
        match key {
            Key::Escape => self.finish_typing(desk),
            Key::Ctrl('r') => self.waits_for_register = true,
            Key::Ctrl('o') => {
                self.finish_typing(desk);
                desk.sheet.cursor = cursor;
                self.once = true;
            }
            Key::Ctrl('w') => {
                let start = words::backward(desk.sheet, cursor, false);
                let start = start.unwrap_or(cursor);
                let start = match start.line < cursor.line && cursor.column > 0 {
                    true => Spot::new(cursor.line, 0),
                    false => start,
                };
                self.erase(start, desk);
            }
            Key::Ctrl('u') => self.erase(Spot::new(cursor.line, 0), desk),
            Key::Backspace | Key::Ctrl('h') => {
                let start = match (cursor.column, cursor.line) {
                    (0, 0) => cursor,
                    (0, line) => Spot::new(line - 1, desk.sheet.width(line - 1)),
                    _ => Spot::new(cursor.line, desk.sheet.previous_column(cursor)),
                };
                self.erase(start, desk);
            }
            Key::Delete => {
                let end = Spot::new(cursor.line, desk.sheet.next_column(cursor));
                desk.sheet.cut(cursor, end);
            }
            Key::Ctrl(side @ ('t' | 'd')) => {
                let old = desk.sheet.line(cursor.line).to_owned();
                let new = shifted(&old, side == 't', 1);
                let moved = (cursor.column + width(&new)).saturating_sub(width(&old));
                desk.sheet.rewrite(cursor.line..cursor.line + 1, vec![new]);
                desk.sheet.cursor.column = moved;
            }
            Key::Tab => self.put_typed(STEP, desk),
            Key::Enter => self.put_typed("\n", desk),
            Key::Char(letter) => self.put_typed(&letter.to_string(), desk),
            Key::Ctrl(_) | Key::Arrow(_) | Key::Nothing => {}
        }
    }

    pub(super) fn erase(&mut self, start: Spot, desk: &mut Desk) {
        desk.sheet.cut(start, desk.sheet.cursor);
        desk.sheet.cursor = start;
        if let Some(typing) = &mut self.typing {
            typing.from = typing.from.min(start);
        }
    }
}

fn typed_key(letter: char) -> Key {
    let mut keys = keys_of(letter.encode_utf8(&mut [0; 4])).into_iter();
    keys.next().unwrap_or(Key::Char(letter))
}

fn spread(block: Column, typed: &str, desk: &mut Desk) {
    if typed.is_empty() || typed.contains('\n') {
        return;
    }
    for line in block.first + 1..=block.last.min(desk.sheet.len() - 1) {
        let room = desk.sheet.width(line);
        let column = block.at.unwrap_or(room);
        if column > room && !block.pads {
            continue;
        }
        let text = [&" ".repeat(column.saturating_sub(room)), typed].concat();
        desk.sheet.put(Spot::new(line, column.min(room)), &text);
    }
}
