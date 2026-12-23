use std::{collections::HashSet, rc::Rc, sync::Arc, time::Instant};

use glyph_core::{
    api::space_connections,
    connections::{
        ConnectionsGraph, ConnectionsLayout, LARGE_GRAPH_NOTES, NodeKind, has_same_layout,
        space_connections_graph, space_connections_layout, with_minimum_links,
    },
    index::types::SpaceConnections,
};
use gpui::{
    AppContext as _, Context, EventEmitter, Global, PromptButton, PromptLevel, SharedString,
    Subscription, Task, Window,
};

use crate::{
    shell::{ShellContext, SpaceEvent},
    t,
};

#[derive(Default)]
struct WarnedSpaces(HashSet<SharedString>);

impl Global for WarnedSpaces {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Links {
    pub out: usize,
    pub back: usize,
}

pub struct Arranged {
    pub graph: Rc<ConnectionsGraph>,
    pub links: Vec<Links>,
}

struct Kept {
    notes: Arc<SpaceConnections>,
    layout: Arc<ConnectionsLayout>,
}

pub enum Progress {
    Loading,
    Arranging,
    Failed(SharedString),
    Ready(Arranged),
}

pub enum DataEvent {
    Arranged,
    NotesChanged,
}

pub struct Data {
    context: ShellContext,
    notes: Option<Arc<SpaceConnections>>,
    kept: Option<Kept>,
    pub progress: Progress,
    minimum: usize,
    fetching: Option<Task<()>>,
    arranging: Option<Task<()>>,
    is_outdated: bool,
    _changes: Subscription,
}

impl EventEmitter<DataEvent> for Data {}

fn count_links(graph: &ConnectionsGraph) -> Vec<Links> {
    let mut links = vec![Links::default(); graph.nodes.len()];
    let mut seen = HashSet::new();
    let is_note = |node: usize| graph.nodes[node].kind == NodeKind::Note;
    for edge in &graph.edges {
        if seen.insert((edge.source, edge.target)) && is_note(edge.source) && is_note(edge.target) {
            links[edge.source].out += 1;
            links[edge.target].back += 1;
        }
    }
    links
}

impl Data {
    pub fn new(
        context: &ShellContext,
        minimum: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.subscribe_in(
            &context.changes,
            window,
            |data, _, _: &SpaceEvent, window, cx| {
                cx.emit(DataEvent::NotesChanged);
                data.fetch(window, cx);
            },
        );
        let mut data = Self {
            context: context.clone(),
            notes: None,
            kept: None,
            progress: Progress::Loading,
            minimum,
            fetching: None,
            arranging: None,
            is_outdated: false,
            _changes: changes,
        };
        data.fetch(window, cx);
        data
    }

    pub fn is_fetching_first(&self) -> bool {
        matches!(self.progress, Progress::Loading)
    }

    pub fn has_links(&self) -> bool {
        self.notes
            .as_ref()
            .is_some_and(|notes| !notes.edges.is_empty())
    }

    pub fn arranged(&self) -> Option<&Arranged> {
        match &self.progress {
            Progress::Ready(arranged) => Some(arranged),
            _ => None,
        }
    }

    pub fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.progress = Progress::Loading;
        self.kept = None;
        self.fetch(window, cx);
        cx.notify();
    }

    pub fn set_minimum(&mut self, minimum: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.minimum != minimum {
            self.minimum = minimum;
            self.arrange(window, cx);
        }
    }

    fn fetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fetched = self.context.run(cx, space_connections);
        self.fetching = Some(cx.spawn_in(window, async move |this, cx| {
            let fetched = fetched.await;
            let shown = this.update_in(cx, |data, window, cx| match fetched {
                Ok(notes) => data.received(notes, window, cx),
                Err(error) => data.fail(error, cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the connections closed before their notes were read");
            }
        }));
    }

    fn fail(&mut self, error: String, cx: &mut Context<Self>) {
        self.progress = Progress::Failed(error.into());
        cx.notify();
    }

    fn received(&mut self, notes: SpaceConnections, window: &mut Window, cx: &mut Context<Self>) {
        let count = notes.nodes.len();
        self.notes = Some(Arc::new(notes));
        let warned = &mut cx.default_global::<WarnedSpaces>().0;
        if count <= LARGE_GRAPH_NOTES || !warned.insert(self.context.space.clone()) {
            return self.arrange(window, cx);
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &t!("connections.largeGraphTitle"),
            Some(&t!("connections.largeGraphBody", count = count)),
            &[PromptButton::ok(t!("connections.largeGraphContinue"))],
            cx,
        );
        self.fetching = Some(cx.spawn_in(window, async move |this, cx| {
            if answer.await.is_err() {
                tracing::debug!("the warning about a large graph closed without an answer");
            }
            if let Err(error) = this.update_in(cx, |data, window, cx| data.arrange(window, cx)) {
                tracing::debug!(%error, "the connections closed before they were arranged");
            }
        }));
    }

    fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(notes) = self.notes.clone() else {
            return;
        };
        if self.arranging.is_some() {
            self.is_outdated = true;
            return;
        }
        if notes.edges.is_empty() {
            self.finish(ConnectionsGraph::default(), Vec::new(), cx);
            return;
        }
        let minimum = self.minimum;
        let kept = self.kept.take();
        let work = cx.background_spawn(async move {
            let started = Instant::now();
            let shown = Arc::new(with_minimum_links(&notes, minimum));
            let layout = kept
                .filter(|kept| has_same_layout(&kept.notes, &shown))
                .map(|kept| kept.layout);
            let layout = layout.unwrap_or_else(|| Arc::new(space_connections_layout(&shown)));
            let graph = space_connections_graph(&shown, &layout);
            let links = count_links(&graph);
            tracing::debug!(nodes = graph.nodes.len(), elapsed = ?started.elapsed(), "arranged the connections");
            let kept = Kept {
                notes: shown,
                layout,
            };
            (kept, graph, links)
        });
        if !matches!(self.progress, Progress::Ready(_)) {
            self.progress = Progress::Arranging;
        }
        cx.notify();
        self.arranging = Some(cx.spawn_in(window, async move |this, cx| {
            let (kept, graph, links) = work.await;
            let shown = this.update_in(cx, |data, window, cx| {
                data.arranging = None;
                data.kept = Some(kept);
                if std::mem::take(&mut data.is_outdated) {
                    return data.arrange(window, cx);
                }
                data.finish(graph, links, cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the connections closed before they were arranged");
            }
        }));
    }

    fn finish(&mut self, graph: ConnectionsGraph, links: Vec<Links>, cx: &mut Context<Self>) {
        let is_same = self.arranged().is_some_and(|known| *known.graph == graph);
        if !is_same {
            let graph = Rc::new(graph);
            self.progress = Progress::Ready(Arranged { graph, links });
            cx.emit(DataEvent::Arranged);
        }
        cx.notify();
    }
}

pub fn note_count(graph: &ConnectionsGraph, node: usize) -> usize {
    let neighbors = graph.neighbors(node).iter();
    neighbors
        .filter(|other| graph.nodes[**other].kind == NodeKind::Note)
        .count()
}
