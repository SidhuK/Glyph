use std::{
    cell::{Cell, Ref, RefCell},
    collections::HashSet,
    ops::Range,
    rc::Rc,
    sync::Arc,
};

use gpui::{App, Bounds, Entity, Hsla, PaintQuad, Pixels, Window, px};
use markraft_core::{
    Node,
    projection::{Line, Projection},
};
use markraft_gpui::{Chip, EditorView, LineLook, PlacedLine, Presenter, Scene, Span, Widget};
use markraft_syntax::Tone;

use super::{
    blocks::BlockKind,
    boxes::{block_boxes, bullets, rules},
    flow::{Flow, FlowLine, Rules},
    folds::{Folded, Outline},
    grids::{embed_panel, tables},
    html::HtmlBlock,
    inline::{InlineRules, LineText},
    lines::{LineRules, replaces},
    look::code_color,
    metrics::Metrics,
};
use crate::{
    editor::{EditorMode, text::markdown},
    theme::Theme,
};

pub trait WidgetSource {
    fn replaced_height(&self, facts: &Facts, index: usize) -> Option<Pixels>;

    fn widgets(
        &self,
        facts: &Facts,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        editor: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Widget>;
}

pub struct Facts {
    pub theme: Theme,
    pub metrics: Metrics,
    pub flow: Flow,
    pub outline: Outline,
    pub folded: Folded,
    pub selection: Range<usize>,
    pub projection: Option<Arc<Projection>>,
    unresolved: HashSet<String>,
}

impl Facts {
    pub fn flow(&self, index: usize) -> Option<&FlowLine> {
        self.flow.get(index)
    }

    pub fn line(&self, index: usize) -> Option<&Line> {
        self.projection.as_ref()?.line(index)
    }

    pub fn line_text(&self, index: usize) -> &str {
        let projection = self.projection.as_ref();
        projection
            .and_then(|projection| projection.line_text(index))
            .unwrap_or_default()
    }

    pub fn touches(&self, from: usize, to: usize) -> bool {
        self.selection.start <= to && self.selection.end >= from
    }

    pub fn touches_line(&self, index: usize) -> bool {
        self.line(index)
            .is_some_and(|line| self.touches(line.from(), line.to()))
    }

    pub fn is_editing(&self) -> bool {
        self.metrics.mode != EditorMode::Preview
    }

    fn refold(&mut self) {
        let Some(projection) = self.projection.clone() else {
            return;
        };
        let mut folded = self.folded.clone();
        if !self.metrics.settings.collapsible_headings {
            folded.headings.clear();
        }
        if !self.metrics.settings.collapsible_lists {
            folded.branches.clear();
        }
        let hidden = self.outline.hidden(projection.line_count(), &folded);
        let rules = Rules {
            types: markdown::types(),
            metrics: &self.metrics,
            outline: &self.outline,
        };
        self.flow.update(&projection, &rules, hidden);
    }
}

pub struct GlyphPresenter {
    facts: RefCell<Facts>,
    revision: Cell<u64>,
    widgets: RefCell<Option<Rc<dyn WidgetSource>>>,
}

impl GlyphPresenter {
    pub fn new(theme: Theme, metrics: Metrics) -> Self {
        Self {
            facts: RefCell::new(Facts {
                theme,
                metrics,
                flow: Flow::default(),
                outline: Outline::default(),
                folded: Folded::default(),
                selection: usize::MAX..usize::MAX,
                projection: None,
                unresolved: HashSet::new(),
            }),
            revision: Cell::new(1),
            widgets: RefCell::new(None),
        }
    }

    pub fn facts(&self) -> Ref<'_, Facts> {
        self.facts.borrow()
    }

    pub fn set_widgets(&self, source: Rc<dyn WidgetSource>) {
        self.widgets.replace(Some(source));
    }

    pub fn touch(&self) {
        self.revision.set(self.revision.get() + 1);
    }

    pub fn set_look(&self, theme: Theme, metrics: Metrics) {
        let mut facts = self.facts.borrow_mut();
        facts.theme = theme;
        if facts.metrics != metrics {
            facts.metrics = metrics;
            facts.flow.reset();
            facts.refold();
        }
        self.touch();
    }

    pub fn set_unresolved(&self, targets: HashSet<String>) -> bool {
        let mut facts = self.facts.borrow_mut();
        if facts.unresolved == targets {
            return false;
        }
        facts.unresolved = targets;
        self.touch();
        true
    }

    pub fn change_folds(&self, change: impl FnOnce(&Outline, &mut Folded)) {
        let mut facts = self.facts.borrow_mut();
        let facts = &mut *facts;
        change(&facts.outline, &mut facts.folded);
        facts.refold();
        self.touch();
    }
}

fn mode_quads(facts: &Facts, lines: &[PlacedLine], column: Bounds<Pixels>) -> Vec<PaintQuad> {
    let theme = &facts.theme;
    let mut quads = block_boxes(lines, column, &facts.flow, theme);
    let caret = (facts.is_editing() && facts.selection.start == facts.selection.end)
        .then_some(facts.selection.start);
    quads.extend(tables(lines, caret, theme));
    quads.extend(bullets(lines, column, &facts.flow, theme));
    quads.extend(rules(lines, column, &facts.flow, theme));
    for line in lines {
        let Some(flow) = facts.flow(line.index) else {
            continue;
        };
        if flow.own().kind == BlockKind::Toc && !facts.touches_line(line.index) {
            let mut bounds = column;
            bounds.origin.x += flow.own().left;
            bounds.origin.y = line.text.top();
            bounds.size.width -= flow.own().left + flow.own().right;
            bounds.size.height = line.text.size.height;
            quads.push(embed_panel(bounds, theme));
        }
    }
    quads
}

impl Presenter for GlyphPresenter {
    fn revision(&self) -> u64 {
        self.revision.get()
    }

    fn sync(&self, scene: &Scene<'_>) {
        let mut facts = self.facts.borrow_mut();
        let facts = &mut *facts;
        facts.selection = scene.selection.clone();
        let held = facts.projection.as_ref();
        if held.is_some_and(|held| Arc::ptr_eq(held, scene.projection)) {
            return;
        }
        let held = facts.projection.replace(scene.projection.clone());
        facts.outline = Outline::of(scene.projection, scene.types);
        if let Some(held) = held {
            facts.folded.follow(&held, scene.projection, &facts.outline);
        }
        facts.refold();
    }

    fn line(&self, index: usize) -> LineLook {
        let facts = self.facts.borrow();
        if facts.flow.is_hidden(index) {
            return LineLook {
                hidden: true,
                ..LineLook::default()
            };
        }
        let (Some(flow), Some(projection)) = (facts.flow(index), &facts.projection) else {
            return LineLook::default();
        };
        let rules = LineRules {
            theme: &facts.theme,
            metrics: &facts.metrics,
            types: markdown::types(),
            projection,
        };
        let replaced = match flow.own().kind {
            BlockKind::Rule => Some(px(1.)),
            _ if facts.touches_line(index) => None,
            _ => match facts.outline.html.get(&index) {
                Some(HtmlBlock::DetailsClose) => Some(px(0.)),
                Some(HtmlBlock::DetailsOpen(_)) => Some(flow.own().line_height),
                Some(block) if replaces(block) => self.replaced(&facts, index),
                Some(_) => None,
                None => self.replaced(&facts, index),
            },
        };
        rules.look(index, flow, replaced)
    }

    fn spans(&self, index: usize, line: &Line, text: &str) -> Vec<Span> {
        let facts = self.facts.borrow();
        let Some(flow) = facts.flow(index) else {
            return Vec::new();
        };
        let own = flow.own();
        if matches!(own.kind, BlockKind::Code | BlockKind::Html) || own.kind.is_markup() {
            return Vec::new();
        }
        let size = match own.kind {
            BlockKind::Heading(level) => facts.metrics.headings[level].size,
            _ => own.size,
        };
        let rules = InlineRules {
            theme: &facts.theme,
            types: markdown::types(),
            people: facts.metrics.settings.people_mentions,
        };
        rules.spans(&LineText { line, text, size }, |from, to| {
            facts.touches(line.from() + from, line.from() + to)
        })
    }

    fn atom(&self, node: &Node) -> Option<Chip> {
        let facts = self.facts.borrow();
        let rules = InlineRules {
            theme: &facts.theme,
            types: markdown::types(),
            people: false,
        };
        rules.atom(node, facts.metrics.size, |target| {
            !facts.unresolved.contains(target)
        })
    }

    fn code_color(&self, tone: Tone) -> Option<Hsla> {
        Some(code_color(tone, &self.facts.borrow().theme))
    }

    fn underlay(
        &self,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        _: &mut Window,
    ) -> Vec<PaintQuad> {
        mode_quads(&self.facts.borrow(), lines, column)
    }

    fn widgets(
        &self,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        editor: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Widget> {
        let source = self.widgets.borrow().clone();
        source.map_or_else(Vec::new, |source| {
            source.widgets(&self.facts.borrow(), lines, column, editor, window, cx)
        })
    }
}

impl GlyphPresenter {
    fn replaced(&self, facts: &Facts, index: usize) -> Option<Pixels> {
        self.widgets
            .borrow()
            .as_ref()?
            .replaced_height(facts, index)
    }
}
