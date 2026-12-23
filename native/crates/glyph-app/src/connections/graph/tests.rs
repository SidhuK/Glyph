use std::{collections::HashSet, rc::Rc, time::Instant};

use glyph_core::{
    connections::{ConnectionsGraph, ConnectionsLayout, space_connections_graph},
    index::types::{
        SpaceConnectionKind, SpaceConnections, SpaceConnectionsEdge, SpaceConnectionsNode,
    },
};
use gpui::{Hsla, Point, TestAppContext, point, px, size};

use super::{
    Display, GraphEvent, GraphView, Variant,
    camera::{Camera, Limits},
    focus::{Depth, Focus, Palette, Styles, Titles},
    projection::Frame,
    titles::{Candidate, shortened},
};
use crate::app::testing::TestApp;

const LIMITS: Limits = Limits {
    nearest: 0.12,
    farthest: 2.,
    padding: 40.,
    wheel: 1.5,
};
const DISPLAY: Display = Display {
    node_scale: 1.,
    link_opacity: 0.5,
    link_scale: 1.,
};

fn chain() -> ConnectionsGraph {
    let places = [
        ("a", (0., 0.)),
        ("b", (100., 0.)),
        ("c", (100., 100.)),
        ("d", (0., 100.)),
    ];
    let link = |from: &str, to: &str| SpaceConnectionsEdge {
        from_id: from.into(),
        to_id: to.into(),
        kind: SpaceConnectionKind::Link,
        weight: 1,
    };
    let notes = SpaceConnections {
        nodes: places
            .iter()
            .map(|(id, _)| SpaceConnectionsNode {
                id: (*id).into(),
                title: (*id).into(),
            })
            .collect(),
        edges: vec![link("a", "b"), link("b", "c"), link("d", "c")],
        tags: Vec::new(),
        tag_edges: Vec::new(),
    };
    let positions = places.map(|(id, place)| (id.to_owned(), place)).into();
    space_connections_graph(&notes, &ConnectionsLayout { positions })
}

fn palette() -> Palette {
    Palette {
        ground: gpui::white(),
        text: gpui::black(),
        linked: gpui::red(),
        unlinked: gpui::yellow(),
        accent: gpui::blue(),
    }
}

fn node_colors(graph: &ConnectionsGraph, focus: &Focus) -> Vec<(Hsla, Depth)> {
    let styles = Styles {
        graph,
        focus,
        palette: palette(),
        display: DISPLAY,
        titles: Titles::default(),
    };
    let nodes = (0..graph.nodes.len()).map(|index| styles.node(index));
    nodes.map(|style| (style.color, style.depth)).collect()
}

#[test]
fn a_fitted_graph_lies_inside_the_padding() {
    let graph = chain();
    let camera = Camera::new(LIMITS);
    let projection = camera.project(Frame::around(&graph), size(800., 600.));
    let placed = graph
        .nodes
        .iter()
        .map(|node| projection.place(node.x, node.y));
    for at in placed {
        assert!(at.x >= 40. && at.x <= 760., "{at:?}");
        assert!(at.y >= 39.9 && at.y <= 560.1, "{at:?}");
    }
    assert_eq!(camera.percent(), 100);
}

#[test]
fn the_wheel_zooms_around_the_pointer_and_stops_at_the_limits() {
    let frame = Frame::around(&chain());
    let area = size(800., 600.);
    let mut camera = Camera::new(LIMITS);
    let pointer = point(200., 150.);
    let under = camera.project(frame, area).graph_at(pointer);
    let mut now = Instant::now();
    for _ in 0..12 {
        now += std::time::Duration::from_millis(400);
        camera.wheel(&camera.project(frame, area), pointer, true, now);
        camera.land();
        let still = camera.project(frame, area).graph_at(pointer);
        assert!((still - under).x.abs() < 0.1 && (still - under).y.abs() < 0.1);
    }
    assert_eq!(camera.ratio(), LIMITS.nearest);
    camera.fit(now);
    camera.land();
    assert_eq!(camera.percent(), 100);
}

#[test]
fn selecting_a_note_keeps_its_neighbours_and_fades_the_rest() {
    let graph = chain();
    let mut focus = Focus::default();
    focus.selected = Some(0);
    let faded = palette().tone(gpui::red(), 0.35);
    assert_eq!(
        node_colors(&graph, &focus),
        [
            (gpui::blue(), Depth::Front),
            (gpui::red(), Depth::Near),
            (faded, Depth::Back),
            (faded, Depth::Back),
        ]
    );
}

#[test]
fn a_path_wins_over_a_search_and_a_selection() {
    let graph = chain();
    let mut focus = Focus::default();
    (focus.selected, focus.matches) = (Some(3), Some(HashSet::from([3])));
    focus.set_path(Some(vec![0, 1, 2]));
    let depths = node_colors(&graph, &focus);
    let depths: Vec<Depth> = depths.into_iter().map(|(_, depth)| depth).collect();
    assert_eq!(
        depths,
        [Depth::Front, Depth::Front, Depth::Front, Depth::Back]
    );
}

#[test]
fn titles_fill_each_cell_with_the_largest_notes_first() {
    let candidate = |node, id, size, x| Candidate {
        node,
        id,
        size,
        fitted: point(x, 10.),
    };
    let grid = Variant::Space.grid(0);
    let shown = |ratio| {
        let near = vec![
            candidate(0, "small", 3., 10.),
            candidate(1, "large", 9., 20.),
            candidate(2, "far", 1., 500.),
        ];
        let mut shown = grid.chosen(near, size(800., 600.), ratio);
        shown.sort_unstable();
        shown
    };
    assert_eq!(shown(1.), [1, 2]);
    assert_eq!(shown(0.5), [0, 1, 2]);
}

#[test]
fn long_titles_are_cut_to_forty_characters() {
    assert_eq!(shortened("Short"), "Short");
    let cut = shortened(&"é".repeat(60));
    assert_eq!(cut.chars().count(), 40);
    assert!(cut.ends_with('…'));
}

#[gpui::test]
fn pressing_and_dragging_tell_clicks_from_pans(cx: &mut TestAppContext) {
    let _app = TestApp::start(cx);
    let (view, cx) = cx.add_window_view(|_, _| GraphView::new(Variant::Space, DISPLAY));
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let hearing = heard.clone();
    let _heard = cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &GraphEvent, _| match event {
            GraphEvent::Moved => {}
            event => hearing.borrow_mut().push(*event),
        })
    });
    view.update(cx, |view, cx| view.show(Rc::new(chain()), cx));
    cx.run_until_parked();
    let first = |view: &GraphView| -> Point<gpui::Pixels> {
        view.bounds.origin + view.projection().place(0., 0.).map(px)
    };
    let at = view.read_with(cx, |view, _| first(view));
    cx.simulate_click(at, gpui::Modifiers::default());
    assert!(matches!(
        heard.borrow().as_slice(),
        [GraphEvent::NodeClicked { node: 0, .. }]
    ));
    let held = Some(gpui::MouseButton::Left);
    let none = gpui::Modifiers::default();
    let start = at + point(px(40.), px(-40.));
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, none);
    for step in 1..=5 {
        cx.simulate_mouse_move(start + point(px(step as f32 * 10.), px(0.)), held, none);
    }
    let moved = view.read_with(cx, |view, _| first(view));
    assert!((f32::from(moved.x - at.x) - 50.).abs() < 0.5);
    cx.simulate_mouse_up(
        start + point(px(50.), px(0.)),
        gpui::MouseButton::Left,
        none,
    );
    assert_eq!(heard.borrow().len(), 1);
}
