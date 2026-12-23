use glyph_core::connections::ConnectionsGraph;
use gpui::{Point, Size, point};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    middle: Point<f32>,
    side: f32,
    shape: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Projection {
    frame: Frame,
    view: View,
    pub(super) unit: f32,
    area: Size<f32>,
}

impl Frame {
    pub fn around(graph: &ConnectionsGraph) -> Self {
        let mut nodes = graph.nodes.iter();
        let Some(first) = nodes.next() else {
            return Self {
                middle: point(0.5, 0.5),
                side: 1.,
                shape: 1.,
            };
        };
        let start = (first.x, first.x, first.y, first.y);
        let (left, right, low, high) = nodes.fold(start, |edges, node| {
            (
                edges.0.min(node.x),
                edges.1.max(node.x),
                edges.2.min(node.y),
                edges.3.max(node.y),
            )
        });
        let (width, height) = (right - left, high - low);
        let or_one = |length: f32| if length > 0. { length } else { 1. };
        Self {
            middle: point((left + right) / 2., (low + high) / 2.),
            side: or_one(width.max(height)),
            shape: or_one(height) / or_one(width),
        }
    }

    fn framed(&self, x: f32, y: f32) -> Point<f32> {
        point(
            0.5 + (x - self.middle.x) / self.side,
            0.5 + (y - self.middle.y) / self.side,
        )
    }

    fn fill(&self, area: Size<f32>) -> f32 {
        let stage = area.height / area.width;
        if (stage < 1. && self.shape > 1.) || (stage > 1. && self.shape < 1.) {
            return 1.;
        }
        self.shape.max(1. / self.shape).min(stage.max(1. / stage))
    }
}

impl Projection {
    pub(super) fn new(frame: Frame, view: View, area: Size<f32>, padding: f32) -> Self {
        let room = (area.width.min(area.height) - 2. * padding).max(1.);
        Self {
            frame,
            view,
            unit: room * frame.fill(area) / view.ratio,
            area,
        }
    }

    pub fn place(&self, x: f32, y: f32) -> Point<f32> {
        let framed = self.frame.framed(x, y);
        point(
            self.area.width / 2. + (framed.x - self.view.x) * self.unit,
            self.area.height / 2. - (framed.y - self.view.y) * self.unit,
        )
    }

    pub(super) fn framed_at(&self, at: Point<f32>) -> Point<f32> {
        point(
            self.view.x + (at.x - self.area.width / 2.) / self.unit,
            self.view.y - (at.y - self.area.height / 2.) / self.unit,
        )
    }

    pub fn graph_at(&self, at: Point<f32>) -> Point<f32> {
        let framed = self.framed_at(at);
        point(
            self.frame.middle.x + (framed.x - 0.5) * self.frame.side,
            self.frame.middle.y + (framed.y - 0.5) * self.frame.side,
        )
    }

    pub fn length(&self, size: f32) -> f32 {
        size / self.view.ratio.sqrt()
    }

    pub fn area(&self) -> Size<f32> {
        self.area
    }
}
