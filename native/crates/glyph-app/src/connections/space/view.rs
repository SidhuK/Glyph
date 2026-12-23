use std::rc::Rc;

use glyph_core::connections::ConnectionsGraph;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Modifiers, MouseButton,
    Render, SharedString, Subscription, Window, div, prelude::*,
};

use super::{
    data::{Data, DataEvent, Links, Progress},
    grid::dot_grid,
    options::{Options, display},
    peek::Previews,
    route::{Route, RouteEnd},
    toolbar::Toolbar,
};
use crate::{
    connections::{
        graph::{GraphEvent, GraphView, Variant},
        open_node,
    },
    shell::ShellContext,
    t,
    theme::ActiveTheme as _,
    ui::{InputEvent, InputState},
};

pub struct SpaceView {
    pub(super) context: ShellContext,
    pub(super) data: Entity<Data>,
    pub(super) options: Entity<Options>,
    pub(super) view: Entity<GraphView>,
    pub(super) search: Entity<InputState>,
    pub(super) selected: Option<String>,
    pub(super) route: Route,
    pub(super) expanded: Option<Vec<usize>>,
    pub(super) previews: Previews,
    toolbar: Entity<Toolbar>,
    focus: FocusHandle,
    _changes: [Subscription; 6],
}

impl Focusable for SpaceView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SpaceView {
    pub fn new(context: &ShellContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = cx.new(|cx| Options::new(context, cx));
        let shown = options.read(cx).shown.clone();
        let data = cx.new(|cx| Data::new(context, shown.min_connections as usize, window, cx));
        let view = cx.new(|cx| {
            let mut view = GraphView::new(Variant::Space, display(&shown));
            view.set_display(display(&shown), shown.label_zoom_threshold, cx);
            view
        });
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder(t!("connections.searchPlaceholder")));
        let changes = [
            cx.observe(&data, |_, _, cx| cx.notify()),
            cx.subscribe(&data, |view, _, event, cx| match event {
                DataEvent::Arranged => view.arranged(cx),
                DataEvent::NotesChanged => view.previews.forget(),
            }),
            cx.subscribe_in(&options, window, |view, _, _, window, cx| {
                view.follow_options(window, cx);
            }),
            cx.subscribe_in(&view, window, |view, _, event, window, cx| match event {
                GraphEvent::NodeClicked { node, modifiers } => {
                    view.clicked(*node, *modifiers, window, cx);
                }
                GraphEvent::StageClicked => view.select(None, cx),
                GraphEvent::Moved => cx.notify(),
            }),
            cx.subscribe(&search, |view, _, event, cx| match event {
                InputEvent::Change => view.search_changed(cx),
                _ => cx.notify(),
            }),
            cx.observe_window_activation(window, |_, _, cx| cx.notify()),
        ];
        let host = cx.entity().downgrade();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            context: context.clone(),
            toolbar: cx.new(|cx| Toolbar::new(host, &data, &options, &search, window, cx)),
            data,
            options,
            view,
            search,
            selected: None,
            route: Route::default(),
            expanded: None,
            previews: Previews::default(),
            focus,
            _changes: changes,
        }
    }

    pub fn toolbar(&self) -> &Entity<Toolbar> {
        &self.toolbar
    }

    pub(super) fn graph(&self, cx: &gpui::App) -> Rc<ConnectionsGraph> {
        self.view.read(cx).graph().clone()
    }

    pub(super) fn links(&self, node: usize, cx: &gpui::App) -> Links {
        let data = self.data.read(cx);
        let arranged = data.arranged();
        arranged
            .and_then(|arranged| arranged.links.get(node).copied())
            .unwrap_or_default()
    }

    fn arranged(&mut self, cx: &mut Context<Self>) {
        let graph = self.data.read(cx).arranged();
        let Some(graph) = graph.map(|arranged| arranged.graph.clone()) else {
            return;
        };
        let selected = self.selected.as_ref().and_then(|id| graph.position(id));
        let matches = graph.search(&self.search.read(cx).value());
        let path = self.route.steps(&graph);
        self.view.update(cx, |view, cx| {
            view.show(graph, cx);
            view.select(selected, cx);
            view.set_matches(matches, cx);
            view.set_path(path, cx);
        });
        cx.notify();
    }

    fn follow_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.options.read(cx).shown.clone();
        self.view.update(cx, |view, cx| {
            view.set_display(display(&shown), shown.label_zoom_threshold, cx);
        });
        self.data.update(cx, |data, cx| {
            data.set_minimum(shown.min_connections as usize, window, cx);
        });
        cx.notify();
    }

    fn search_changed(&mut self, cx: &mut Context<Self>) {
        let matches = self.graph(cx).search(&self.search.read(cx).value());
        self.view
            .update(cx, |view, cx| view.set_matches(matches, cx));
        cx.notify();
    }

    pub(super) fn select(&mut self, node: Option<usize>, cx: &mut Context<Self>) {
        let graph = self.graph(cx);
        self.selected = node.map(|node| graph.nodes[node].id.clone());
        self.view.update(cx, |view, cx| view.select(node, cx));
        cx.notify();
    }

    pub(super) fn is_path_mode(&self) -> bool {
        self.route.is_picking
    }

    pub(super) fn show_route(&mut self, cx: &mut Context<Self>) {
        let path = self.route.steps(&self.graph(cx));
        self.view.update(cx, |view, cx| view.set_path(path, cx));
        cx.notify();
    }

    pub fn set_path_mode(&mut self, picking: bool, cx: &mut Context<Self>) {
        self.route.is_picking = picking;
        if !picking {
            self.route.clear();
            self.show_route(cx);
        }
        cx.notify();
    }

    pub(super) fn clicked(
        &mut self,
        node: usize,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let graph = self.graph(cx);
        let Some(shown) = graph.nodes.get(node) else {
            return;
        };
        if modifiers.platform {
            return open_node(&self.context, shown, window, cx);
        }
        if self.is_path_mode() {
            let is_first = modifiers.shift || self.route.from(&graph).is_none();
            let end = if is_first {
                RouteEnd::From
            } else {
                RouteEnd::To
            };
            self.route.pick(&shown.id, end);
            self.show_route(cx);
        }
        self.select(Some(node), cx);
    }

    pub(super) fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let graph = self.graph(cx);
        let selected = self.view.read(cx).selected();
        if let Some(node) = selected.and_then(|node| graph.nodes.get(node)) {
            open_node(&self.context, node, window, cx);
        }
    }

    pub fn escaped(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.search.read(cx).value().is_empty() {
            self.search
                .update(cx, |search, cx| search.set_value("", window, cx));
            self.search_changed(cx);
        } else if self.selected.is_some() {
            self.select(None, cx);
        } else if self.is_path_mode() {
            self.set_path_mode(false, cx);
        } else {
            return false;
        }
        true
    }

    pub fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if key == "escape" && self.escaped(window, cx) {
            return cx.stop_propagation();
        }
        if key == "f" && held.platform && !(held.control || held.alt || held.shift) {
            cx.stop_propagation();
            self.search.update(cx, |search, cx| {
                search.focus(window, cx);
                search.select_all(window, cx);
            });
        }
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let data = self.data.read(cx);
        let has_links = data.has_links();
        match &data.progress {
            Progress::Loading => vec![self.waiting(t!("connections.loading"), cx)],
            Progress::Arranging => vec![self.waiting(t!("connections.arranging"), cx)],
            Progress::Failed(error) => vec![self.failed(error.clone(), cx)],
            Progress::Ready(_) if !has_links => {
                vec![self.empty(cx), self.zoom_controls(true, cx)]
            }
            Progress::Ready(arranged) if arranged.graph.nodes.is_empty() => {
                vec![self.unconnected(cx)]
            }
            Progress::Ready(_) => {
                let graph = self.view.clone().into_any_element();
                let mut layers = vec![graph, self.legend(cx), self.zoom_controls(false, cx)];
                layers.extend(self.path_bar(window, cx));
                layers.extend(self.inspector(window, cx));
                layers.extend(self.hover_peek(window, cx));
                layers
            }
        }
    }
}

impl Render for SpaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_failed = matches!(self.data.read(cx).progress, Progress::Failed(_));
        let body = self.body(window, cx);
        let focus = self.focus.clone();
        div()
            .id("space-connections")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().colors.bg_primary)
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx)
            })
            .on_key_down(cx.listener(Self::pressed))
            .when(!has_failed, |host| host.child(dot_grid(cx)))
            .children(body)
    }
}

pub(super) fn percent(percent: u32) -> SharedString {
    format!("{percent}%").into()
}
