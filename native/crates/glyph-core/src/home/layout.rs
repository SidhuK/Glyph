use crate::note_text::preview_lines::preview_lines;

pub const FOLDER_WIDTH: f32 = 118.0;
pub const FOLDER_HEIGHT: f32 = 87.0;
pub const FOLDER_PEEK: f32 = 34.0;
pub const FOLDER_LABEL_HEIGHT: f32 = 50.0;
pub const MAX_CARD_LINES: usize = 8;

const LEAST_SHELF_COLUMNS: usize = 5;
const WIDE_SHELF_COLUMNS: usize = 10;
const WIDE_SHELF_WIDTH: f32 = 860.0;
const LEAST_FOLDER_GAP: f32 = 18.0;
const MOST_FOLDER_GAP: f32 = 34.0;
const FOLDER_ROW_GAP: f32 = 20.0;
const CARD_GAP: f32 = 16.0;
const LEAST_CARD_WIDTH: f32 = 206.0;
const MOST_CARD_COLUMNS: usize = 5;
const CARD_CHROME_HEIGHT: f32 = 47.0;
const CARD_LINES_GAP: f32 = 6.0;
const CARD_FOOT_HEIGHT: f32 = 27.0;
const LINE_HEIGHT: f32 = 19.0;
const LETTER_WIDTH: f32 = 6.15;
const CARD_PADDING: f32 = 34.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfLayout {
    pub spots: Vec<Spot>,
    pub scale: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardSpot {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub is_cut: bool,
    pub has_foot: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardContent<'a> {
    pub line_lengths: Option<&'a [usize]>,
    pub has_foot: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardLayout {
    pub spots: Vec<CardSpot>,
    pub card_width: f32,
    pub height: f32,
}

impl ShelfLayout {
    pub fn folder_mouth(&self, index: usize, shelf_top: f32) -> Option<Spot> {
        self.spots.get(index).map(|spot| Spot {
            x: spot.x + FOLDER_WIDTH / 2.0 * self.scale,
            y: shelf_top + spot.y + (FOLDER_PEEK + FOLDER_HEIGHT / 2.0) * self.scale,
        })
    }
}

pub fn layout_shelf(count: usize, width: f32) -> ShelfLayout {
    let filling = ((width + MOST_FOLDER_GAP) / (FOLDER_WIDTH + MOST_FOLDER_GAP)).ceil() as usize;
    let least = if width >= WIDE_SHELF_WIDTH {
        WIDE_SHELF_COLUMNS
    } else {
        LEAST_SHELF_COLUMNS
    };
    let rows = count.div_ceil(least.max(filling)).max(1);
    let columns = count.div_ceil(rows).max(count.min(filling)).max(1);
    let gaps = (columns - 1) as f32;
    let room = (width - LEAST_FOLDER_GAP * gaps) / columns as f32;
    let scale = (room / FOLDER_WIDTH).min(1.0);
    let folder_width = FOLDER_WIDTH * scale;
    let spread = if columns > 1 {
        (width - columns as f32 * folder_width) / gaps
    } else {
        0.0
    };
    let gap = spread.min(MOST_FOLDER_GAP);
    let row_height = (FOLDER_PEEK + FOLDER_HEIGHT) * scale + FOLDER_LABEL_HEIGHT + FOLDER_ROW_GAP;
    let spots = (0..count)
        .map(|index| Spot {
            x: (index % columns) as f32 * (folder_width + gap),
            y: (index / columns) as f32 * row_height,
        })
        .collect();
    let height = if count > 0 {
        rows as f32 * row_height
    } else {
        0.0
    };
    ShelfLayout {
        spots,
        scale,
        height,
    }
}

fn is_wide_letter(letter: char) -> bool {
    matches!(letter,
        '\u{1100}'..='\u{11ff}'
        | '\u{2e80}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7af}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ff60}')
}

pub fn measure_preview(preview: &str) -> Vec<usize> {
    preview_lines(preview)
        .iter()
        .take(MAX_CARD_LINES + 1)
        .map(|line| {
            line.text
                .chars()
                .map(|letter| 1 + usize::from(is_wide_letter(letter)))
                .sum()
        })
        .collect()
}

pub fn layout_cards(contents: &[CardContent], width: f32, top: f32) -> CardLayout {
    let fit = ((width + CARD_GAP) / (LEAST_CARD_WIDTH + CARD_GAP)).floor() as usize;
    let columns = fit.clamp(1, MOST_CARD_COLUMNS);
    let card_width = (width - CARD_GAP * (columns - 1) as f32) / columns as f32;
    let letters = (((card_width - CARD_PADDING) / LETTER_WIDTH).floor() as usize).max(1);
    let mut bottoms = vec![top; columns];
    let mut spots = Vec::with_capacity(contents.len());
    for content in contents {
        let (column, y) = bottoms.iter().copied().enumerate().fold(
            (0, f32::INFINITY),
            |lowest, (column, bottom)| {
                if bottom < lowest.1 {
                    (column, bottom)
                } else {
                    lowest
                }
            },
        );
        let needed = content.line_lengths.map(|lengths| {
            let lines = lengths.iter().map(|length| length.div_ceil(letters).max(1));
            lines.sum::<usize>()
        });
        let lines_height = needed.map_or(0.0, |needed| {
            CARD_LINES_GAP + needed.clamp(2, MAX_CARD_LINES) as f32 * LINE_HEIGHT
        });
        let foot_height = if content.has_foot {
            CARD_FOOT_HEIGHT
        } else {
            0.0
        };
        let height = CARD_CHROME_HEIGHT + lines_height + foot_height;
        spots.push(CardSpot {
            x: column as f32 * (card_width + CARD_GAP),
            y,
            height,
            is_cut: needed.is_some_and(|needed| needed > MAX_CARD_LINES),
            has_foot: content.has_foot,
        });
        bottoms[column] = y + height + CARD_GAP;
    }
    CardLayout {
        spots,
        card_width,
        height: bottoms.into_iter().fold(top, f32::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shelf_wraps_and_shrinks_to_fit() {
        let wide = layout_shelf(10, 1_400.0);
        assert_eq!((wide.scale, wide.spots[9].y), (1.0, 0.0));
        let narrow = layout_shelf(6, 500.0);
        assert!(narrow.scale < 1.0 + f32::EPSILON);
        assert!(narrow.spots[5].y > 0.0);
        assert_eq!(layout_shelf(0, 500.0).height, 0.0);
        let filled = layout_shelf(11, 1_000.0);
        assert_eq!((filled.spots[6].y, filled.spots[7].x), (0.0, 0.0));
    }

    #[test]
    fn cards_fill_the_shortest_column() {
        let content = |line_lengths| CardContent {
            line_lengths: Some(line_lengths),
            has_foot: true,
        };
        let contents = [&[10; 6][..], &[10], &[10], &[400]].map(content);
        let layout = layout_cards(&contents, 440.0, 5.0);
        assert_eq!(layout.spots[0].x, 0.0);
        assert!(layout.spots[1].x > 0.0);
        assert_eq!(layout.spots[2].x, layout.spots[1].x);
        assert!(layout.spots[3].is_cut);
        let title_only = layout_cards(&[CardContent::default()], 440.0, 5.0);
        assert_eq!(title_only.spots[0].height, CARD_CHROME_HEIGHT);
        assert_eq!(layout.spots[1].height, 80.0 + 2.0 * LINE_HEIGHT);
        assert_eq!(measure_preview("# 日本\nplain"), [4, 5]);
    }
}
