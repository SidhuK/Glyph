use std::{
    cell::{Cell, OnceCell, Ref, RefCell},
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash as _, Hasher as _},
    ops::Range,
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use gpui::{App, Bounds, Entity, Hsla, PaintQuad, Pixels, Window, px};
use markraft_core::{Node, projection::Line};
use markraft_gpui::{
    Chip, EditorView, LineLook, PlacedLine, Presenter, Scene, Span, SpanLook, Widget,
};
use markraft_syntax::Tone;

use super::{
    blocks::BlockKind,
    boxes::{block_boxes, bullets, rules},
    facts::Facts,
    flow::Flow,
    focus::{FADED, Writing},
    folds::{Folded, Outline},
    grids::{embed_panel, tables},
    html::HtmlBlock,
    ink::Ink,
    inline::{InlineRules, LineText},
    lines::{LineRules, replaces, task_ink},
    look::code_color,
    metrics::Metrics,
};
use crate::{
    editor::{EditorMode, space::Embed, text::markdown},
    theme::Theme,
};

const NOWHERE: Range<usize> = usize::MAX..usize::MAX;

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

pub struct GlyphPresenter {
    facts: RefCell<Facts>,
    revision: Cell<u64>,
    widgets: RefCell<Option<Rc<dyn WidgetSource>>>,
    inks: RefCell<Vec<Ink>>,
    ink_step: Cell<u64>,
    was_entered: Cell<bool>,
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
                selection: NOWHERE,
                projection: None,
                headings: OnceCell::new(),
                lit: Vec::new(),
                unresolved: HashSet::new(),
                embeds: HashMap::new(),
            }),
            revision: Cell::new(1),
            widgets: RefCell::new(None),
            inks: RefCell::default(),
            ink_step: Cell::new(0),
            was_entered: Cell::new(false),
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

    pub fn enter(&self) -> bool {
        !self.was_entered.replace(true)
    }

    pub fn begin_ink(&self, before: usize, closes: bool, now: Instant) -> bool {
        let mut inks = self.inks.borrow_mut();
        let was_dry = inks.is_empty();
        inks.retain(|ink| ink.before != before);
        inks.push(Ink::new(before, closes, now));
        was_dry
    }

    pub fn step_inks(&self, now: Instant) -> bool {
        let mut inks = self.inks.borrow_mut();
        inks.iter_mut().for_each(|ink| ink.step(now));
        inks.retain(|ink| !ink.is_dry());
        self.ink_step.set(self.ink_step.get() + 1);
        !inks.is_empty()
    }

    fn ink_of(&self, facts: &Facts, index: usize) -> Option<Ink> {
        let inks = self.inks.borrow();
        if inks.is_empty() {
            return None;
        }
        let before = facts.item_before(index)?;
        inks.iter().find(|ink| ink.before == before).copied()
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

    pub fn is_unresolved(&self, target: &str) -> bool {
        self.facts.borrow().unresolved.contains(target)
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

    pub fn set_embeds(&self, embeds: HashMap<String, Embed>) -> bool {
        let mut facts = self.facts.borrow_mut();
        if facts.embeds == embeds {
            return false;
        }
        facts.embeds = embeds;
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

fn fade_span(look: &mut SpanLook) {
    let fade = |color: &mut Hsla| *color = color.opacity(FADED);
    match look {
        SpanLook::Chip(chip) => {
            chip.color.iter_mut().for_each(fade);
            chip.background.iter_mut().for_each(fade);
            chip.border.iter_mut().for_each(fade);
            chip.lead.iter_mut().for_each(|(_, color, _)| fade(color));
        }
        SpanLook::Text { fill, .. } => {
            if let Some(fill) = fill {
                fade(&mut fill.color);
                fill.edge.iter_mut().for_each(fade);
            }
        }
        SpanLook::Hidden => {}
    }
}

fn mode_quads(facts: &Facts, lines: &[PlacedLine], column: Bounds<Pixels>) -> Vec<PaintQuad> {
    let theme = &facts.theme;
    let mut quads = block_boxes(lines, column, facts);
    quads.extend(tables(lines, theme));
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

    fn emphasis(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.facts.borrow().lit.hash(&mut hasher);
        self.ink_step.get().hash(&mut hasher);
        hasher.finish()
    }

    fn sync(&self, scene: &Scene<'_>) {
        let mut facts = self.facts.borrow_mut();
        let facts = &mut *facts;
        facts.selection = if self.was_entered.get() {
            scene.selection.clone()
        } else {
            NOWHERE
        };
        facts.lit = if facts.metrics.mode == EditorMode::Edit {
            let writing = Writing {
                doc: scene.doc,
                projection: scene.projection,
                types: scene.types,
                mode: facts.metrics.settings.focus,
            };
            writing.active(&scene.selection)
        } else {
            Vec::new()
        };
        let held = facts.projection.as_ref();
        if held.is_some_and(|held| Arc::ptr_eq(held, scene.projection)) {
            return;
        }
        let held = facts.projection.replace(scene.projection.clone());
        facts.headings = OnceCell::new();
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
            bare: facts.preview(index).is_some(),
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
        let line = projection.line(index).filter(|_| !facts.lit.is_empty());
        let fades = line.map(|line| facts.fades(line, facts.line_text(index).chars().count()));
        let mut look = LineLook {
            faded: fades
                .into_iter()
                .flatten()
                .map(|range| (range, FADED))
                .collect(),
            ..rules.look(index, flow, replaced)
        };
        if let Some(ink) = self.ink_of(&facts, index) {
            ink.tint(&mut look, task_ink(&facts.theme));
        }
        look
    }

    fn spans(&self, index: usize, line: &Line, text: &str) -> Vec<Span> {
        let facts = self.facts.borrow();
        let Some(flow) = facts.flow(index) else {
            return Vec::new();
        };
        let own = flow.own();
        if own.kind.is_verbatim() {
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
        let mut spans = rules.spans(&LineText { line, text, size }, |from, to| {
            facts.touches(line.from() + from, line.from() + to)
        });
        if !facts.lit.is_empty() {
            let fades = facts.fades(line, text.chars().count());
            for span in &mut spans {
                if fades.iter().any(|range| range.contains(&span.range.start)) {
                    fade_span(&mut span.look);
                }
            }
        }
        match self.ink_of(&facts, index) {
            Some(ink) => ink.draw(spans, text.chars().count(), task_ink(&facts.theme).strike),
            None => spans,
        }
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
