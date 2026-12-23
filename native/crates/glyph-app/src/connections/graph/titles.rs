use std::collections::HashMap;

use gpui::{Point, Size};

use super::focus::Titles;

const LONGEST_TITLE: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Space,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleGrid {
    pub density: f32,
    pub cell: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub node: usize,
    pub id: &'a str,
    pub size: f32,
    pub fitted: Point<f32>,
}

impl Variant {
    fn share(threshold: u32) -> f32 {
        threshold.min(100) as f32 / 100.
    }

    pub fn grid(self, threshold: u32) -> TitleGrid {
        let share = Self::share(threshold);
        match self {
            Self::Local => TitleGrid {
                density: 1.1,
                cell: 88.,
            },
            Self::Space => TitleGrid {
                density: 0.6 + share * 3.,
                cell: (180. - share * 100.).round(),
            },
        }
    }

    pub fn titles(self, threshold: u32, ratio: f32) -> Titles {
        match self {
            Self::Local => Titles {
                resting: true,
                dots: true,
            },
            Self::Space if threshold == 0 => Titles::default(),
            Self::Space => Titles {
                resting: true,
                dots: ratio <= 0.35 + Self::share(threshold) * 0.6,
            },
        }
    }
}

impl TitleGrid {
    pub fn chosen(
        &self,
        mut candidates: Vec<Candidate>,
        area: Size<f32>,
        ratio: f32,
    ) -> Vec<usize> {
        let per_cell = (self.density / (ratio * ratio)).ceil() as usize;
        let columns = (area.width / self.cell).ceil();
        candidates.sort_by(|left, right| {
            let by_size = right.size.total_cmp(&left.size);
            by_size.then_with(|| left.id.cmp(right.id))
        });
        let mut taken: HashMap<i64, usize> = HashMap::new();
        candidates.retain(|candidate| {
            let (column, row) = (
                candidate.fitted.x / self.cell,
                candidate.fitted.y / self.cell,
            );
            let cell = (row.floor() * columns + column.floor()) as i64;
            let count = taken.entry(cell).or_default();
            *count += 1;
            *count <= per_cell
        });
        candidates.iter().map(|candidate| candidate.node).collect()
    }
}

pub fn shortened(title: &str) -> String {
    let title = title.replace(char::is_control, " ");
    if title.encode_utf16().count() <= LONGEST_TITLE {
        return title;
    }
    let mut units = 0;
    let kept = title.chars().take_while(|character| {
        units += character.len_utf16();
        units < LONGEST_TITLE
    });
    kept.chain(['…']).collect()
}
