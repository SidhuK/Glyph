use super::{
    area::Area,
    command::{Act, Command, Mode, Prompt},
    engine::{Desk, Engine},
    motion::Span,
    object, operate,
    outcome::Effect,
    paste::paste,
    registers::Shape,
    sheet::{Spot, width},
};

impl Engine {
    pub(super) fn act(&mut self, command: Command, act: Act, desk: &mut Desk) {
        let times = command.times();
        let cursor = desk.sheet.cursor;
        match act {
            Act::Insert(at) => self.insert(at, times, desk),
            Act::Replacing => {
                self.mode = Mode::Replace;
                self.begin_typing(times, None, None, desk);
            }
            Act::Visual(mode) if self.mode == mode => self.leave_visual(desk.sheet),
            Act::Visual(mode) => {
                if !self.mode.is_visual() {
                    self.anchor = cursor;
                }
                self.mode = mode;
            }
            Act::Reselect => {
                let (Some(from), Some(to)) = (self.marks.get(&'<'), self.marks.get(&'>')) else {
                    return desk.out.fail();
                };
                (self.anchor, desk.sheet.cursor) = (*from, *to);
                self.mode = self.last_visual;
            }
            Act::OtherEnd => std::mem::swap(&mut self.anchor, &mut desk.sheet.cursor),
            Act::Select { object, around } => {
                let region = object::region(object, around, desk.sheet, cursor, times);
                let Some((from, to, span)) = region else {
                    return desk.out.fail();
                };
                if self.anchor == cursor {
                    self.anchor = from;
                }
                if span == Span::Lines {
                    self.mode = Mode::VisualLine;
                    desk.sheet.cursor = to;
                } else {
                    desk.sheet.cursor = match to.column {
                        0 if to.line > 0 => Spot::new(to.line - 1, desk.sheet.width(to.line - 1)),
                        _ => Spot::new(to.line, desk.sheet.previous_column(to)),
                    };
                }
            }
            Act::SelectFound { same_way } => self.select_found(same_way, desk),
            Act::Paste {
                after,
                follow,
                indent,
            } => self.paste(command, (after, follow, indent), desk),
            Act::Letter(letter) => self.replace_letters(letter, times, desk),
            Act::Join { spaces } => {
                let (first, last) = if self.mode.is_visual() {
                    let lines = self.selected(desk.sheet).lines();
                    (*lines.start(), *lines.end())
                } else {
                    (cursor.line, cursor.line + times.max(2) - 1)
                };
                self.leave_visual(desk.sheet);
                if !operate::join(desk.sheet, first, last, spaces) {
                    desk.out.fail();
                }
            }
            Act::Undo => desk.out.effects.push(Effect::Undo(times)),
            Act::Redo => desk.out.effects.push(Effect::Redo(times)),
            Act::Repeat => self.repeat(command.count, desk),
            Act::Add { up } => {
                let by = i64::try_from(times).unwrap_or(1);
                self.leave_visual(desk.sheet);
                if !operate::add_to_number(desk.sheet, if up { by } else { -by }) {
                    desk.out.fail();
                }
            }
            Act::Mark(name) => self.placed.push((name, cursor)),
            Act::Record(name) => self.recording = Some((name, Vec::new())),
            Act::StopRecording => {
                if let Some((name, mut keys)) = self.recording.take() {
                    keys.pop();
                    self.registers.record(name, keys);
                }
            }
            Act::Play(name) => self.play_register(name, times, desk),
            Act::Jump { older } => self.jump(older, times, desk),
            Act::Ask(prompt) => {
                let lead = match prompt {
                    Prompt::Command if self.mode.is_visual() => {
                        self.leave_visual(desk.sheet);
                        "'<,'>".to_owned()
                    }
                    Prompt::Command if command.count.is_some() => {
                        format!(".,.+{}", times - 1)
                    }
                    _ => String::new(),
                };
                desk.out.effects.push(Effect::Ask(prompt, lead));
            }
            Act::View(view) => desk.out.effects.push(Effect::View(view, command.count)),
            Act::Stop => {
                self.leave_visual(desk.sheet);
                self.once = false;
            }
            Act::Nothing => {}
        }
    }

    fn select_found(&mut self, same_way: bool, desk: &mut Desk) {
        let cursor = desk.sheet.cursor;
        let hit = self.search.as_ref().and_then(|search| {
            let forward = search.forward == same_way;
            let here = search.hit_at(desk.sheet, cursor);
            here.or_else(|| search.next(desk.sheet, cursor, forward))
        });
        let Some(hit) = hit else {
            return desk.out.fail();
        };
        self.anchor = hit.from;
        self.mode = Mode::Visual;
        desk.sheet.cursor = Spot::new(hit.to.line, desk.sheet.previous_column(hit.to));
    }

    fn paste(&mut self, command: Command, how: (bool, bool, bool), desk: &mut Desk) {
        let (after, follow, indent) = how;
        let Some(held) = self.registers.get(command.register, desk.clipboard) else {
            return desk.out.fail();
        };
        let times = command.times();
        if !self.mode.is_visual() {
            paste(desk.sheet, &held, times, after, follow, indent);
            return self.placed.push(('.', desk.sheet.cursor));
        }
        let area = self.selected(desk.sheet);
        self.leave_visual(desk.sheet);
        let removed = area.held(desk.sheet);
        let mut held = held;
        match (&area, held.shape) {
            (Area::Lines(first, last), _) => {
                let (first, rest) = (*first, desk.sheet.len() - 1 - *last);
                operate::remove(&area, desk.sheet);
                held.shape = Shape::Lines;
                let below = rest == 0 && first > 0;
                paste(desk.sheet, &held, times, below, follow, indent);
                if first == 0 && rest == 0 {
                    let end = desk.sheet.len() - 1;
                    desk.sheet.rewrite(end..end + 1, Vec::new());
                }
            }
            (_, Shape::Lines) => {
                operate::remove(&area, desk.sheet);
                held.shape = Shape::Letters;
                held.text.insert(0, '\n');
                paste(desk.sheet, &held, times, false, follow, indent);
                desk.sheet.cursor = Spot::new(area.start().line + 1, 0);
            }
            _ => {
                operate::remove(&area, desk.sheet);
                paste(desk.sheet, &held, times, false, follow, indent);
            }
        }
        if after {
            self.registers.store(None, removed, false, desk.clipboard);
        }
    }

    fn replace_letters(&mut self, letter: char, times: usize, desk: &mut Desk) {
        let cursor = desk.sheet.cursor;
        if self.mode.is_visual() {
            let area = self.selected(desk.sheet);
            self.leave_visual(desk.sheet);
            let same = letter.to_string();
            area.map(desk.sheet, |text| {
                let changed = text.split('\n').map(|line| same.repeat(width(line)));
                changed.collect::<Vec<_>>().join("\n")
            });
            desk.sheet.cursor = area.start();
            return;
        }
        let end = Spot::new(cursor.line, cursor.column + times);
        if end.column > desk.sheet.width(cursor.line) {
            return desk.out.fail();
        }
        desk.sheet.cut(cursor, end);
        if letter == '\n' {
            desk.sheet.cursor = desk.sheet.put(cursor, "\n");
            return;
        }
        let end = desk.sheet.put(cursor, &letter.to_string().repeat(times));
        desk.sheet.cursor = Spot::new(end.line, desk.sheet.previous_column(end));
    }

    fn repeat(&mut self, count: Option<usize>, desk: &mut Desk) {
        let Some(mut done) = self.done.clone() else {
            return desk.out.fail();
        };
        if count.is_some() {
            done.command.count = count;
            if let Some(done) = &mut self.done {
                done.command.count = count;
            }
        }
        self.replay = Some(done.typed);
        self.run(done.command, desk);
        self.replay = None;
    }

    fn jump(&mut self, older: bool, times: usize, desk: &mut Desk) {
        for _ in 0..times {
            let next = if older {
                self.jump_at.checked_sub(1)
            } else {
                Some(self.jump_at + 1)
            };
            let Some(spot) = next.and_then(|at| self.jumps.get(at).copied()) else {
                return desk.out.fail();
            };
            if older && self.jump_at == self.jumps.len() {
                self.jumps.push(desk.sheet.cursor);
            }
            self.jump_at = next.unwrap_or(0);
            desk.sheet.cursor = desk.sheet.inside(spot);
        }
    }
}
