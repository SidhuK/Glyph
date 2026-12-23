use std::{collections::HashMap, path::Path, sync::Arc, time::SystemTime};

use gpui::{App, Context, ImageSource, RenderImage, Task, Window};

use super::cover_picture::{Fit, from_bytes, from_file};
use crate::{
    app::core,
    web_picture::{Reach, inline_picture, picture_at},
};

const KEPT: usize = 96;
const MOST_DOWNLOADS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    File {
        path: Arc<Path>,
        modified: Option<SystemTime>,
    },
    Web(Arc<str>),
    Inline(Arc<str>),
}

struct Picture {
    image: Option<Arc<RenderImage>>,
    turn: usize,
}

pub struct Covers {
    fit: Fit,
    reach: Reach,
    pictures: HashMap<Cover, Picture>,
    reading: HashMap<Cover, Task<()>>,
    turn: usize,
}

pub fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

impl Cover {
    pub fn at(address: &str) -> Option<Self> {
        let scheme = address.split_once(':')?.0.to_ascii_lowercase();
        match scheme.as_str() {
            "http" | "https" => Some(Self::Web(address.into())),
            "data" => Some(Self::Inline(address.into())),
            _ => None,
        }
    }
}

impl Covers {
    pub fn new(width: f32, height: f32, cx: &mut Context<Self>) -> Self {
        cx.on_release(Self::release).detach();
        Self {
            fit: Fit::new(width, height),
            reach: Reach::default(),
            pictures: HashMap::new(),
            reading: HashMap::new(),
            turn: 0,
        }
    }

    pub fn from_top(mut self, narrowest: f32) -> Self {
        self.fit = self.fit.topmost(narrowest);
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
        if let Cover::File { path, .. } = cover
            && is_drawing(path)
        {
            return Some(path.clone().into());
        }
        if let Some(picture) = self.pictures.get_mut(cover) {
            picture.turn = self.turn;
            return picture.image.clone().map(Into::into);
        }
        if !self.reading.contains_key(cover) && self.may_read(cover) {
            let task = self.read(cover.clone(), cx);
            self.reading.insert(cover.clone(), task);
        }
        None
    }

    fn may_read(&self, cover: &Cover) -> bool {
        let downloads = self.reading.keys();
        let downloads = downloads.filter(|cover| matches!(cover, Cover::Web(_)));
        !matches!(cover, Cover::Web(_)) || downloads.count() < MOST_DOWNLOADS
    }

    fn draw(&self, cover: Cover, cx: &App) -> Task<Result<Arc<RenderImage>, String>> {
        let (fit, reach) = (self.fit, self.reach);
        let (core, background) = (core(cx).clone(), cx.background_executor().clone());
        cx.background_executor().spawn(async move {
            let bytes = match &cover {
                Cover::File { path, .. } => return from_file(path, fit).map(Arc::new),
                Cover::Web(address) => picture_at(core, address.to_string(), reach).await?,
                Cover::Inline(address) => inline_picture(&address["data:".len()..])?,
            };
            background
                .spawn(async move { from_bytes(bytes, fit) })
                .await
        })
    }

    fn read(&self, cover: Cover, cx: &Context<Self>) -> Task<()> {
        let drawn = self.draw(cover.clone(), cx);
        cx.spawn(async move |covers, cx| {
            let image = match drawn.await {
                Ok(image) => Some(image),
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

    #[cfg(test)]
    pub(super) fn has_failed(&self, cover: &Cover) -> bool {
        let picture = self.pictures.get(cover);
        picture.is_some_and(|picture| picture.image.is_none())
    }

    #[cfg(test)]
    pub(super) fn reaching_anywhere(mut self) -> Self {
        self.reach = Reach::Anywhere;
        self
    }
}
