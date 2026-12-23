use super::super::tree::{text_of, Element, Name, Tag};

pub(super) const MOST_COLUMNS: usize = 63;
const NARROWEST: i32 = 280;
const LONGEST_WORD: usize = 16;
const LONGEST_TEXT: usize = 42;
const SHORTEST_TEXT: usize = 4;

pub(super) enum Slot<'a> {
    Cell {
        cells: Vec<&'a Element>,
        span: usize,
        starts_rows: bool,
    },
    Covered {
        span: usize,
    },
    Empty,
}

pub(super) struct Row<'a> {
    pub is_header: bool,
    pub slots: Vec<Slot<'a>>,
}

pub(super) struct Grid<'a> {
    pub rows: Vec<Row<'a>>,
    pub columns: usize,
}

impl Slot<'_> {
    pub fn span(&self) -> usize {
        match self {
            Self::Cell { span, .. } | Self::Covered { span } => *span,
            Self::Empty => 1,
        }
    }
}

fn count(cell: &Element, name: Name, most: usize) -> usize {
    let count = cell.get(name).and_then(|count| count.trim().parse().ok());
    count.unwrap_or(1).clamp(1, most)
}

fn source_rows(table: &Element) -> Vec<(bool, &Element)> {
    let mut rows = Vec::new();
    for part in table.elements() {
        match part.tag {
            Tag::Tr => rows.push((false, part)),
            Tag::Thead | Tag::Tbody | Tag::Tfoot => {
                let own = part.elements().filter(|row| row.tag == Tag::Tr);
                rows.extend(own.map(|row| (part.tag == Tag::Thead, row)));
            }
            _ => {}
        }
    }
    rows
}

impl<'a> Grid<'a> {
    pub fn read(table: &'a Element) -> Self {
        let source = source_rows(table);
        let last = source.len();
        let mut held: Vec<(usize, usize)> = vec![(0, 0); MOST_COLUMNS];
        let mut rows = Vec::with_capacity(last);
        for (index, (is_header, row)) in source.into_iter().enumerate() {
            let mut slots: Vec<Slot<'a>> = Vec::new();
            let mut at = 0;
            let mut cover = |at: &mut usize, slots: &mut Vec<Slot<'a>>| {
                while *at < MOST_COLUMNS && held[*at].0 > 0 {
                    let span = held[*at].1;
                    held[*at].0 -= 1;
                    slots.push(Slot::Covered { span });
                    *at += span;
                }
            };
            let cells = row
                .elements()
                .filter(|cell| matches!(cell.tag, Tag::Td | Tag::Th));
            let mut starts = Vec::new();
            for cell in cells {
                cover(&mut at, &mut slots);
                if at >= MOST_COLUMNS {
                    let last = slots.iter_mut().rev().find_map(|slot| match slot {
                        Slot::Cell { cells, .. } => Some(cells),
                        _ => None,
                    });
                    if let Some(cells) = last {
                        cells.push(cell);
                    }
                    continue;
                }
                let span = count(cell, Name::Colspan, MOST_COLUMNS - at);
                let tall = count(cell, Name::Rowspan, last - index);
                starts.push((at, tall - 1, span));
                let starts_rows = tall > 1;
                slots.push(Slot::Cell {
                    cells: vec![cell],
                    span,
                    starts_rows,
                });
                at += span;
            }
            while at < MOST_COLUMNS {
                cover(&mut at, &mut slots);
                at += 1;
            }
            for (at, tall, span) in starts {
                held[at] = (tall, span);
            }
            rows.push(Row { is_header, slots });
        }
        let width = |row: &Row<'_>| row.slots.iter().map(Slot::span).sum::<usize>();
        let columns = rows.iter().map(width).max().unwrap_or(0).min(MOST_COLUMNS);
        for row in &mut rows {
            for _ in width(row)..columns {
                row.slots.push(Slot::Empty);
            }
        }
        Self { rows, columns }
    }

    pub fn widths(&self, room: i32) -> Vec<i32> {
        let mut weights = vec![SHORTEST_TEXT; self.columns];
        for row in &self.rows {
            let mut at = 0;
            for slot in &row.slots {
                if let Slot::Cell { cells, span: 1, .. } = slot {
                    let text = text_of(&cells[0].children);
                    let word = text
                        .split_whitespace()
                        .map(|word| word.chars().count())
                        .max();
                    let word = word.unwrap_or(0).min(LONGEST_WORD);
                    let length = text.trim().chars().count().min(LONGEST_TEXT);
                    weights[at] = weights[at].max(length).max(word + 2);
                }
                at += slot.span();
            }
        }
        let columns = i32::try_from(self.columns).unwrap_or(1).max(1);
        let narrowest = NARROWEST.min(room / columns);
        let shared = (room - narrowest * columns).max(0) as f32;
        let all: usize = weights.iter().sum();
        let share = |weight: &usize| narrowest + (shared * *weight as f32 / all as f32) as i32;
        weights.iter().map(share).collect()
    }
}
