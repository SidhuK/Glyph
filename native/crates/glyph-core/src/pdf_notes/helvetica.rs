use super::TEXT_LEADING;

const ASCII: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const LATIN: [u16; 96] = [
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, 400, 584, 333,
    333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611, 667, 667, 667, 667, 667, 667,
    1000, 722, 667, 667, 667, 667, 278, 278, 278, 278, 722, 722, 778, 778, 778, 778, 778, 584, 778,
    722, 722, 722, 722, 667, 667, 611, 556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556,
    278, 278, 278, 278, 556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556,
    500,
];
const WINDOWS: [(char, u8, u16); 27] = [
    ('€', 0x80, 556),
    ('‚', 0x82, 222),
    ('ƒ', 0x83, 556),
    ('„', 0x84, 333),
    ('…', 0x85, 1000),
    ('†', 0x86, 556),
    ('‡', 0x87, 556),
    ('ˆ', 0x88, 333),
    ('‰', 0x89, 1000),
    ('Š', 0x8a, 667),
    ('‹', 0x8b, 333),
    ('Œ', 0x8c, 1000),
    ('Ž', 0x8e, 611),
    ('‘', 0x91, 222),
    ('’', 0x92, 222),
    ('“', 0x93, 333),
    ('”', 0x94, 333),
    ('•', 0x95, 350),
    ('–', 0x96, 556),
    ('—', 0x97, 1000),
    ('˜', 0x98, 333),
    ('™', 0x99, 1000),
    ('š', 0x9a, 500),
    ('›', 0x9b, 333),
    ('œ', 0x9c, 944),
    ('ž', 0x9e, 500),
    ('Ÿ', 0x9f, 667),
];
const WIDE: u16 = 1000;

fn letter(character: char) -> Option<(u8, u16)> {
    let code = u32::from(character);
    match code {
        0x20..=0x7e => Some((code as u8, ASCII[code as usize - 0x20])),
        0xa0..=0xff => Some((code as u8, LATIN[code as usize - 0xa0])),
        _ => WINDOWS
            .iter()
            .find(|(known, ..)| *known == character)
            .map(|(_, byte, width)| (*byte, *width)),
    }
}

pub(super) fn encode(line: &str) -> Option<Vec<u8>> {
    line.chars()
        .map(|character| letter(character).map(|(byte, _)| byte))
        .collect()
}

pub fn is_plain_text(text: &str) -> bool {
    text.split('\n').all(|line| encode(line).is_some())
}

pub(super) fn line_width(line: &str, size: f32) -> f32 {
    let widths = line
        .chars()
        .map(|character| f32::from(letter(character).map_or(WIDE, |(_, width)| width)));
    widths.sum::<f32>() * size / 1000.
}

pub fn text_size(text: &str, size: f32) -> (f32, f32) {
    let widths = text.split('\n').map(|line| line_width(line, size));
    let lines = text.split('\n').count() as f32;
    (widths.fold(0., f32::max), lines * size * TEXT_LEADING)
}
