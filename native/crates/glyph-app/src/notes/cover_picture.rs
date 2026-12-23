use std::{io::Cursor, path::Path, sync::Arc};

use gpui::RenderImage;
use image::{
    DynamicImage, Frame, ImageDecoder, ImageError, ImageReader, Limits, imageops::FilterType,
};

use crate::{
    careful::careful,
    editor::{Drawing, is_drawing},
};

const DENSITY: f32 = 2.;
const LONGEST_SIDE: u32 = 16_384;
const MOST_MEMORY: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) struct Fit {
    size: (u32, u32),
    narrowest: Option<u32>,
}

impl Fit {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            size: ((width * DENSITY) as u32, (height * DENSITY) as u32),
            narrowest: None,
        }
    }

    pub fn topmost(self, narrowest: f32) -> Self {
        Self {
            narrowest: Some((narrowest * DENSITY) as u32),
            ..self
        }
    }

    fn top_of(self, picture: DynamicImage, narrowest: u32) -> DynamicImage {
        let (width, height) = self.size;
        let shown = u64::from(picture.width()) * u64::from(height) / u64::from(narrowest);
        let shown = (shown as u32).clamp(1, picture.height());
        let picture = picture.crop_imm(0, 0, picture.width(), shown);
        match picture.width() > width {
            true => picture.resize(width, u32::MAX, FilterType::Triangle),
            false => picture,
        }
    }

    fn apply(self, picture: DynamicImage) -> DynamicImage {
        if let Some(narrowest) = self.narrowest {
            return self.top_of(picture, narrowest);
        }
        let (width, height) = self.size;
        match picture.width() > width && picture.height() > height {
            true => picture.resize_to_fill(width, height, FilterType::Triangle),
            false => picture,
        }
    }
}

pub fn thumbnail(path: &Path, side: f32) -> Result<Arc<RenderImage>, String> {
    from_file(path, Fit::new(side, side))
}

fn is_drawing_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

pub(super) fn from_file(path: &Path, fit: Fit) -> Result<Arc<RenderImage>, String> {
    careful(|| read_file(path, fit))
}

pub(super) fn from_bytes(bytes: Vec<u8>, fit: Fit) -> Result<Arc<RenderImage>, String> {
    careful(|| read_bytes(bytes, fit))
}

fn read_file(path: &Path, fit: Fit) -> Result<Arc<RenderImage>, String> {
    if is_drawing_file(path) {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        return read_bytes(bytes, fit);
    }
    let reader = ImageReader::open(path).and_then(ImageReader::with_guessed_format);
    let reader = reader.map_err(|error| error.to_string())?;
    fitted(reader.into_decoder(), fit).map(Arc::new)
}

fn read_bytes(bytes: Vec<u8>, fit: Fit) -> Result<Arc<RenderImage>, String> {
    if is_drawing(&bytes) {
        let svg = String::from_utf8(bytes).map_err(|error| error.to_string())?;
        let drawing = Drawing::read(&svg, gpui::black())?;
        let (natural, (width, height)) = (drawing.size(), fit.size);
        let scale = (width as f32 / natural.width).max(height as f32 / natural.height);
        return drawing.paint(scale);
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    let reader = reader.map_err(|error| error.to_string())?;
    fitted(reader.into_decoder(), fit).map(Arc::new)
}

fn fitted(decoder: Result<impl ImageDecoder, ImageError>, fit: Fit) -> Result<RenderImage, String> {
    let picture = decoder.and_then(|mut decoder| {
        let mut limits = Limits::default();
        limits.max_image_width = Some(LONGEST_SIDE);
        limits.max_image_height = Some(LONGEST_SIDE);
        limits.max_alloc = Some(MOST_MEMORY);
        decoder.set_limits(limits)?;
        let orientation = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder)?;
        picture.apply_orientation(orientation);
        Ok(picture)
    });
    let picture = picture.map_err(|error| error.to_string())?;
    let mut pixels = fit.apply(picture).into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(RenderImage::new(vec![Frame::new(pixels)]))
}
