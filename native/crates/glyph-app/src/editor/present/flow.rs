use std::{ops::Range, sync::Arc};

use gpui::{Pixels, px};
use markraft_core::{
    kind::DocTypes,
    projection::{Line, Projection},
};

use super::{
    blocks::{BlockBox, BlockKind, TaskMark},
    folds::{Disclosure, Outline},
    metrics::{Metrics, leading},
    path::{Path, path_of, shared_depth},
};

const NESTED_TASK_SCALE: f32 = 0.92;
const NESTED_TASK_LEADING: f32 = 1.5;
const TASK_CHILD_GAP: Pixels = px(4.);
const CALLOUT_TITLE_GAP: Pixels = px(4.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Body,
    Quiet,
    Faded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub kind: BlockKind,
    pub index: usize,
    pub left: Pixels,
    pub right: Pixels,
    pub text_left: Pixels,
    pub size: Pixels,
    pub line_height: Pixels,
    pub top: Option<Pixels>,
    pub bottom: Option<Pixels>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowLine {
    pub levels: Vec<Level>,
    pub tint: Tint,
    pub above: Pixels,
    pub below: Pixels,
    pub inset_right: Pixels,
}

impl FlowLine {
    pub fn own(&self) -> &Level {
        self.levels.last().expect("a line has its own block")
    }

    pub fn outer_left(&self) -> Pixels {
        let mut left = self.own().left;
        for pair in self
            .levels
            .windows(2)
            .rev()
            .take_while(|pair| pair[1].index == 0)
        {
            if pair[0].kind.is_item() {
                left = pair[0].left;
            }
        }
        left
    }
}

struct Frame {
    level: Level,
    layout: BlockBox,
}

pub struct Rules<'a> {
    pub types: &'a DocTypes,
    pub metrics: &'a Metrics,
    pub outline: &'a Outline,
}

fn frames(path: &Path, next: Option<&Path>, metrics: &Metrics) -> (Vec<Frame>, Tint) {
    let shared = next.map_or(0, |next| shared_depth(path, next));
    let mut frames: Vec<Frame> = Vec::with_capacity(path.len());
    let (mut left, mut right) = (metrics.left, metrics.right);
    let (mut size, mut line_height) = (metrics.size, metrics.line_height);
    let mut tint = Tint::Body;
    for (depth, step) in path.iter().enumerate() {
        let kind = step.kind;
        let parent = frames.last().map(|frame| frame.level.kind);
        let in_task = matches!(parent, Some(BlockKind::Task(_)));
        if in_task && step.index > 0 {
            size *= NESTED_TASK_SCALE;
            line_height = leading(size, NESTED_TASK_LEADING);
            if tint == Tint::Body {
                tint = Tint::Quiet;
            }
        }
        let mut layout = kind.layout(metrics);
        if let Some(list) = parent.filter(|_| kind.is_item()) {
            layout.pad_left = kind.item_inset(list, metrics, size);
        }
        if in_task && step.index > 0 {
            layout.margin_top = TASK_CHILD_GAP;
        }
        let sibling = next.and_then(|next| next.get(depth));
        let last_child = shared < depth
            || next.is_none()
            || sibling.is_some_and(|step| step.kind == BlockKind::DetailsEnd);
        let ends = matches!(kind, BlockKind::Paragraph | BlockKind::Summary) && last_child;
        if ends || kind == BlockKind::Paragraph && in_task {
            layout.margin_bottom = px(0.);
        }
        if metrics.settings.collapsible_lists {
            let nested = kind.is_list() && depth > 0;
            let anchor = kind == BlockKind::Paragraph
                && step.index == 0
                && parent.is_some_and(BlockKind::is_item)
                && shared == depth
                && sibling.is_some_and(|step| step.kind.is_list());
            if nested || anchor {
                layout.margin_bottom = px(0.);
            }
        }
        tint = match kind {
            BlockKind::Quote => Tint::Quiet,
            BlockKind::Callout(_) => Tint::Body,
            BlockKind::Details => Tint::Quiet,
            BlockKind::Summary | BlockKind::WholeDetails => Tint::Body,
            BlockKind::Task(TaskMark::Done | TaskMark::Cancelled) => Tint::Faded,
            _ => tint,
        };
        if let BlockKind::Callout(_) = kind {
            layout.pad_top += line_height + CALLOUT_TITLE_GAP;
        }
        let level = Level {
            kind,
            index: step.index,
            left,
            right,
            text_left: left + layout.pad_left,
            size,
            line_height,
            top: None,
            bottom: None,
        };
        left += layout.pad_left;
        right += layout.pad_right;
        frames.push(Frame { level, layout });
    }
    (frames, tint)
}

fn opening_margins(
    frames: &mut [Frame],
    shared: usize,
    previous: Option<&Path>,
    metrics: &Metrics,
) {
    let Some(frame) = frames.get_mut(shared) else {
        return;
    };
    match previous.and_then(|path| path.get(shared)) {
        Some(sibling) => {
            if let Some(margin) = frame.level.kind.margin_after(sibling.kind, metrics) {
                frame.layout.margin_top = margin;
            }
        }
        None if shared == 0 => frame.layout.margin_top = px(0.),
        None => {}
    }
}

fn margin_before(line: &Path, next: &Path, shared: usize, metrics: &Metrics) -> Pixels {
    let (mut frames, _) = frames(next, None, metrics);
    opening_margins(&mut frames, shared, Some(line), metrics);
    let mut margin = px(0.);
    for frame in &frames[shared.min(frames.len())..] {
        margin = margin.max(frame.layout.margin_top);
        if frame.layout.isolates {
            break;
        }
    }
    margin
}

pub fn flow_line(
    previous: Option<&Path>,
    line: &Path,
    next: Option<&Path>,
    metrics: &Metrics,
) -> FlowLine {
    let (mut frames, tint) = frames(line, next, metrics);
    let mut above = px(0.);
    let shared = previous.map_or(0, |previous| shared_depth(previous, line));
    opening_margins(&mut frames, shared, previous, metrics);
    let mut margin = px(0.);
    let mut inside = previous.is_none();
    for frame in &mut frames[shared..] {
        margin = margin.max(frame.layout.margin_top);
        if frame.layout.isolates {
            if inside {
                above += margin;
            }
            inside = true;
            margin = px(0.);
            frame.level.top = Some(above);
            above += frame.layout.pad_top;
        }
    }
    if inside {
        above += margin;
    }
    let kept = next.map_or(0, |next| shared_depth(line, next));
    let mut below = px(0.);
    let mut margin = px(0.);
    for frame in frames[kept..].iter_mut().rev() {
        if frame.layout.isolates {
            below += margin + frame.layout.pad_bottom;
            margin = px(0.);
            frame.level.bottom = Some(below);
        }
        margin = margin.max(frame.layout.margin_bottom);
    }
    if let Some(next) = next {
        below += margin.max(margin_before(line, next, kept, metrics));
    }
    FlowLine {
        above,
        below,
        tint,
        inset_right: frames
            .last()
            .map_or(px(0.), |frame| frame.level.right + frame.layout.pad_right),
        levels: frames.into_iter().map(|frame| frame.level).collect(),
    }
}

#[derive(Default)]
pub struct Flow {
    projection: Option<Arc<Projection>>,
    lines: Vec<FlowLine>,
    hidden: Vec<bool>,
    disclosures: Vec<Disclosure>,
}

#[derive(Clone, Copy)]
struct Edited {
    from: usize,
    old_to: usize,
    new_to: usize,
}

impl Edited {
    fn between(held: &Projection, projection: &Projection) -> Self {
        let (old, new) = (held.lines(), projection.lines());
        let same = |(a, b): &(&Line, &Line)| a.same_but_counted(b);
        let from = old.iter().zip(new).take_while(same).count();
        let room = old.len().min(new.len()) - from;
        let tail = old.iter().rev().zip(new.iter().rev());
        let kept = tail.take(room).take_while(same).count();
        Self {
            from,
            old_to: old.len() - kept,
            new_to: new.len() - kept,
        }
    }

    fn moved(self, line: usize) -> Option<usize> {
        if line < self.from {
            Some(line)
        } else if line >= self.old_to {
            Some(line - self.old_to + self.new_to)
        } else {
            None
        }
    }

    fn keeps_hidden(self, old: &[bool], new: &[bool]) -> bool {
        old.get(..self.from) == new.get(..self.from)
            && old.get(self.old_to..) == new.get(self.new_to..)
    }

    fn keeps_disclosures(self, old: &[Disclosure], new: &[Disclosure]) -> bool {
        old.len() == new.len()
            && old.iter().zip(new).all(|(old, new)| {
                old.details == new.details
                    && self.moved(old.line) == Some(new.line)
                    && self.moved(old.close) == Some(new.close)
            })
    }
}

impl Flow {
    pub fn get(&self, index: usize) -> Option<&FlowLine> {
        self.lines.get(index)
    }

    pub fn is_hidden(&self, index: usize) -> bool {
        self.hidden.get(index).copied().unwrap_or(false)
    }

    pub fn reset(&mut self) {
        self.projection = None;
    }

    pub fn update(&mut self, projection: &Arc<Projection>, rules: &Rules<'_>, hidden: Vec<bool>) {
        let held = self.projection.replace(projection.clone());
        let unchanged = held
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, projection));
        if unchanged && hidden == self.hidden {
            return;
        }
        let edited = held
            .map(|held| Edited::between(&held, projection))
            .filter(|edited| {
                edited.keeps_hidden(&self.hidden, &hidden)
                    && edited.keeps_disclosures(&self.disclosures, &rules.outline.disclosures)
            });
        self.hidden = hidden;
        self.disclosures.clone_from(&rules.outline.disclosures);
        match edited {
            Some(edited) => self.splice(edited, projection, rules),
            None => self.lines = self.fresh(0..projection.line_count(), projection, rules),
        }
    }

    fn splice(&mut self, edited: Edited, projection: &Projection, rules: &Rules<'_>) {
        let count = projection.line_count();
        let from = (0..edited.from).rev().find(|line| !self.is_hidden(*line));
        let from = from.unwrap_or(0);
        let to = (edited.new_to..count).find(|line| !self.is_hidden(*line));
        let to = to.map_or(count, |line| line + 1);
        let old_to = to - edited.new_to + edited.old_to;
        let fresh = self.fresh(from..to, projection, rules);
        self.lines.splice(from..old_to, fresh);
    }

    fn fresh(
        &self,
        range: Range<usize>,
        projection: &Projection,
        rules: &Rules<'_>,
    ) -> Vec<FlowLine> {
        let path = |index: usize| path_of(projection, index, rules.types, rules.outline);
        let shown = |index: &usize| !self.is_hidden(*index);
        let mut previous = (0..range.start).rev().find(shown).and_then(path);
        let mut upcoming = (range.start..projection.line_count())
            .filter(shown)
            .filter_map(|index| path(index).map(|path| (index, path)))
            .peekable();
        range
            .filter_map(|index| {
                let Some((_, line)) = upcoming.next_if(|(next, _)| *next == index) else {
                    return path(index).map(|path| flow_line(None, &path, None, rules.metrics));
                };
                let next = upcoming.peek().map(|(_, path)| path);
                let flow = flow_line(previous.as_ref(), &line, next, rules.metrics);
                previous = Some(line);
                Some(flow)
            })
            .collect()
    }
}
