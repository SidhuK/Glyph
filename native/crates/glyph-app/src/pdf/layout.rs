use std::{ops::Range, rc::Rc};

use super::engine::PageShape;

const CSS_PER_POINT: f32 = 96. / 72.;
const TOP: f32 = 10.;
const GAP: f32 = 11.;
const SIDE: f32 = 9.;
const BOTTOM: f32 = 1.;
const FIT_PADDING: f32 = 40.;
const STEP: f64 = 1.1;
pub const SMALLEST: f32 = 0.1;
pub const LARGEST: f32 = 25.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageBox {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

pub struct Layout {
    shapes: Rc<[PageShape]>,
    tops: Vec<f32>,
    scale: f32,
    widest: f32,
    height: f32,
}

pub fn fitting_scale(shape: &PageShape, viewport: f32) -> f32 {
    let scale = (viewport - FIT_PADDING) / (shape.width * CSS_PER_POINT);
    scale.clamp(SMALLEST, LARGEST)
}

fn hundredths(scale: f32, factor: f64) -> f64 {
    (f64::from(scale) * factor * 100.).round() / 100.
}

pub fn zoomed_in(scale: f32) -> f32 {
    ((hundredths(scale, STEP) * 10. - 1e-9).ceil() as f32 / 10.).min(LARGEST)
}

pub fn zoomed_out(scale: f32) -> f32 {
    ((hundredths(scale, 1. / STEP) * 10. + 1e-9).floor() as f32 / 10.).max(SMALLEST)
}

impl Layout {
    pub fn new(shapes: Rc<[PageShape]>, scale: f32) -> Self {
        let mut layout = Self {
            tops: Vec::with_capacity(shapes.len()),
            shapes,
            scale,
            widest: 0.,
            height: 0.,
        };
        let mut top = TOP;
        for shape in layout.shapes.iter() {
            layout.tops.push(top);
            let unit = layout.unit();
            layout.widest = layout.widest.max(shape.width * unit);
            top += shape.height * unit + GAP;
        }
        layout.height = top - GAP + BOTTOM;
        layout
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn unit(&self) -> f32 {
        self.scale * CSS_PER_POINT
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn width(&self, viewport: f32) -> f32 {
        (self.widest + SIDE * 2.).max(viewport)
    }

    pub fn page(&self, page: usize, viewport: f32) -> PageBox {
        let shape = &self.shapes[page];
        let (width, height) = (shape.width * self.unit(), shape.height * self.unit());
        PageBox {
            left: ((self.width(viewport) - width) / 2.).round(),
            top: self.tops[page],
            width,
            height,
        }
    }

    pub fn visible(&self, from: f32, viewport: f32) -> Range<usize> {
        let start = self.tops.partition_point(|top| *top <= from);
        let end = self.tops.partition_point(|top| *top < from + viewport);
        let start = start.saturating_sub(1);
        start..end.max(start + 1).min(self.shapes.len())
    }

    pub fn page_at(&self, y: f32) -> usize {
        let after = self.tops.partition_point(|top| *top <= y);
        after.saturating_sub(1)
    }

    pub fn current(&self, from: f32, viewport: f32) -> usize {
        let share = |page: usize| {
            let (top, height) = (self.tops[page], self.shapes[page].height * self.unit());
            let shown = (top + height).min(from + viewport) - top.max(from);
            (shown.max(0.) / height.max(f32::EPSILON) * 100.) as u32
        };
        self.visible(from, viewport)
            .rev()
            .max_by_key(|page| share(*page))
            .unwrap_or(0)
    }

    pub fn on_page(&self, x: f32, y: f32, viewport: f32) -> (usize, [f32; 2]) {
        let page = self.page_at(y);
        let place = self.page(page, viewport);
        let unit = self.unit();
        (page, [(x - place.left) / unit, (y - place.top) / unit])
    }
}
