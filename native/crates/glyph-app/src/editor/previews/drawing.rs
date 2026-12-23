use std::sync::{Arc, LazyLock};

use gpui::{Hsla, RenderImage, Rgba, Size, size, swap_rgba_pa_to_bgra};
use image::{Frame, RgbaImage};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{
        ImageHrefResolver, Options, Tree, WriteOptions,
        fontdb::{Database, Family, ID, Query, Style, Weight},
        roxmltree::{Document, ParsingOptions},
    },
};

use crate::{assets::bundled_fonts, careful::careful};

const LARGEST_SIDE: f32 = 4096.;
const LONGEST_LEAD: usize = 1024;
const BROWSER_FONT_SIZE: f32 = 16.;
const FALLBACK_FAMILY: &str = "Geist";

static FONTS: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    for bytes in bundled_fonts() {
        fonts.load_font_data(bytes.to_vec());
    }
    fonts.set_sans_serif_family(FALLBACK_FAMILY);
    fonts.set_serif_family(FALLBACK_FAMILY);
    fonts.set_monospace_family("JetBrains Mono");
    Arc::new(fonts)
});

pub struct MeasuredFont(ID);

pub fn font_for(family: &str, bold: bool, italic: bool) -> Option<MeasuredFont> {
    let families = [Family::Name(family), Family::Name(FALLBACK_FAMILY)];
    let query = Query {
        families: &families,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        style: if italic { Style::Italic } else { Style::Normal },
        ..Query::default()
    };
    FONTS.query(&query).map(MeasuredFont)
}

fn is_wide(letter: char) -> bool {
    matches!(u32::from(letter), 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD)
}

impl MeasuredFont {
    pub fn width(&self, text: &str, size: f64) -> Option<f64> {
        FONTS.with_face_data(self.0, |bytes, index| {
            let face = ttf_parser::Face::parse(bytes, index).ok()?;
            let em = f64::from(face.units_per_em());
            let advance = |letter: char| {
                face.glyph_index(letter)
                    .and_then(|glyph| face.glyph_hor_advance(glyph))
                    .map_or(if is_wide(letter) { 1. } else { 0.6 }, |units| {
                        f64::from(units) / em
                    })
            };
            Some(text.chars().map(advance).sum::<f64>() * size)
        })?
    }
}

pub fn is_drawing(picture: &[u8]) -> bool {
    let start = String::from_utf8_lossy(&picture[..picture.len().min(LONGEST_LEAD)]);
    let start = start.trim_start_matches('\u{feff}').trim_start();
    start.starts_with('<')
}

pub struct Drawing {
    tree: Tree,
    fills_width: bool,
}

fn fills_width(document: &Document<'_>) -> bool {
    let width = document.root_element().attribute("width");
    width.is_none_or(|width| matches!(width.trim(), "auto" | "100%"))
}

impl Drawing {
    pub fn read(svg: &str, ink: Hsla) -> Result<Self, String> {
        Self::lettered(svg, ink, FALLBACK_FAMILY)
    }

    pub fn lettered(svg: &str, ink: Hsla, family: &str) -> Result<Self, String> {
        careful(|| Self::parsed(svg, ink, family))
    }

    fn parsed(svg: &str, ink: Hsla, family: &str) -> Result<Self, String> {
        let ink = Rgba::from(ink);
        let [red, green, blue] = [ink.r, ink.g, ink.b].map(|part| (part * 255.).round() as u8);
        let options = Options {
            fontdb: FONTS.clone(),
            font_family: family.to_owned(),
            font_size: BROWSER_FONT_SIZE,
            style_sheet: Some(format!("svg {{ color: rgb({red}, {green}, {blue}) }}")),
            image_href_resolver: ImageHrefResolver {
                resolve_string: Box::new(|_, _| None),
                ..ImageHrefResolver::default()
            },
            ..Options::default()
        };
        let parsing = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let document =
            Document::parse_with_options(svg, parsing).map_err(|error| error.to_string())?;
        let tree = Tree::from_xmltree(&document, &options).map_err(|error| error.to_string())?;
        Ok(Self {
            fills_width: fills_width(&document),
            tree,
        })
    }

    pub fn size(&self) -> Size<f32> {
        let natural = self.tree.size();
        size(natural.width(), natural.height())
    }

    pub fn outlined(&self) -> String {
        self.tree.to_string(&WriteOptions::default())
    }

    pub fn zoom_in(&self, width: f32) -> f32 {
        let whole = width / self.size().width;
        if self.fills_width {
            whole
        } else {
            whole.min(1.)
        }
    }

    pub fn paint(&self, scale: f32) -> Result<Arc<RenderImage>, String> {
        careful(|| self.painted(scale))
    }

    fn painted(&self, scale: f32) -> Result<Arc<RenderImage>, String> {
        let natural = self.size();
        let scale = scale.min(LARGEST_SIDE / natural.width.max(natural.height));
        let side = |length: f32| (length * scale).ceil().max(1.) as u32;
        let (width, height) = (side(natural.width), side(natural.height));
        let mut pixels = Pixmap::new(width, height).ok_or("the drawing has no size")?;
        resvg::render(
            &self.tree,
            Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let mut image =
            RgbaImage::from_raw(width, height, pixels.take()).ok_or("the drawing was cut short")?;
        for pixel in image.as_chunks_mut::<4>().0 {
            swap_rgba_pa_to_bgra(pixel);
        }
        Ok(Arc::new(RenderImage::new(vec![Frame::new(image)])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_without_a_width_fills_the_column() {
        let zoom = |attributes: &str| {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' {attributes} viewBox='0 0 20 10'/>"
            );
            Drawing::read(&svg, gpui::black()).unwrap().zoom_in(100.)
        };
        assert_eq!(zoom(""), 5.);
        assert_eq!(zoom("width='100%'"), 5.);
        assert_eq!(zoom("width='20'"), 1.);
        assert_eq!(zoom("width='200' height='100'"), 0.5);
    }

    #[test]
    fn a_picture_is_painted_at_the_asked_scale() {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><rect width='20' height='10' fill='#ff0000'/></svg>";
        let drawing = Drawing::read(svg, gpui::black()).unwrap();
        assert_eq!(drawing.size(), size(20., 10.));
        let image = drawing.paint(2.).unwrap();
        assert_eq!(image.size(0), size(40.into(), 20.into()));
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        assert!(Drawing::read("<svg", gpui::black()).is_err());
    }

    #[test]
    fn letters_without_a_size_are_as_large_as_in_a_browser() {
        let written = |attributes: &str| {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='90' height='30' {attributes}><text y='20'>Plan</text></svg>"
            );
            Drawing::read(&svg, gpui::black()).unwrap().outlined()
        };
        assert_eq!(written(""), written("font-size='16'"));
    }

    #[test]
    fn bundled_letters_are_measured() {
        let regular = font_for("Geist", false, false).unwrap();
        let bold = font_for("Geist", true, false).unwrap();
        let widths = [&regular, &bold].map(|font| font.width("Plan", 16.).unwrap());
        assert!(widths[0] > 20. && widths[1] > widths[0]);
        assert!(font_for("No such font", false, false).is_some());
    }
}
