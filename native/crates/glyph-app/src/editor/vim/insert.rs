use super::{
    area::Area,
    command::InsertAt,
    engine::{Desk, Engine},
    sheet::{Spot, indent_of, width},
    typing::Column,
};

impl Engine {
    pub(super) fn insert(&mut self, at: InsertAt, times: usize, desk: &mut Desk) {
        if self.mode.is_visual() {
            return self.insert_beside_selection(at, times, desk);
        }
        let sheet = &mut *desk.sheet;
        let cursor = sheet.cursor;
        let line = cursor.line;
        let column = match at {
            InsertAt::Cursor | InsertAt::SelectionStart | InsertAt::SelectionEnd => cursor.column,
            InsertAt::After => sheet.next_column(cursor),
            InsertAt::FirstText => width(indent_of(sheet.line(line))),
            InsertAt::LineStart => 0,
            InsertAt::LineEnd => sheet.width(line),
            InsertAt::LastPlace => {
                sheet.cursor = sheet.inside(self.marks.get(&'^').copied().unwrap_or(cursor));
                return self.begin_typing(times, None, None, desk);
            }
            InsertAt::LineBelow | InsertAt::LineAbove => {
                let lead = indent_of(sheet.line(line)).to_owned();
                let target = line + usize::from(at == InsertAt::LineBelow);
                sheet.cursor = Spot::new(target, width(&lead));
                sheet.rewrite(target..target, vec![lead]);
                return self.begin_typing(times, Some(at), None, desk);
            }
        };
        sheet.cursor = Spot::new(line, column);
        self.begin_typing(times, None, None, desk);
    }

    fn insert_beside_selection(&mut self, at: InsertAt, times: usize, desk: &mut Desk) {
        let area = self.selected(desk.sheet);
        self.leave_visual(desk.sheet);
        let before = matches!(at, InsertAt::SelectionStart | InsertAt::LineStart);
        if let Area::Block {
            first,
            last,
            left,
            right,
        } = area
        {
            let column = match (before, right) {
                (true, _) => Some(left),
                (false, usize::MAX) => None,
                (false, right) => Some(right),
            };
            let room = desk.sheet.width(first);
            let target = column.unwrap_or(room);
            if target > room {
                let blank = " ".repeat(target - room);
                desk.sheet.put(Spot::new(first, room), &blank);
            }
            desk.sheet.cursor = Spot::new(first, target);
            let block = Column {
                first,
                last,
                at: column,
                pads: !before,
            };
            return self.begin_typing(times, None, Some(block), desk);
        }
        desk.sheet.cursor = match (area, before) {
            (area, true) => area.start(),
            (Area::Letters(_, to), false) => to,
            (area, false) => {
                let last = *area.lines().end();
                Spot::new(last, desk.sheet.width(last))
            }
        };
        self.begin_typing(times, None, None, desk);
    }
}
