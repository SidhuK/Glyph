use std::{collections::HashSet, rc::Rc, time::Instant};

use glyph_core::connections::ConnectionsGraph;
use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, Modifiers, MouseButton, Pixels, Point, Render,
    Size, Styled as _, Window, canvas, div, prelude::*,
};

use super::{
    camera::{Camera, Limits},
    focus::{Display, Focus, Palette, Styles, Titles},
    paint::{Inked, Scene},
    pointer::Press,
    projection::{Frame, Projection},
    titles::Variant,
};
use crate::theme::ActiveTheme as _;

const MANY_NODES: usize = 2_000;
const MANY_EDGES: usize = 5_000;
const HUGE_NODES: usize = 5_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hover {
    pub node: usize,
    pub at: Point<f32>,
    pub radius: f32,
    pub area: Size<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GraphEvent {
    NodeClicked { node: usize, modifiers: Modifiers },
    StageClicked,
    Moved,
}

pub struct GraphView {
    pub(super) variant: Variant,
    pub(super) graph: Rc<ConnectionsGraph>,
    pub(super) camera: Camera,
    pub(super) frame: Frame,
    pub(super) press: Option<Press>,
    pub(super) hovered: Option<usize>,
    pub(super) bounds: Bounds<Pixels>,
    focus: Focus,
    display: Display,
    threshold: u32,
    inked: Option<(Palette, Titles, Rc<Inked>)>,
}

impl EventEmitter<GraphEvent> for GraphView {}

fn limits(variant: Variant, nodes: usize) -> Limits {
    match variant {
        Variant::Local => Limits {
            nearest: 0.35,
            farthest: 2.2,
            padding: 72.,
            wheel: 1.7,
        },
        Variant::Space => Limits {
            nearest: if nodes >= HUGE_NODES { 0.05 } else { 0.12 },
            farthest: 2.,
            padding: 40.,
            wheel: 1.5,
        },
    }
}

impl GraphView {
    pub fn new(variant: Variant, display: Display) -> Self {
        let graph = Rc::<ConnectionsGraph>::default();
        Self {
            variant,
            camera: Camera::new(limits(variant, 0)),
            frame: Frame::around(&graph),
            graph,
            press: None,
            hovered: None,
            bounds: Bounds::default(),
            focus: Focus::default(),
            display,
            threshold: 0,
            inked: None,
        }
    }

    pub fn graph(&self) -> &Rc<ConnectionsGraph> {
        &self.graph
    }

    pub fn show(&mut self, graph: Rc<ConnectionsGraph>, cx: &mut Context<Self>) {
        self.camera = Camera::new(limits(self.variant, graph.nodes.len()));
        self.frame = Frame::around(&graph);
        self.graph = graph;
        self.focus = Focus::default();
        self.press = None;
        self.hovered = None;
        self.restyle(cx);
    }

    pub(super) fn restyle(&mut self, cx: &mut Context<Self>) {
        self.inked = None;
        cx.emit(GraphEvent::Moved);
        cx.notify();
    }

    pub fn select(&mut self, node: Option<usize>, cx: &mut Context<Self>) {
        self.focus.selected = node;
        self.restyle(cx);
    }

    pub fn selected(&self) -> Option<usize> {
        self.focus.selected
    }

    pub fn set_matches(&mut self, matches: Option<HashSet<usize>>, cx: &mut Context<Self>) {
        self.focus.matches = matches;
        self.restyle(cx);
    }

    pub fn set_path(&mut self, path: Option<Vec<usize>>, cx: &mut Context<Self>) {
        self.focus.set_path(path);
        self.restyle(cx);
    }

    pub fn set_display(&mut self, display: Display, threshold: u32, cx: &mut Context<Self>) {
        self.display = display;
        self.threshold = threshold;
        self.restyle(cx);
    }

    pub fn percent(&self) -> u32 {
        self.camera.percent()
    }

    pub fn zoom(&mut self, closer: bool, cx: &mut Context<Self>) {
        self.camera.zoom_step(closer, Instant::now());
        self.settle(cx);
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.camera.fit(Instant::now());
        self.settle(cx);
    }

    pub(super) fn settle(&mut self, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.camera.land();
        }
        cx.emit(GraphEvent::Moved);
        cx.notify();
    }

    pub(super) fn area(&self) -> Size<f32> {
        self.bounds.size.map(|side| f32::from(side).max(1.))
    }

    pub(super) fn projection(&self) -> Projection {
        self.camera.project(self.frame, self.area())
    }

    pub(super) fn radius(&self, node: usize) -> f32 {
        let size = self.graph.nodes[node].size * self.display.node_scale;
        self.projection().length(size)
    }

    pub fn hover(&self) -> Option<Hover> {
        let node = self.hovered?;
        let shown = self.graph.nodes.get(node)?;
        Some(Hover {
            node,
            at: self.projection().place(shown.x, shown.y),
            radius: self.radius(node),
            area: self.area(),
        })
    }

    fn inked(&mut self, palette: Palette) -> Rc<Inked> {
        let titles = self.variant.titles(self.threshold, self.camera.ratio());
        let known = self.inked.as_ref();
        if let Some((_, _, inked)) =
            known.filter(|(held, shown, _)| *held == palette && *shown == titles)
        {
            return inked.clone();
        }
        let styles = Styles {
            graph: &self.graph,
            focus: &self.focus,
            palette,
            display: self.display,
            titles,
        };
        let nodes = (0..self.graph.nodes.len()).map(|node| styles.node(node));
        let edges = self.graph.edges.iter().map(|edge| styles.edge(edge));
        let (nodes, edges) = (nodes.collect(), edges.collect());
        let inked = Rc::new(Inked::new(nodes, edges, palette, self.display.node_scale));
        self.inked = Some((palette, titles, inked.clone()));
        inked
    }

    fn scene(&mut self, cx: &App) -> Scene {
        let theme = cx.theme();
        let is_moving =
            self.camera.is_flying() || self.press.as_ref().is_some_and(Press::is_panning);
        let hides = |is_many: bool| is_moving && self.variant == Variant::Space && is_many;
        Scene {
            shows_edges: !hides(self.graph.edges.len() > MANY_EDGES),
            shows_titles: !hides(self.graph.nodes.len() > MANY_NODES),
            inked: self.inked(Palette::of(theme)),
            graph: self.graph.clone(),
            at: self.projection(),
            fitted: self.camera.fitted(self.frame, self.area()),
            ratio: self.camera.ratio(),
            origin: self.bounds.origin,
            grid: self.variant.grid(self.threshold),
            hovered: self.hovered,
            selected: self.focus.selected,
            title_font: gpui::font(theme.fonts.ui.clone()),
            title_size: theme.scale.text.xs,
        }
    }

    fn placed(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let is_resized = self.bounds.size != bounds.size;
        self.bounds = bounds;
        let has_moved = self.camera.advance(Instant::now());
        if self.camera.is_flying() {
            window.request_animation_frame();
        }
        if is_resized || has_moved {
            cx.defer_in(window, |_, _, cx| {
                cx.emit(GraphEvent::Moved);
                cx.notify();
            });
        }
    }
}

impl Render for GraphView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (placed, painted) = (cx.entity(), cx.entity());
        let drawing = canvas(
            move |bounds, window, cx| {
                placed.update(cx, |graph, cx| {
                    graph.placed(bounds, window, cx);
                    graph.scene(cx)
                })
            },
            move |bounds, scene, window, cx| {
                Self::follow_pointer(&painted, window);
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    scene.paint(window, cx);
                });
            },
        );
        let is_held = self.press.is_some();
        div()
            .id("connections-graph")
            .debug_selector(|| "connections-graph".into())
            .size_full()
            .cursor(match is_held {
                true => CursorStyle::ClosedHand,
                false => CursorStyle::OpenHand,
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_mouse_move(cx.listener(Self::hovering))
            .on_hover(cx.listener(|graph, inside: &bool, _, cx| {
                if !inside {
                    graph.set_hovered(None, cx);
                }
            }))
            .on_scroll(cx.listener(Self::scrolled))
            .child(drawing.size_full())
    }
}
