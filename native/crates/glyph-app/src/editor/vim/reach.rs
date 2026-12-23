use super::{
    engine::{Desk, Engine},
    motion::{self, Motion},
    outcome::{Effect, Message},
    search::{Search, word_text},
    sheet::Spot,
    words,
};

const JUMPS: usize = 100;

impl Engine {
    pub(super) fn jump_from(&mut self, spot: Spot) {
        self.jumps.retain(|jump| jump.line != spot.line);
        self.jumps.push(spot);
        if self.jumps.len() > JUMPS {
            self.jumps.remove(0);
        }
        self.jump_at = self.jumps.len();
        self.placed.extend([('\'', spot), ('`', spot)]);
    }

    pub(super) fn reach(
        &mut self,
        motion: Motion,
        count: Option<usize>,
        desk: &mut Desk,
        waiting: bool,
    ) -> Option<Spot> {
        let sheet = &*desk.sheet;
        let (from, times) = (sheet.cursor, count.unwrap_or(1).max(1));
        let spot = match motion {
            Motion::Down | Motion::Up => {
                let line = match motion {
                    Motion::Down => (from.line + 1 < sheet.len())
                        .then(|| (from.line + times).min(sheet.len() - 1))?,
                    _ => (from.line > 0).then(|| from.line.saturating_sub(times))?,
                };
                let column = *self.column.get_or_insert(from.column);
                sheet.resting(Spot::new(line, column))
            }
            Motion::Seek(sought) => {
                self.sought = Some(sought);
                motion::seek(sheet, from, sought, times, false)?
            }
            Motion::SeekAgain { same_way } => {
                let mut sought = self.sought?;
                sought.forward = sought.forward == same_way;
                motion::seek(sheet, from, sought, times, true)?
            }
            Motion::Mark { name, line } => {
                let spot = sheet.inside(*self.marks.get(&name)?);
                match line {
                    true => Spot::new(spot.line, sheet.first_text(spot.line)),
                    false => spot,
                }
            }
            Motion::Under { forward, whole } => {
                let word = words::under(sheet, from)?;
                let text = word_text(sheet, from.line, word);
                self.search = Search::word(&text, whole, forward);
                let start = Spot::new(from.line, word.0);
                self.found(true, times, start, desk)?
            }
            Motion::Found { same_way } => self.found(same_way, times, from, desk)?,
            motion => motion::resolve(motion, sheet, from, count, waiting)?,
        };
        if motion.jumps() && !waiting {
            self.jump_from(from);
        }
        Some(spot)
    }

    pub(super) fn found(
        &mut self,
        same_way: bool,
        times: usize,
        from: Spot,
        desk: &mut Desk,
    ) -> Option<Spot> {
        let search = self.search.as_ref()?;
        let forward = search.forward == same_way;
        let mut spot = from;
        for _ in 0..times {
            match search.next(desk.sheet, spot, forward) {
                Some(hit) => spot = hit.from,
                None => {
                    let pattern = Message::NotFound(search.pattern.clone());
                    desk.out.effects.push(Effect::Say(pattern));
                    return None;
                }
            }
        }
        let shown = (search.pattern.clone(), search.any_case);
        desk.out.effects.push(Effect::Highlight(Some(shown)));
        Some(spot)
    }
}
