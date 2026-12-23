use super::{
    address::{Line, Lines},
    area::Area,
    command::{Mode, Operator},
    engine::{Desk, Engine},
    key::keys_of,
    operate,
    outcome::{Effect, Message},
    paste::paste,
    sheet::{Sheet, Spot},
    substitute::sorted,
};

impl Engine {
    pub(super) fn run_line(&mut self, text: &str, desk: &mut Desk) {
        self.last_line = Some(text.to_owned());
        self.registers.note(':', text);
        let say = |desk: &mut Desk, message| {
            desk.out.fail();
            desk.out.effects.push(Effect::Say(message));
        };
        let Some(line) = self.read_lines(text, desk.sheet) else {
            return say(desk, Message::Invalid(text.to_owned()));
        };
        if line.rest.is_empty() {
            if let Some(lines) = line.given {
                self.jump_from(desk.sheet.cursor);
                go(lines.last, desk.sheet);
            }
            return;
        }
        let done = self.run_named(line, desk);
        if let Err(message) = done.and_then(|()| self.ask_first(desk)) {
            say(desk, message);
        }
    }

    pub(super) fn run_named(&mut self, line: Line, desk: &mut Desk) -> Result<(), Message> {
        let rest = line.rest;
        let end = rest
            .find(|letter: char| !letter.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (name, argument) = rest.split_at(end);
        let here = Lines {
            first: desk.sheet.cursor.line,
            last: desk.sheet.cursor.line,
        };
        let lines = line.given.unwrap_or(here);
        let everywhere = line.given.unwrap_or(Lines {
            first: 0,
            last: desk.sheet.len() - 1,
        });
        let unknown = || Message::Unknown(rest.to_owned());
        let is = |full: &str, short: &str| full.starts_with(name) && name.starts_with(short);
        if name.is_empty() {
            return self.run_sign(argument, lines, desk).ok_or_else(unknown);
        }
        let argument = argument.trim();
        if self.run_named_map(name, desk) {
            return Ok(());
        }
        if let Some(changed) = self.change_maps(name, argument) {
            return changed;
        }
        if is("write", "w") || is("wall", "wa") || is("update", "up") {
            desk.out.effects.push(Effect::Save);
        } else if name == "wq" || name == "wqa" || is("xit", "x") || is("xall", "xa") {
            desk.out.effects.extend([Effect::Save, Effect::Close]);
        } else if is("quit", "q") || is("qall", "qa") || is("close", "clo") {
            desk.out.effects.push(Effect::Close);
        } else if is("set", "se") || is("setlocal", "setl") || is("setglobal", "setg") {
            if let Some(shown) = self.options.set(argument, &mut self.text_width)? {
                let shown = Message::Listing(shown);
                desk.out.effects.push(Effect::Say(shown));
            }
        } else if is("undo", "u") {
            desk.out.effects.push(Effect::Undo(1));
        } else if is("redo", "red") {
            desk.out.effects.push(Effect::Redo(1));
        } else if is("nohlsearch", "noh") {
            desk.out.effects.push(Effect::Highlight(None));
        } else if is("startinsert", "star") {
            self.type_on(desk);
        } else if is("substitute", "s") || name == "s" {
            self.substitute(&rest[end..], lines, desk)?;
        } else if is("global", "g") || is("vglobal", "v") {
            let turned = name.starts_with('v') || rest[end..].starts_with('!');
            let body = rest[end..].trim_start_matches('!');
            self.global(body, everywhere, !turned, desk)?;
        } else if is("normal", "norm") {
            let keys = keys_of(rest[end..].strip_prefix(' ').unwrap_or_default());
            self.on_lines(lines, line.given.is_some(), desk, |engine, desk| {
                engine.play(&keys, 1, desk);
                if engine.mode.types() {
                    engine.finish_typing(desk);
                }
                engine.mode = Mode::Normal;
                desk.out.failed = false;
                Ok(())
            })?;
        } else if is("delete", "d") || is("yank", "y") {
            let operator = match name.starts_with('d') {
                true => Operator::Delete,
                false => Operator::Yank,
            };
            self.take_lines(operator, lines, argument, desk);
        } else if is("join", "j") {
            let last = lines.last.max(lines.first + 1);
            operate::join(desk.sheet, lines.first, last, true);
        } else if is("put", "pu") {
            let register = argument.chars().next();
            let held = self.registers.get(register, desk.clipboard);
            let mut held = held.ok_or_else(unknown)?;
            held.shape = super::registers::Shape::Lines;
            desk.sheet.cursor.line = lines.last;
            paste(desk.sheet, &held, 1, true, false, false);
        } else if is("move", "m") || is("copy", "co") || name == "t" {
            let target = self.address(argument, desk.sheet);
            let target = target.and_then(|(line, _)| line).ok_or_else(unknown)?;
            let below = usize::from(argument != "0");
            transfer(lines, target + below, name.starts_with('m'), desk.sheet);
        } else if is("sort", "sor") {
            let text = (everywhere.first..=everywhere.last)
                .map(|line| desk.sheet.line(line).to_owned())
                .collect();
            let text = sorted(text, &rest[end..]);
            desk.sheet
                .rewrite(everywhere.first..everywhere.last + 1, text);
            go(everywhere.first, desk.sheet);
        } else if name == "k" || is("mark", "ma") {
            let mark = argument.chars().next().ok_or_else(unknown)?;
            self.placed.push((mark, Spot::new(lines.last, 0)));
        } else if is("delmarks", "delm") {
            self.forget_marks(argument, rest[end..].starts_with('!'));
        } else if is("marks", "marks") {
            let shown = self.marks.iter().filter(|(name, _)| **name != '`');
            let shown =
                shown.map(|(name, spot)| format!("{name} {}:{}", spot.line + 1, spot.column));
            let listing = shown.collect::<Vec<_>>().join("   ");
            desk.out
                .effects
                .push(Effect::Say(Message::Listing(listing)));
        } else if is("registers", "reg") || is("display", "di") {
            let shown = self.registers.listed().into_iter();
            let shown = shown.map(|(name, text)| {
                let text: String = text.replace('\n', "^J").chars().take(40).collect();
                format!("\"{name} {text}")
            });
            let listing = shown.collect::<Vec<_>>().join("   ");
            desk.out
                .effects
                .push(Effect::Say(Message::Listing(listing)));
        } else {
            return Err(unknown());
        }
        Ok(())
    }

    fn run_sign(&mut self, text: &str, lines: Lines, desk: &mut Desk) -> Option<()> {
        let sign = text.chars().next()?;
        match sign {
            '>' | '<' => {
                let times = text.chars().take_while(|letter| *letter == sign).count();
                let operator = match sign {
                    '>' => Operator::Indent,
                    _ => Operator::Outdent,
                };
                let area = Area::Lines(lines.first, lines.last);
                operate::change_text(operator, &area, times, desk.sheet);
            }
            '&' => {
                let last = self.last_substitute.clone()?;
                self.substitute(&last, lines, desk).ok()?;
            }
            _ => return None,
        }
        Some(())
    }

    fn take_lines(&mut self, operator: Operator, lines: Lines, register: &str, desk: &mut Desk) {
        let cursor = desk.sheet.cursor;
        let area = Area::Lines(lines.first, lines.last);
        let name = register.chars().next().filter(|name| !name.is_numeric());
        let held = area.held(desk.sheet);
        let yanked = operator == Operator::Yank;
        self.registers.store(name, held, yanked, desk.clipboard);
        if yanked {
            desk.sheet.cursor = cursor;
        } else {
            operate::remove(&area, desk.sheet);
        }
    }

    fn forget_marks(&mut self, names: &str, all: bool) {
        self.marks.retain(|mark, _| match all {
            true => !mark.is_ascii_lowercase(),
            false => !names.contains(*mark),
        });
    }
}

pub(super) fn go(line: usize, sheet: &mut Sheet) {
    let line = line.min(sheet.len() - 1);
    sheet.cursor = Spot::new(line, sheet.first_text(line));
}

fn transfer(lines: Lines, target: usize, moves: bool, sheet: &mut Sheet) {
    let text: Vec<_> = (lines.first..=lines.last)
        .map(|line| sheet.line(line).to_owned())
        .collect();
    let count = text.len();
    if !moves {
        sheet.rewrite(target..target, text);
        return go(target + count - 1, sheet);
    }
    if (lines.first..=lines.last + 1).contains(&target) {
        return;
    }
    if target > lines.last {
        sheet.rewrite(target..target, text);
        sheet.rewrite(lines.first..lines.last + 1, Vec::new());
        go(target - 1, sheet);
    } else {
        sheet.rewrite(lines.first..lines.last + 1, Vec::new());
        sheet.rewrite(target..target, text);
        go(target + count - 1, sheet);
    }
}
