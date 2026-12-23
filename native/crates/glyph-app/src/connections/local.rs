use std::rc::Rc;

use glyph_core::{api::note_local_connections, connections::local_connections_graph};
use gpui::{
    Context, Entity, IntoElement, Render, SharedString, Subscription, Task, Window, div,
    prelude::*, px,
};
use gpui_component::WindowExt as _;

use super::{
    graph::{Display, GraphEvent, GraphView, Variant},
    open_node,
};
use crate::{
    shell::{ShellContext, SpaceEvent},
    t,
    theme::ActiveTheme as _,
    ui::{DialogSpec, FocusRing as _, HoverFill, HoverFilled as _, Named as _},
};

const DISPLAY: Display = Display {
    node_scale: 1.,
    link_opacity: 0.45,
    link_scale: 1.,
};

struct LocalConnections {
    context: ShellContext,
    note: SharedString,
    view: Entity<GraphView>,
    error: Option<SharedString>,
    loading: Option<Task<()>>,
    _changes: [Subscription; 2],
}

fn dialog_size(window: &Window) -> (f32, f32) {
    let screen = window.viewport_size().map(f32::from);
    let (width, height) = if screen.width <= 640. {
        (
            screen.width - 8.,
            (screen.height * 0.58).min(screen.height - 96.).max(320.),
        )
    } else if screen.width <= 900. {
        (
            (screen.width * 0.92).min(760.).min(screen.width - 16.),
            (screen.height * 0.6).min(screen.height - 112.).max(360.),
        )
    } else {
        (
            (screen.width * 0.68)
                .clamp(620., 1040.)
                .min(screen.width - 32.),
            (screen.height * 0.66).clamp(460., 760.),
        )
    };
    (width, height.min(screen.height - 88.))
}

impl LocalConnections {
    fn new(
        context: &ShellContext,
        note: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.new(|_| GraphView::new(Variant::Local, DISPLAY));
        let changes = [
            cx.subscribe_in(&view, window, |local, _, event, window, cx| {
                local.follow(event, window, cx);
            }),
            cx.subscribe_in(
                &context.changes,
                window,
                |local, _, _: &SpaceEvent, window, cx| local.load(window, cx),
            ),
        ];
        let mut local = Self {
            context: context.clone(),
            note,
            view,
            error: None,
            loading: None,
            _changes: changes,
        };
        local.load(window, cx);
        local
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.note.to_string();
        let read = self.context.run(cx, move |core, window| {
            let connections = note_local_connections(core, window, note)?;
            Ok::<_, String>(local_connections_graph(&connections))
        });
        self.loading = Some(cx.spawn_in(window, async move |this, cx| {
            let read = read.await;
            let shown = this.update(cx, |local, cx| {
                match read {
                    Ok(graph) => local.show(graph, cx),
                    Err(error) => local.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the connections closed before they were read");
            }
        }));
    }

    fn show(&mut self, graph: glyph_core::connections::ConnectionsGraph, cx: &mut Context<Self>) {
        self.error = None;
        self.view
            .update(cx, |view, cx| view.show(Rc::new(graph), cx));
    }

    fn follow(&mut self, event: &GraphEvent, window: &mut Window, cx: &mut Context<Self>) {
        let node = match event {
            GraphEvent::NodeClicked { node, .. } => Some(*node),
            GraphEvent::StageClicked => None,
            GraphEvent::Moved => return,
        };
        let view = self.view.read(cx);
        if node.is_none() || view.selected() != node {
            return self.view.update(cx, |view, cx| view.select(node, cx));
        }
        let graph = view.graph().clone();
        if let Some(node) = node.and_then(|node| graph.nodes.get(node)) {
            window.close_dialog(cx);
            let (context, node) = (self.context.clone(), node.clone());
            window.defer(cx, move |window, cx| open_node(&context, &node, window, cx));
        }
    }
}

impl Render for LocalConnections {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, height) = dialog_size(window);
        let theme = cx.theme();
        let colors = theme.colors;
        let close = div()
            .id("close-connections")
            .named_button(t!("connections.closeAria"))
            .debug_selector(|| "close-connections".into())
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .flex()
            .size(px(28.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.md)
            .text_color(colors.text_secondary)
            .cursor_pointer()
            .occlude()
            .hover(move |style| style.text_color(colors.text_primary))
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child("×")
            .on_click(|_, window, cx| window.close_dialog(cx));
        div()
            .debug_selector(|| "local-connections".into())
            .relative()
            .w_full()
            .h(px(height))
            .overflow_hidden()
            .rounded(theme.radius.lg)
            .map(|body| match &self.error {
                Some(error) => body.child(
                    div()
                        .flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .px(px(48.))
                        .text_center()
                        .text_size(theme.scale.text.sm)
                        .text_color(colors.text_secondary)
                        .child(t!("connections.loadFailed", error = error)),
                ),
                None => body.child(self.view.clone()),
            })
            .child(close)
    }
}

pub fn open(context: &ShellContext, note: SharedString, window: &mut Window, cx: &mut gpui::App) {
    let local = cx.new(|cx| LocalConnections::new(context, note, window, cx));
    let (width, _) = dialog_size(window);
    DialogSpec::untitled()
        .bare(px(0.))
        .width(px(width))
        .body(move |_, _| local.clone())
        .open(window, cx);
}
