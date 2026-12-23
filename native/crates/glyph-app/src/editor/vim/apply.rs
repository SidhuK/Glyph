use super::{
    area::{Area, of_motion},
    command::{Command, InsertAt, Mode, Operator, Target, What},
    engine::{Desk, Engine, Extent},
    motion::{Motion, Span},
    object, operate,
    options::width_or_default,
    reindent::reindent,
    sheet::{Sheet, Spot, indent_of, width},
    typing::Column,
    words::{Kind, kind},
};

impl Engine {
    pub(super) fn extent(&self, sheet: &Sheet) -> Option<Extent> {
        if !self.mode.is_visual() {
            return self.done.as_ref().and_then(|done| done.extent);
        }
        let (from, to) = (self.anchor.min(sheet.cursor), self.anchor.max(sheet.cursor));
        let columns = match (self.mode, from.line == to.line) {
            (Mode::VisualBlock, _) => self.anchor.column.abs_diff(sheet.cursor.column),
            (_, true) => to.column - from.column,
            (_, false) => to.column,
        };
        Some(Extent {
            mode: self.mode,
            lines: to.line - from.line,
            columns,
            to_line_end: self.to_line_end(),
        })
    }

    pub(super) fn selected(&self, sheet: &Sheet) -> Area {
        Area::selected(
            sheet,
            self.mode,
            self.anchor,
            sheet.cursor,
            self.to_line_end(),
        )
    }

    pub(super) fn leave_visual(&mut self, sheet: &Sheet) {
        if self.mode.is_visual() {
            let (from, to) = (self.anchor.min(sheet.cursor), self.anchor.max(sheet.cursor));
            self.placed.extend([('<', from), ('>', to)]);
            self.last_visual = self.mode;
            self.mode = Mode::Normal;
        }
    }

    pub(super) fn select_like(&mut self, extent: Extent, sheet: &mut Sheet) {
        let from = sheet.cursor;
        let line = (from.line + extent.lines).min(sheet.len() - 1);
        let column = match (extent.mode, extent.lines) {
            (Mode::VisualBlock, _) | (_, 0) => from.column + extent.columns,
            _ => extent.columns,
        };
        self.mode = extent.mode;
        self.anchor = from;
        self.column = extent.to_line_end.then_some(usize::MAX);
        sheet.cursor = match extent.mode {
            Mode::VisualBlock => Spot::new(line, column),
            _ => sheet.resting(Spot::new(line, column)),
        };
    }

    fn area(&mut self, command: Command, desk: &mut Desk) -> Option<Area> {
        let What::Operate(operator, target) = command.what else {
            return None;
        };
        let (cursor, times) = (desk.sheet.cursor, command.times());
        Some(match target {
            Target::Lines => {
                let last = (cursor.line + times - 1).min(desk.sheet.len() - 1);
                Area::Lines(cursor.line, last)
            }
            Target::Selection => self.selected(desk.sheet),
            Target::SelectedLines => {
                let lines = self.selected(desk.sheet).lines();
                Area::Lines(*lines.start(), *lines.end())
            }
            Target::Object { object, around } => {
                let (from, to, span) = object::region(object, around, desk.sheet, cursor, times)?;
                match span {
                    Span::Lines => Area::Lines(from.line, to.line),
                    _ => Area::Letters(from, to),
                }
            }
            Target::Motion(motion) => {
                if let Motion::Word { big } = motion
                    && operator == Operator::Change
                    && let Some(letter) = desk.sheet.letter(cursor)
                    && kind(letter, big) != Kind::Blank
                {
                    return Area::changed_words(desk.sheet, cursor, big, times);
                }
                let reached = self.reach(motion, command.count, desk, true);
                let to = match (reached, motion) {
                    (Some(to), _) => to,
                    (None, Motion::Right | Motion::Left) if operator == Operator::Change => cursor,
                    (None, _) => return None,
                };
                of_motion(desk.sheet, operator, motion, cursor, to)
            }
        })
    }

    pub(super) fn operate(
        &mut self,
        command: Command,
        operator: Operator,
        target: Target,
        desk: &mut Desk,
    ) {
        let selected = matches!(target, Target::Selection | Target::SelectedLines);
        if selected
            && !self.mode.is_visual()
            && let Some(extent) = self.done.as_ref().and_then(|done| done.extent)
        {
            self.select_like(extent, desk.sheet);
        }
        let cursor = desk.sheet.cursor;
        let Some(area) = self.area(command, desk) else {
            return desk.out.fail();
        };
        if area.is_empty() && !matches!(operator, Operator::Change) {
            return desk.out.fail();
        }
        self.leave_visual(desk.sheet);
        let taken = matches!(
            operator,
            Operator::Delete | Operator::Change | Operator::Yank
        );
        if taken && !area.is_empty() {
            let held = area.held(desk.sheet);
            let yanked = operator == Operator::Yank;
            self.registers
                .store(command.register, held, yanked, desk.clipboard);
        }
        self.placed.push(('[', area.start()));
        match operator {
            Operator::Yank => {
                desk.sheet.cursor = match area {
                    Area::Lines(first, _) if !selected => Spot::new(first, cursor.column),
                    area => area.start(),
                };
            }
            Operator::Delete => {
                operate::remove(&area, desk.sheet);
                self.placed.push(('.', desk.sheet.cursor));
            }
            Operator::Change => self.change(&area, desk),
            Operator::Reindent => reindent(area.lines(), desk.sheet),
            Operator::Wrap { stay } => {
                operate::wrap(&area, width_or_default(self.text_width), desk.sheet);
                if stay {
                    desk.sheet.cursor = cursor;
                }
            }
            operator => {
                let times = if selected { command.times() } else { 1 };
                operate::change_text(operator, &area, times, desk.sheet);
                if (operator, target) == (Operator::Swap, Target::Motion(Motion::Right)) {
                    let moved = cursor.column + command.times();
                    desk.sheet.cursor = Spot::new(cursor.line, moved);
                }
            }
        }
    }

    fn change(&mut self, area: &Area, desk: &mut Desk) {
        match *area {
            Area::Lines(first, last) => {
                let lead = indent_of(desk.sheet.line(first)).to_owned();
                let column = width(&lead);
                desk.sheet.rewrite(first..last + 1, vec![lead]);
                desk.sheet.cursor = Spot::new(first, column);
                self.begin_typing(1, Some(InsertAt::FirstText), None, desk);
            }
            Area::Letters(..) => {
                operate::remove(area, desk.sheet);
                self.begin_typing(1, None, None, desk);
            }
            Area::Block {
                first, last, left, ..
            } => {
                operate::remove(area, desk.sheet);
                let block = Column {
                    first,
                    last,
                    at: Some(left),
                    pads: false,
                };
                self.begin_typing(1, None, Some(block), desk);
            }
        }
    }
}
