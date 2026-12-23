use std::rc::Rc;

use glyph_core::connections::ConnectionsGraph;
use gpui::{
    App, Bounds, Font, FontWeight, Hsla, PathBuilder, Pixels, Point, ShapedLine, SharedString,
    Size, TextAlign, TextRun, Window, fill, outline, point, px, size,
};

use super::{
    focus::{Depth, EdgeStyle, NodeStyle, Palette},
    projection::Projection,
    titles::{Candidate, TitleGrid, shortened},
};

const THINNEST_EDGE: f32 = 1.7;
const EDGES_IN_A_PATH: usize = 256;
const TITLE_GAP: f32 = 4.;
const TITLE_HALO: f32 = 2.;
const STRONG_STEP: f32 = 1.;
const TITLE_MARGIN: Size<f32> = Size {
    width: 150.,
    height: 50.,
};
const RING_GAP: f32 = 3.;
const RING_WIDTH: f32 = 1.5;
const SOFT_EDGE: f32 = 0.5;
const HALO_STEPS: usize = 8;

pub struct Inked {
    pub nodes: Vec<NodeStyle>,
    pub edges: Vec<EdgeStyle>,
    pub node_order: Vec<usize>,
    pub edge_order: Vec<usize>,
    pub palette: Palette,
    pub node_scale: f32,
}

pub struct Scene {
    pub graph: Rc<ConnectionsGraph>,
    pub inked: Rc<Inked>,
    pub at: Projection,
    pub fitted: Projection,
    pub ratio: f32,
    pub origin: Point<Pixels>,
    pub grid: TitleGrid,
    pub hovered: Option<usize>,
    pub selected: Option<usize>,
    pub shows_edges: bool,
    pub shows_titles: bool,
    pub title_font: Font,
    pub title_size: Pixels,
}

fn ordered<T>(items: &[T], depth: impl Fn(&T) -> Depth) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|index| depth(&items[*index]));
    order
}

impl Inked {
    pub fn new(
        nodes: Vec<NodeStyle>,
        edges: Vec<EdgeStyle>,
        palette: Palette,
        node_scale: f32,
    ) -> Self {
        Self {
            node_order: ordered(&nodes, |style| style.depth),
            edge_order: ordered(&edges, |style| style.depth),
            nodes,
            edges,
            palette,
            node_scale,
        }
    }
}

fn disc(center: Point<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    let square = Bounds::centered_at(center, size(px(radius * 2.), px(radius * 2.)));
    window.paint_quad(fill(square, color).corner_radii(px(radius)));
}

impl Scene {
    fn center(&self, node: usize) -> Point<f32> {
        let node = &self.graph.nodes[node];
        self.at.place(node.x, node.y)
    }

    fn on_screen(&self, at: Point<f32>) -> Point<Pixels> {
        self.origin + at.map(px)
    }

    fn radius(&self, node: usize) -> f32 {
        self.at
            .length(self.graph.nodes[node].size * self.inked.node_scale)
    }

    fn sees(&self, at: Point<f32>, margin: Size<f32>) -> bool {
        let area = self.at.area();
        at.x >= -margin.width
            && at.y >= -margin.height
            && at.x <= area.width + margin.width
            && at.y <= area.height + margin.height
    }

    fn crosses(&self, from: Point<f32>, to: Point<f32>) -> bool {
        let area = self.at.area();
        from.x.max(to.x) >= 0.
            && from.y.max(to.y) >= 0.
            && from.x.min(to.x) <= area.width
            && from.y.min(to.y) <= area.height
    }

    fn paint_edges(&self, window: &mut Window) {
        let soft = 1. / window.scale_factor();
        let edges = self.inked.edge_order.iter().filter_map(|index| {
            let edge = &self.graph.edges[*index];
            let (from, to) = (self.center(edge.source), self.center(edge.target));
            self.crosses(from, to)
                .then(|| (from, to, self.inked.edges[*index]))
        });
        let mut group: Vec<[Point<f32>; 4]> = Vec::with_capacity(EDGES_IN_A_PATH);
        let mut ink: Option<Hsla> = None;
        for (from, to, style) in edges {
            let along = to - from;
            let length = along.x.hypot(along.y);
            if length <= f32::EPSILON {
                continue;
            }
            let is_full = group.len() == EDGES_IN_A_PATH;
            if let Some(held) = ink.filter(|held| is_full || *held != style.color) {
                self.paint_group(&mut group, held, window);
            }
            ink = Some(style.color);
            let width = self.at.length(style.width).max(THINNEST_EDGE) - soft;
            let side = point(-along.y, along.x) * (width / 2. / length);
            group.push([from + side, from - side, to - side, to + side]);
        }
        if let Some(ink) = ink {
            self.paint_group(&mut group, ink, window);
        }
    }

    fn paint_group(&self, group: &mut Vec<[Point<f32>; 4]>, ink: Hsla, window: &mut Window) {
        let mut path = PathBuilder::fill();
        for corners in group.drain(..) {
            path.add_polygon(&corners.map(|corner| self.on_screen(corner)), true);
        }
        match path.build() {
            Ok(path) => window.paint_path(path, ink),
            Err(error) => tracing::error!(%error, "could not draw the lines between notes"),
        }
    }

    fn paint_node(&self, node: usize, window: &mut Window) {
        let (center, radius) = (self.center(node), self.radius(node));
        if self.sees(center, size(radius, radius)) {
            let color = self.inked.nodes[node].color;
            disc(self.on_screen(center), radius - SOFT_EDGE, color, window);
        }
    }

    fn titled(&self) -> Vec<usize> {
        let candidates = self.inked.nodes.iter().enumerate();
        let candidates = candidates.filter(|(_, style)| style.is_labelled);
        let mut titled = self.grid.chosen(
            candidates
                .clone()
                .map(|(node, _)| {
                    let shown = &self.graph.nodes[node];
                    Candidate {
                        node,
                        id: &shown.id,
                        size: shown.size,
                        fitted: self.fitted.place(shown.x, shown.y),
                    }
                })
                .collect(),
            self.at.area(),
            self.ratio,
        );
        titled.extend(
            candidates
                .filter(|(_, style)| style.forces_label)
                .map(|(node, _)| node),
        );
        titled.sort_unstable();
        titled.dedup();
        titled
    }

    fn paint_title(&self, node: usize, window: &mut Window, cx: &mut App) {
        let (style, center) = (&self.inked.nodes[node], self.center(node));
        if !style.is_labelled || !self.sees(center, TITLE_MARGIN) {
            return;
        }
        let text = SharedString::from(shortened(&self.graph.nodes[node].label()));
        let (weight, size) = match style.is_strong {
            true => (FontWeight::SEMIBOLD, self.title_size + px(STRONG_STEP)),
            false => (FontWeight::NORMAL, self.title_size),
        };
        let font = Font {
            weight,
            ..self.title_font.clone()
        };
        let shape = |color: Hsla, window: &mut Window| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text_system = window.text_system().clone();
            text_system.shape_line(text.clone(), size, &[run], None)
        };
        let (halo, line) = (
            shape(self.inked.palette.ground, window),
            shape(style.ink, window),
        );
        let top = center.y + self.radius(node) + TITLE_GAP;
        let left = center.x - f32::from(line.width) / 2.;
        let at = self.on_screen(point(left, top).map(f32::round));
        let halos = (0..HALO_STEPS).map(|step| {
            let turn = step as f32 / HALO_STEPS as f32 * std::f32::consts::TAU;
            at + point(px(turn.cos() * TITLE_HALO), px(turn.sin() * TITLE_HALO))
        });
        let mut paint = |line: &ShapedLine, at: Point<Pixels>, window: &mut Window| {
            if let Err(error) = line.paint(at, size, TextAlign::Left, None, window, cx) {
                tracing::error!(%error, "could not draw a note title");
            }
        };
        window.paint_layer(|window| halos.for_each(|at| paint(&halo, at, window)));
        window.paint_layer(|window| paint(&line, at, window));
    }

    fn paint_mark(&self, node: usize, window: &mut Window) {
        let (center, radius) = (self.on_screen(self.center(node)), self.radius(node));
        if self.selected == Some(node) {
            return disc(center, radius + RING_GAP, self.inked.palette.halo(), window);
        }
        let reach = radius + RING_GAP + RING_WIDTH / 2.;
        let square = Bounds::centered_at(center, size(px(reach * 2.), px(reach * 2.)));
        let color = self.inked.palette.unlinked;
        let ring = outline(square, color, gpui::BorderStyle::Solid);
        window.paint_quad(ring.corner_radii(px(reach)).border_widths(px(RING_WIDTH)));
    }

    pub fn paint(&self, window: &mut Window, cx: &mut App) {
        if self.shows_edges {
            window.paint_layer(|window| self.paint_edges(window));
        }
        window.paint_layer(|window| {
            for node in &self.inked.node_order {
                self.paint_node(*node, window);
            }
        });
        if self.shows_titles {
            for node in self.titled() {
                self.paint_title(node, window, cx);
            }
        }
        let marked = [
            self.selected,
            self.hovered.filter(|_| self.hovered != self.selected),
        ];
        for node in marked.into_iter().flatten() {
            window.paint_layer(|window| self.paint_mark(node, window));
            self.paint_title(node, window, cx);
            window.paint_layer(|window| self.paint_node(node, window));
        }
    }
}
