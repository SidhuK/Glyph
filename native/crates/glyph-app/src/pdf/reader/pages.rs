use std::{ops::Range, sync::Arc};

use gpui::{App, Context, Pixels, Point, RenderImage, SharedString, Size, Window, point, px};

use super::{Place, Reader};
use crate::pdf::{
    engine::PageText,
    layout::{Layout, fitting_scale, zoomed_in, zoomed_out},
};
use crate::t;

const NEAR: usize = 1;
const LARGE_PAGE: f32 = 6_000_000.;
const KEPT_TEXTS: usize = 40;
const DRAWN_AT_ONCE: usize = 2;

pub struct Picture {
    pub drawn: Result<Arc<RenderImage>, SharedString>,
    pub sharpness: f32,
    pub edition: u64,
}

impl Picture {
    pub fn discard(self, cx: &mut App) {
        if let Ok(image) = self.drawn {
            cx.drop_image(image, None);
        }
    }
}

impl Reader {
    fn height(&self) -> f32 {
        self.viewport.height.into()
    }

    pub(super) fn width(&self) -> f32 {
        self.viewport.width.into()
    }

    fn from_top(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    pub(super) fn visible(&self) -> Range<usize> {
        self.layout.as_ref().map_or(0..0, |layout| {
            layout.visible(self.from_top(), self.height())
        })
    }

    pub fn current_page(&self) -> usize {
        self.layout
            .as_ref()
            .map_or(0, |layout| layout.current(self.from_top(), self.height()))
    }

    pub fn place(&self) -> Place {
        let Some(layout) = &self.layout else {
            return self.wanted.unwrap_or_default();
        };
        let from = self.from_top();
        let page = layout.page_at(from);
        Place {
            page,
            below: (from - layout.page(page, self.width()).top) / layout.unit(),
            scale: Some(layout.scale()),
        }
    }

    pub fn show_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.show_place(page, 0., cx);
    }

    pub(super) fn show_place(&mut self, page: usize, below: f32, cx: &mut Context<Self>) {
        let page = page.min(self.shapes.len() - 1);
        let Some(layout) = &self.layout else {
            let scale = self.wanted.and_then(|wanted| wanted.scale);
            self.wanted = Some(Place { page, below, scale });
            return;
        };
        let top = layout.page(page, self.width()).top + below * layout.unit();
        self.scroll_to(None, top);
        cx.notify();
    }

    pub(super) fn scroll_to(&self, left: Option<f32>, top: f32) {
        let Some(layout) = &self.layout else { return };
        let lowest = (layout.height() - self.height()).max(0.);
        let rightmost = layout.width(self.width()) - self.width();
        let left = left.map_or(self.scroll.offset().x, |left| {
            px(-left.clamp(0., rightmost.max(0.)))
        });
        self.scroll
            .set_offset(point(left, px(-top.clamp(0., lowest))));
    }

    pub(super) fn sized(&mut self, size: Size<Pixels>) {
        self.viewport = size;
        if self.layout.is_some() || size.width <= px(0.) {
            return;
        }
        let Place { page, below, scale } = self.wanted.take().unwrap_or_default();
        let scale = scale.unwrap_or_else(|| fitting_scale(&self.shapes[0], self.width()));
        let layout = Layout::new(self.shapes.clone(), scale);
        let page = page.min(self.shapes.len() - 1);
        let top = layout.page(page, self.width()).top + below * layout.unit();
        self.layout = Some(layout);
        self.scroll_to(None, top);
    }

    fn set_scale(&mut self, scale: f32, cx: &mut Context<Self>) {
        let Some(layout) = &self.layout else { return };
        if layout.scale() == scale {
            return;
        }
        let place = self.place();
        let from_left = f32::from(-self.scroll.offset().x);
        let inside = (from_left - layout.page(place.page, self.width()).left) / layout.unit();
        let layout = Layout::new(self.shapes.clone(), scale);
        let (page, unit) = (layout.page(place.page, self.width()), layout.unit());
        self.layout = Some(layout);
        self.scroll_to(
            Some(page.left + inside * unit),
            page.top + place.below * unit,
        );
        cx.notify();
    }

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        if let Some(layout) = &self.layout {
            self.set_scale(zoomed_in(layout.scale()), cx);
        }
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        if let Some(layout) = &self.layout {
            self.set_scale(zoomed_out(layout.scale()), cx);
        }
    }

    fn edition(&self, page: usize) -> u64 {
        self.stale.get(&page).copied().unwrap_or(0)
    }

    pub(super) fn is_fresh(&self, page: usize) -> bool {
        let picture = self.pictures.get(&page);
        picture.is_some_and(|picture| picture.edition == self.edition(page))
    }

    fn page_pixels(&self, page: usize, sharpness: f32) -> f32 {
        let shape = &self.shapes[page];
        shape.width * shape.height * sharpness * sharpness
    }

    pub(super) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.visible();
        let Some(layout) = &self.layout else { return };
        let sharpness = layout.unit() * window.scale_factor();
        let is_large = self.page_pixels(visible.start, sharpness) > LARGE_PAGE;
        let near = if is_large { 0 } else { NEAR };
        let first = visible.start.saturating_sub(near);
        let last = (visible.end + near).min(self.shapes.len());
        self.trim(first..last, cx);
        let ahead = (visible.end..last).chain(first..visible.start);
        for page in visible.chain(ahead) {
            self.read_page(page, cx);
            self.draw_page(page, sharpness, cx);
        }
    }

    fn trim(&mut self, kept: Range<usize>, cx: &mut App) {
        let gone: Vec<usize> = self
            .pictures
            .keys()
            .filter(|page| !kept.contains(page))
            .copied()
            .collect();
        for page in gone {
            if let Some(picture) = self.pictures.remove(&page) {
                picture.discard(cx);
            }
        }
        self.drawing.retain(|page, _| kept.contains(page));
        self.reading.retain(|page, _| kept.contains(page));
        if self.texts.len() > KEPT_TEXTS {
            self.texts.retain(|page, _| kept.contains(page));
        }
    }

    pub(super) fn draw_page(&mut self, page: usize, sharpness: f32, cx: &mut Context<Self>) {
        let edition = self.edition(page);
        let is_drawn = self
            .pictures
            .get(&page)
            .is_some_and(|drawn| drawn.sharpness == sharpness && drawn.edition == edition);
        let is_coming = self
            .drawing
            .get(&page)
            .is_some_and(|(wanted, at, _)| *wanted == sharpness && *at == edition);
        if is_drawn || is_coming {
            return;
        }
        if !self.drawing.contains_key(&page) && self.drawing.len() >= DRAWN_AT_ONCE {
            return;
        }
        let drawn = self.engine.draw(page, sharpness);
        let task = cx.spawn(async move |this, cx| {
            let drawn = drawn.await;
            this.update(cx, |reader, cx| {
                reader.drawing.remove(&page);
                let picture = Picture {
                    drawn: drawn.map_err(|error| t!("pdf.loadError", message = error).into()),
                    sharpness,
                    edition,
                };
                if let Some(old) = reader.pictures.insert(page, picture) {
                    old.discard(cx);
                }
                cx.notify();
            })
            .ok();
        });
        self.drawing.insert(page, (sharpness, edition, task));
    }

    fn read_page(&mut self, page: usize, cx: &mut Context<Self>) {
        if self.texts.contains_key(&page) || self.reading.contains_key(&page) {
            return;
        }
        let read = self.engine.read(page);
        let task = cx.spawn(async move |this, cx| {
            let text = read.await;
            this.update(cx, |reader, cx| {
                reader.reading.remove(&page);
                let text = text.inspect_err(|error| {
                    tracing::warn!(page, %error, "the text of a PDF page could not be read");
                });
                reader.texts.insert(page, text.ok());
                cx.notify();
            })
            .ok();
        });
        self.reading.insert(page, task);
    }

    pub(super) fn text(&self, page: usize) -> Option<&Arc<PageText>> {
        self.texts.get(&page)?.as_ref()
    }

    pub(super) fn on_page(&self, position: Point<Pixels>) -> Option<(usize, [f32; 2])> {
        let layout = self.layout.as_ref()?;
        let at = position - self.scroll.bounds().origin - self.scroll.offset();
        Some(layout.on_page(at.x.into(), at.y.into(), self.width()))
    }
}
