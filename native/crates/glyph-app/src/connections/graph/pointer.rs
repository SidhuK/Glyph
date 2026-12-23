use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Context, DispatchPhase, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, Window, px,
};

use super::{
    titles::Variant,
    view::{GraphEvent, GraphView},
};

const DRAG_REST: Duration = Duration::from_millis(100);
const STEADY_MOVES: usize = 3;

pub struct Press {
    node: Option<usize>,
    drags_node: bool,
    last: Point<Pixels>,
    moves: usize,
    moved_at: Option<Instant>,
    modifiers: Modifiers,
}

impl Press {
    pub fn is_panning(&self) -> bool {
        !self.drags_node && self.moves > 0
    }
}

impl GraphView {
    fn local(&self, position: Point<Pixels>) -> Point<f32> {
        (position - self.bounds.origin).map(f32::from)
    }

    fn node_at(&self, position: Point<Pixels>) -> Option<usize> {
        let (at, projection) = (self.local(position), self.projection());
        let nodes = self.graph.nodes.iter().enumerate();
        let near = nodes.filter_map(|(index, node)| {
            let away = projection.place(node.x, node.y) - at;
            let distance = away.x.hypot(away.y);
            (distance <= self.radius(index)).then_some((index, distance))
        });
        near.min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(index, _)| index)
    }

    pub(super) fn set_hovered(&mut self, node: Option<usize>, cx: &mut Context<Self>) {
        if self.hovered != node {
            self.hovered = node;
            cx.emit(GraphEvent::Moved);
            cx.notify();
        }
    }

    pub(super) fn hovering(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.press.is_none() && event.pressed_button.is_none() {
            self.set_hovered(self.node_at(event.position), cx);
        }
    }

    pub(super) fn pressed(
        &mut self,
        event: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let node = self.node_at(event.position);
        if event.click_count.is_multiple_of(2) {
            let (projection, at) = (self.projection(), self.local(event.position));
            self.camera.double_click(&projection, at, Instant::now());
            return self.settle(cx);
        }
        let is_free = |node: usize| !self.graph.nodes[node].is_center;
        self.press = Some(Press {
            drags_node: self.variant == Variant::Local && node.is_some_and(is_free),
            node,
            last: event.position,
            moves: 0,
            moved_at: None,
            modifiers: event.modifiers,
        });
        cx.notify();
    }

    pub(super) fn follow_pointer(graph: &Entity<Self>, window: &mut Window) {
        let (moved, released) = (graph.clone(), graph.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && moved.read(cx).press.is_some() {
                moved.update(cx, |graph, cx| graph.dragged(event, cx));
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture
                && event.button == MouseButton::Left
                && released.read(cx).press.is_some()
            {
                released.update(cx, |graph, cx| graph.released(cx));
            }
        });
    }

    fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return self.released(cx);
        }
        let projection = self.projection();
        let Some(press) = &mut self.press else {
            return;
        };
        if press.last == event.position {
            return;
        }
        let from = std::mem::replace(&mut press.last, event.position);
        press.moves += 1;
        press.moved_at = Some(Instant::now());
        match (press.drags_node, press.node) {
            (true, Some(node)) => self.drag_node(node, event.position),
            _ => self.camera.pan(&projection, from, event.position),
        }
        cx.emit(GraphEvent::Moved);
        cx.notify();
    }

    fn drag_node(&mut self, node: usize, position: Point<Pixels>) {
        let at = self.projection().graph_at(self.local(position));
        let graph = Rc::make_mut(&mut self.graph);
        (graph.nodes[node].x, graph.nodes[node].y) = (at.x, at.y);
        self.frame = super::projection::Frame::around(&self.graph);
    }

    fn released(&mut self, cx: &mut Context<Self>) {
        let Some(press) = self.press.take() else {
            return;
        };
        cx.notify();
        let is_click = match press.drags_node {
            true => press.moves == 0,
            false => press.moves < STEADY_MOVES,
        };
        if is_click {
            cx.emit(match press.node {
                Some(node) => GraphEvent::NodeClicked {
                    node,
                    modifiers: press.modifiers,
                },
                None => GraphEvent::StageClicked,
            });
        } else if press.is_panning() && press.moved_at.is_some_and(|at| at.elapsed() < DRAG_REST) {
            self.camera.coast(Instant::now());
            self.settle(cx);
        }
    }

    pub(super) fn scrolled(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let moved = match event.delta {
            ScrollDelta::Pixels(delta) => delta.y / px(1.),
            ScrollDelta::Lines(delta) => delta.y,
        };
        if moved == 0. {
            return;
        }
        cx.stop_propagation();
        let (projection, at) = (self.projection(), self.local(event.position));
        self.camera
            .wheel(&projection, at, moved > 0., Instant::now());
        self.settle(cx);
    }
}
