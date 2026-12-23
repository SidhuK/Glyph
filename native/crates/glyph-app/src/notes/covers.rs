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

pub struct Covers {
    size: (u32, u32),
    pictures: HashMap<Cover, Picture>,
    reading: HashMap<Cover, Task<()>>,
    turn: usize,
}

fn fitted(picture: DynamicImage, (width, height): (u32, u32)) -> DynamicImage {
    match picture.width() > width && picture.height() > height {
        true => picture.resize_to_fill(width, height, FilterType::Triangle),
        false => picture,
    }
}

fn read_picture(path: &Path, size: (u32, u32)) -> image::ImageResult<RenderImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    let mut pixels = fitted(picture, size).into_rgba8();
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
            size: ((width * DENSITY) as u32, (height * DENSITY) as u32),
            pictures: HashMap::new(),
            reading: HashMap::new(),
            turn: 0,
        }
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
        let (path, size) = (cover.path.clone(), self.size);
        let read = cx.background_spawn(async move { read_picture(&path, size) });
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
