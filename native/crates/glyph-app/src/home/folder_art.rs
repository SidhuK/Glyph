use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use glyph_core::home::{FOLDER_HEIGHT, FOLDER_PEEK, FOLDER_WIDTH};
use gpui::{Hsla, RenderImage, Rgba, SharedString, Window};

use super::{
    colors::FolderColors,
    folder_shape::{Tilt, folder_path},
};
use crate::editor::Drawing;

pub(super) const MARGIN: f32 = 26.;
pub(super) const TEXT_SIZE: f32 = 6.5;
pub(super) const TEXT_WIDTH: f32 = 62.;
pub(super) const TEXT_LINES: usize = 6;

const BACK_RISE: f32 = 8.;
const DIM: f32 = 0.9;
const LINE: f32 = 10.;
const TEXT_LEFT: f32 = 8.;
const TITLE_BASELINE: f32 = 14.6;
const TEXT_BASELINE: f32 = 24.3;
const STAR: (f32, f32, f32) = (89., 59., 17.);
const PLACES: [[[f32; 3]; 2]; 2] = [
    [[33., 5., 3.], [38., -8., 6.]],
    [[8., 12., -5.], [4., -2., -8.]],
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sheet {
    pub title: SharedString,
    pub lines: Vec<String>,
}

pub(super) struct Folder<'a> {
    pub colors: FolderColors,
    pub sheets: &'a [Sheet],
    pub lift: f32,
    pub has_icon: bool,
    pub is_dark: bool,
}

#[derive(Default)]
pub(super) struct FolderArt {
    drawn: HashMap<String, Arc<RenderImage>>,
    used: HashSet<String>,
}

fn escaped(text: &str) -> String {
    text.chars()
        .filter(|letter| !letter.is_control())
        .fold(String::new(), |mut safe, letter| {
            match letter {
                '&' => safe.push_str("&amp;"),
                '<' => safe.push_str("&lt;"),
                '>' => safe.push_str("&gt;"),
                letter => safe.push(letter),
            }
            safe
        })
}

impl Folder<'_> {
    fn paint(&self, color: Hsla) -> String {
        let color = Rgba::from(color);
        let dim = if self.is_dark { DIM } else { 1. };
        let [r, g, b] =
            [color.r, color.g, color.b].map(|channel| (channel * dim * 255.).round() as u8);
        format!("rgb({r},{g},{b})")
    }

    fn sheet(&self, index: usize, sheet: &Sheet) -> String {
        let [rest, lifted] = PLACES[index];
        let [x, y, turn]: [f32; 3] =
            std::array::from_fn(|axis| rest[axis] + (lifted[axis] - rest[axis]) * self.lift);
        let paint = |value| self.paint(crate::theme::color::hex(value));
        let (white, strong, soft) = (paint(0xffffff), paint(0x2b2927), paint(0x6f6c68));
        let title = escaped(&sheet.title);
        let lines: String = sheet
            .lines
            .iter()
            .enumerate()
            .map(|(row, line)| {
                let baseline = TEXT_BASELINE + LINE * row as f32;
                format!(
                    r#"<text x="{TEXT_LEFT}" y="{baseline}">{}</text>"#,
                    escaped(line)
                )
            })
            .collect();
        format!(
            r##"<g transform="translate({x:.2} {y:.2}) rotate({turn:.2} 39 46)">
<rect y="1" width="78" height="92" rx="7" fill="black" fill-opacity=".12" filter="url(#soft)"/>
<rect x="-.25" y="-.25" width="78.5" height="92.5" rx="7.25" fill="none" stroke="black" stroke-opacity=".1" stroke-width=".5"/>
<rect width="78" height="92" rx="7" fill="{white}"/>
<g clip-path="url(#sheet)" font-family="Geist" font-size="{TEXT_SIZE}" fill="{soft}">
<text x="{TEXT_LEFT}" y="{TITLE_BASELINE}" font-size="7.5" font-weight="600" fill="{strong}">{title}</text>{lines}</g></g>"##
        )
    }

    fn star(&self, tilt: Tilt) -> String {
        if self.has_icon {
            return String::new();
        }
        let (left, top, side) = STAR;
        let middle = top + side / 2.;
        let (x, y) = tilt.place((left + side / 2., middle));
        let (wide, tall) = tilt.size_at(middle);
        let unit = side / 16.;
        let mark = self.paint(self.colors.mark);
        format!(
            r#"<g transform="translate({x:.2} {y:.2}) scale({:.4} {:.4}) translate(-8 -8)" opacity=".85"><path d="M8 1.6v12.8M1.6 8h12.8M3.5 3.5l9 9M12.5 3.5l-9 9" stroke="{mark}" stroke-width="2.2" fill="none"/></g>"#,
            wide * unit,
            tall * unit,
        )
    }

    fn svg(&self) -> String {
        let (width, height) = (
            FOLDER_WIDTH + MARGIN * 2.,
            FOLDER_HEIGHT + FOLDER_PEEK + MARGIN * 2.,
        );
        let tilt = Tilt::of(self.lift);
        let (front, back) = (folder_path(tilt), folder_path(Tilt::of(0.)));
        let sheets: String = self
            .sheets
            .iter()
            .enumerate()
            .rev()
            .map(|(index, sheet)| self.sheet(index, sheet))
            .collect();
        let [light, body, shade, behind] = [
            self.colors.light,
            self.colors.body,
            self.colors.shade,
            self.colors.back,
        ]
        .map(|color| self.paint(color));
        let (above, below, below_color) = match self.is_dark {
            true => (0.25, 0.3, "black"),
            false => (0.13, 0.32, shade.as_str()),
        };
        let star = self.star(tilt);
        let shine = self.paint(gpui::white());
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="-{MARGIN} -{MARGIN} {width} {height}">
<defs>
<filter id="soft" filterUnits="userSpaceOnUse" x="-10" y="-10" width="98" height="112" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="1.5"/></filter>
<filter id="lift" filterUnits="userSpaceOnUse" x="-{MARGIN}" y="-{MARGIN}" width="{width}" height="{height}" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="-1" stdDeviation=".75" flood-color="black" flood-opacity="{above}"/><feDropShadow dx="0" dy="5" stdDeviation="4" flood-color="{below_color}" flood-opacity="{below}"/></filter>
<clipPath id="sheet"><rect width="78" height="92" rx="7"/></clipPath>
<clipPath id="front"><path d="{front}"/></clipPath>
<linearGradient id="fill" x1="0" y1="0" x2=".25" y2="1"><stop offset="0" stop-color="{light}"/><stop offset=".55" stop-color="{body}"/><stop offset="1" stop-color="{shade}"/></linearGradient>
<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{shine}" stop-opacity=".85"/><stop offset=".5" stop-color="{shine}" stop-opacity=".25"/><stop offset="1" stop-color="{shine}" stop-opacity=".35"/></linearGradient>
</defs>
<path transform="translate(0 {})" d="{back}" fill="{behind}"/>{sheets}
<g transform="translate(0 {FOLDER_PEEK})"><g filter="url(#lift)"><path d="{front}" fill="url(#fill)"/><path d="{front}" fill="none" stroke="url(#rim)" stroke-width="3" clip-path="url(#front)"/>{star}</g></g></svg>"##,
            FOLDER_PEEK - BACK_RISE
        )
    }
}

impl FolderArt {
    pub fn picture(&mut self, folder: &Folder<'_>, scale: f32) -> Option<Arc<RenderImage>> {
        let svg = folder.svg();
        let key = format!("{scale}{svg}");
        if let Some(known) = self.drawn.get(&key) {
            self.used.insert(key);
            return Some(known.clone());
        }
        let drawn = Drawing::read(&svg, gpui::black()).and_then(|drawing| drawing.paint(scale));
        match drawn {
            Ok(picture) => {
                self.used.insert(key.clone());
                self.drawn.insert(key, picture.clone());
                Some(picture)
            }
            Err(error) => {
                tracing::error!(%error, "a folder could not be drawn");
                None
            }
        }
    }

    pub fn trim(&mut self, window: &mut Window) {
        let used = std::mem::take(&mut self.used);
        self.drawn.retain(|key, picture| {
            let stays = used.contains(key);
            if !stays && let Err(error) = window.drop_image(picture.clone()) {
                tracing::warn!(%error, "a folder picture could not be released");
            }
            stays
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::color::hex;

    fn folder<'a>(sheets: &'a [Sheet], lift: f32) -> Folder<'a> {
        let color = hex(0xaaaaaa);
        Folder {
            colors: FolderColors {
                body: color,
                light: color,
                shade: color,
                back: color,
                mark: color,
            },
            sheets,
            lift,
            has_icon: false,
            is_dark: true,
        }
    }

    #[test]
    fn every_folder_can_be_drawn_and_is_drawn_once() {
        let sheets = [Sheet {
            title: "A < B & C".into(),
            lines: vec!["one \"two\"".into(), "\u{8}three".into()],
        }];
        let mut art = FolderArt::default();
        let first = art.picture(&folder(&sheets, 0.), 1.).unwrap();
        let again = art.picture(&folder(&sheets, 0.), 1.).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(first.size(0).width.0, 170);
        let lifted = art.picture(&folder(&sheets, 1.04), 1.).unwrap();
        assert!(!Arc::ptr_eq(&first, &lifted));
    }
}
