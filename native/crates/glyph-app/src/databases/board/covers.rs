use std::{collections::HashMap, path::Path, sync::Arc, time::SystemTime};

use gpui::{App, AppContext as _, Context, ImageSource, RenderImage, Task, Window};
use image::{DynamicImage, Frame, ImageDecoder as _, ImageReader, imageops::FilterType};

use super::{Board, geometry::LANE_WIDTH};

pub const COVER_HEIGHT: f32 = 132.;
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

#[derive(Default)]
pub struct Covers {
    pictures: HashMap<Cover, Picture>,
    reading: HashMap<Cover, Task<()>>,
    turn: usize,
}

fn fitted(picture: DynamicImage, (width, height): (f32, f32)) -> DynamicImage {
    let (width, height) = ((width * DENSITY) as u32, (height * DENSITY) as u32);
    match picture.width() > width && picture.height() > height {
        true => picture.resize_to_fill(width, height, FilterType::Triangle),
        false => picture,
    }
}

pub fn read_picture(path: &Path, size: (f32, f32)) -> image::ImageResult<RenderImage> {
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
    pub fn release(&mut self, cx: &mut App) {
        let pictures = self.pictures.drain();
        for image in pictures.filter_map(|(_, picture)| picture.image) {
            cx.drop_image(image, None);
        }
    }

    fn trim(&mut self, window: &mut Window, cx: &mut App) {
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
}

impl Board {
    pub(super) fn trim_covers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.covers.trim(window, cx);
    }

    pub(super) fn picture(&mut self, cover: &Cover, cx: &mut Context<Self>) -> Option<ImageSource> {
        if is_drawing(&cover.path) {
            return Some(cover.path.clone().into());
        }
        let turn = self.covers.turn;
        if let Some(picture) = self.covers.pictures.get_mut(cover) {
            picture.turn = turn;
            return picture.image.clone().map(Into::into);
        }
        if !self.covers.reading.contains_key(cover) {
            let task = self.read_picture(cover.clone(), cx);
            self.covers.reading.insert(cover.clone(), task);
        }
        None
    }

    fn read_picture(&self, cover: Cover, cx: &Context<Self>) -> Task<()> {
        let path = cover.path.clone();
        let read =
            cx.background_spawn(async move { read_picture(&path, (LANE_WIDTH, COVER_HEIGHT)) });
        cx.spawn(async move |board, cx| {
            let image = match read.await {
                Ok(image) => Some(Arc::new(image)),
                Err(error) => {
                    tracing::debug!(%error, "a card cover could not be drawn");
                    None
                }
            };
            let shown = board.update(cx, |board, cx| {
                board.covers.reading.remove(&cover);
                let turn = board.covers.turn;
                board.covers.pictures.insert(cover, Picture { image, turn });
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the board closed before its cover was read");
            }
        })
    }
}
