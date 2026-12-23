use glyph_core::api::{ExportPicture, PictureFormat};
use gpui::Rgba;
use image::{ExtendedColorType, ImageEncoder as _, codecs::png::PngEncoder};
use markraft_math::{TypesetOptions, typeset};

use super::pictures::Pages;
use crate::{
    editor::{DiagramPalette, Drawing, draw_diagram},
    theme::{Appearance, AppearanceSettings, Theme},
};

const PRINT_LETTERS: f32 = 16.;
const WORD_LETTERS: f32 = 44. / 3.;
const WORD_SCALE: f32 = 3.;
const FORMULA_SCALE: f32 = 6.;
const PAGE_WIDTH: f32 = 1440.;

fn png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn painted(drawing: &Drawing, scale: f32) -> Result<Vec<u8>, String> {
    let image = drawing.paint(scale)?;
    let size = image.size(0);
    let mut pixels = image
        .as_bytes(0)
        .ok_or("the drawing has no pixels")?
        .to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let [width, height] = [size.width, size.height].map(|side| i32::from(side).unsigned_abs());
    png(width, height, &pixels)
}

impl Pages {
    fn drawn(self, drawing: &Drawing, svg: String, scale: f32) -> Result<ExportPicture, String> {
        let size = drawing.size();
        let (format, bytes) = match self {
            Self::Print => (PictureFormat::Svg, svg.into_bytes()),
            Self::Word => (PictureFormat::Png, painted(drawing, scale)?),
        };
        Ok(ExportPicture {
            format,
            bytes,
            width: size.width,
            height: size.height,
            below_baseline: 0.,
        })
    }

    pub fn svg(self, source: &str) -> Result<ExportPicture, String> {
        let drawing = Drawing::read(source, gpui::black())?;
        self.drawn(&drawing, source.to_owned(), WORD_SCALE)
    }

    pub fn diagram(self, source: &str) -> Result<ExportPicture, String> {
        let theme = Theme::resolve(AppearanceSettings::default(), Appearance::Light, PAGE_WIDTH);
        let drawing = draw_diagram(source, &DiagramPalette::of(&theme))?;
        self.drawn(&drawing, drawing.outlined(), WORD_SCALE)
    }

    pub fn formula(self, source: &str, is_display: bool) -> Result<ExportPicture, String> {
        let ink = Rgba::from(gpui::black());
        let options = TypesetOptions {
            display: is_display,
            font_size: match self {
                Self::Print => PRINT_LETTERS,
                Self::Word => WORD_LETTERS,
            },
            color: [ink.r, ink.g, ink.b, ink.a],
        };
        let formula = typeset(source, options).map_err(|error| error.to_string())?;
        let drawing = Drawing::read(&formula.svg, gpui::black())?;
        let drawn = self.drawn(&drawing, formula.svg, FORMULA_SCALE)?;
        Ok(ExportPicture {
            width: formula.width,
            height: formula.ascent + formula.descent,
            below_baseline: formula.descent,
            ..drawn
        })
    }
}
