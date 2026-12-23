use super::engine::{Letter, PageText};

const LINE_WEIGHT: f32 = 1000.;
const COLUMN_GAP: f32 = 2.;
const GRAB_MARGIN: f32 = 2.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    pub page: usize,
    pub letter: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Mark,
    pub head: Mark,
}

fn outside(value: f32, low: f32, high: f32) -> f32 {
    (low - value).max(value - high).max(0.)
}

impl PageText {
    pub fn mark_at(&self, [x, y]: [f32; 2]) -> usize {
        let away = |letter: &Letter| {
            let [left, top, right, bottom] = letter.rect;
            let (beside, above) = (outside(x, left, right), outside(y, top, bottom));
            if letter.forward[1].abs() > letter.forward[0].abs() {
                beside * LINE_WEIGHT + above
            } else {
                above * LINE_WEIGHT + beside
            }
        };
        let nearest = self
            .letters
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
        nearest.map_or(0, |(index, letter)| {
            let [left, top, right, bottom] = letter.rect;
            let from_middle = [x - (left + right) / 2., y - (top + bottom) / 2.];
            let forward = letter.forward;
            let along = from_middle[0] * forward[0] + from_middle[1] * forward[1];
            index + usize::from(along > 0.)
        })
    }

    pub fn is_over(&self, [x, y]: [f32; 2]) -> bool {
        self.letters.iter().any(|letter| {
            let [left, top, right, bottom] = letter.rect;
            outside(x, left, right) <= GRAB_MARGIN && outside(y, top, bottom) == 0.
        })
    }

    pub fn word_at(&self, at: [f32; 2]) -> (usize, usize) {
        let mark = self.mark_at(at);
        let is_part = |index: usize| {
            let letter = &self.letters[index];
            let text = &self.text[letter.text.clone()];
            text.chars().all(char::is_alphanumeric)
        };
        let joined =
            |one: usize, next: usize| self.letters[one].text.end == self.letters[next].text.start;
        let mut start = mark.min(self.letters.len());
        let mut end = start;
        while start > 0 && is_part(start - 1) && (start == mark || joined(start - 1, start)) {
            start -= 1;
        }
        while end < self.letters.len() && is_part(end) && (end == start || joined(end - 1, end)) {
            end += 1;
        }
        if start == end && end < self.letters.len() {
            end += 1;
        }
        (start, end)
    }

    pub fn line_at(&self, at: [f32; 2]) -> (usize, usize) {
        let mark = self.mark_at(at).min(self.letters.len().saturating_sub(1));
        let Some(line) = self.letters.get(mark).map(|letter| letter.line) else {
            return (0, 0);
        };
        let start = self.letters.partition_point(|letter| letter.line < line);
        let end = self.letters.partition_point(|letter| letter.line <= line);
        (start, end)
    }

    pub fn boxes(&self, from: usize, to: usize) -> Vec<[f32; 4]> {
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        let mut line = None;
        let to = to.min(self.letters.len());
        for letter in &self.letters[from.min(to)..to] {
            let [left, top, right, bottom] = letter.rect;
            let joins = line == Some(letter.line)
                && boxes.last().is_some_and(|last| {
                    let gap = outside(left, last[0], last[2]);
                    gap <= (bottom - top) * COLUMN_GAP
                });
            match boxes.last_mut().filter(|_| joins) {
                Some(last) => {
                    *last = [
                        last[0].min(left),
                        last[1].min(top),
                        last[2].max(right),
                        last[3].max(bottom),
                    ];
                }
                None => boxes.push(letter.rect),
            }
            line = Some(letter.line);
        }
        boxes.retain(|[left, _, right, _]| right > left);
        boxes
    }

    pub fn slice(&self, from: usize, to: usize) -> &str {
        let to = to.min(self.letters.len());
        if from >= to {
            return "";
        }
        &self.text[self.letters[from].text.start..self.letters[to - 1].text.end]
    }
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn ends(&self) -> (Mark, Mark) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub fn on(&self, page: usize) -> Option<(usize, usize)> {
        let (start, end) = self.ends();
        if self.is_empty() || !(start.page..=end.page).contains(&page) {
            return None;
        }
        let from = if page == start.page { start.letter } else { 0 };
        let to = if page == end.page {
            end.letter
        } else {
            usize::MAX
        };
        Some((from, to))
    }
}
