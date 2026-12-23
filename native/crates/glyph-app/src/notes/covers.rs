use std::{collections::HashMap, path::Path, sync::Arc, time::SystemTime};

use gpui::{App, AppContext as _, Context, ImageSource, RenderImage, Task, Window};
use image::{DynamicImage, Frame, ImageDecoder as _, ImageReader, imageops::FilterType};

const DENSITY: f32 = 2.;
const KEPT: usize = 96;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cover {
    pub path: Arc<Path>,
    pub modified: Option<SystemTime>,
}

struct Picture {
    image: Option<Arc<RenderImage>>,
    turn: usize,
}

#[derive(Clone, Copy)]
struct Fit {
    size: (u32, u32),
    narrowest: Option<u32>,
}

pub struct Covers {
    fit: Fit,
    pictures: HashMap<Cover, Picture>,
    reading: HashMap<Cover, Task<()>>,
    turn: usize,
}

fn top_of(picture: DynamicImage, (width, height): (u32, u32), narrowest: u32) -> DynamicImage {
    let shown = u64::from(picture.width()) * u64::from(height) / u64::from(narrowest);
    let shown = (shown as u32).clamp(1, picture.height());
    let picture = picture.crop_imm(0, 0, picture.width(), shown);
    match picture.width() > width {
        true => picture.resize(width, u32::MAX, FilterType::Triangle),
        false => picture,
    }
}

fn fitted(picture: DynamicImage, fit: Fit) -> DynamicImage {
    let (width, height) = fit.size;
    if let Some(narrowest) = fit.narrowest {
        return top_of(picture, fit.size, narrowest);
    }
    match picture.width() > width && picture.height() > height {
        true => picture.resize_to_fill(width, height, FilterType::Triangle),
        false => picture,
    }
}

pub fn thumbnail(path: &Path, side: f32) -> image::ImageResult<RenderImage> {
    let side = (side * DENSITY) as u32;
    let fit = Fit {
        size: (side, side),
        narrowest: None,
    };
    read_picture(path, fit)
}

fn read_picture(path: &Path, fit: Fit) -> image::ImageResult<RenderImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    let mut pixels = fitted(picture, fit).into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(RenderImage::new(vec![Frame::new(pixels)]))
}

fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

impl Covers {
    pub fn new(width: f32, height: f32, cx: &mut Context<Self>) -> Self {
        cx.on_release(Self::release).detach();
        Self {
            fit: Fit {
                size: ((width * DENSITY) as u32, (height * DENSITY) as u32),
                narrowest: None,
            },
            pictures: HashMap::new(),
            reading: HashMap::new(),
            turn: 0,
        }
    }

    pub fn from_top(mut self, narrowest: f32) -> Self {
        self.fit.narrowest = Some((narrowest * DENSITY) as u32);
        self
    }

    fn release(&mut self, cx: &mut App) {
        let pictures = self.pictures.drain();
        for image in pictures.filter_map(|(_, picture)| picture.image) {
            cx.drop_image(image, None);
        }
    }

    pub fn trim(&mut self, window: &mut Window, cx: &mut App) {
        self.turn += 1;
        if self.pictures.len() <= KEPT {
            return;
        }
        let mut turns: Vec<_> = self.pictures.values().map(|picture| picture.turn).collect();
        turns.sort_unstable_by(|left, right| right.cmp(left));
        let oldest = turns[KEPT].min(self.turn.saturating_sub(2));
        let dropped = self
            .pictures
            .extract_if(|_, picture| picture.turn <= oldest);
        for image in dropped.filter_map(|(_, picture)| picture.image) {
            cx.drop_image(image, Some(window));
        }
    }

    pub fn picture(&mut self, cover: &Cover, cx: &mut Context<Self>) -> Option<ImageSource> {
        if is_drawing(&cover.path) {
            return Some(cover.path.clone().into());
        }
        if let Some(picture) = self.pictures.get_mut(cover) {
            picture.turn = self.turn;
            return picture.image.clone().map(Into::into);
        }
        if !self.reading.contains_key(cover) {
            let task = self.read(cover.clone(), cx);
            self.reading.insert(cover.clone(), task);
        }
        None
    }

    fn read(&self, cover: Cover, cx: &Context<Self>) -> Task<()> {
        let (path, fit) = (cover.path.clone(), self.fit);
        let read = cx.background_spawn(async move { read_picture(&path, fit) });
        cx.spawn(async move |covers, cx| {
            let image = match read.await {
                Ok(image) => Some(Arc::new(image)),
                Err(error) => {
                    tracing::debug!(%error, "a note cover could not be drawn");
                    None
                }
            };
            let shown = covers.update(cx, |covers, cx| {
                covers.reading.remove(&cover);
                let turn = covers.turn;
                covers.pictures.insert(cover, Picture { image, turn });
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the view closed before a cover was read");
            }
        })
    }
}
