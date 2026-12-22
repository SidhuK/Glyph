use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use markraft_core::{
    Node,
    projection::{Line, Projection, RunContent},
};

use super::{
    blocks::kind_of,
    flow::{Flow, FlowLine, Rules},
    focus::faded,
    folds::{Folded, Outline},
    html::{Details, HtmlBlock},
    inline::link_name,
    metrics::Metrics,
    path::embed_of,
};
use crate::{
    editor::{EditorMode, previews::PreviewKind, space::Embed, text::markdown},
    theme::Theme,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub before: usize,
    pub line: usize,
    pub level: usize,
    pub title: String,
}

pub fn code_language(line: &Line) -> Option<&str> {
    markdown::types().code_language(line)
}

fn atom_text(node: &Node) -> String {
    let text = |name: &str| {
        node.attrs()
            .get(name)
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    };
    text("alias")
        .or_else(|| text("target").map(|target| link_name(&target)))
        .or_else(|| text("alt"))
        .or_else(|| text("code").map(|code| format!(":{code}:")))
        .unwrap_or_default()
}

pub struct Facts {
    pub theme: Theme,
    pub metrics: Metrics,
    pub flow: Flow,
    pub outline: Outline,
    pub folded: Folded,
    pub selection: Range<usize>,
    pub projection: Option<Arc<Projection>>,
    pub(super) headings: OnceCell<Arc<[Heading]>>,
    pub(super) lit: Vec<Range<usize>>,
    pub(super) unresolved: HashSet<String>,
    pub embeds: HashMap<String, Embed>,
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

    pub(super) fn fades(&self, line: &Line, length: usize) -> Vec<Range<usize>> {
        faded(&self.lit, line.from(), length)
    }

    pub fn touches(&self, from: usize, to: usize) -> bool {
        self.selection.start <= to && self.selection.end >= from
    }

    pub fn touches_line(&self, index: usize) -> bool {
        self.line(index)
            .is_some_and(|line| self.touches(line.from(), line.to()))
    }

    pub fn preview(&self, index: usize) -> Option<PreviewKind> {
        let line = self.line(index)?;
        let kind = PreviewKind::of(code_language(line)?)?;
        let shown = if self.is_editing() {
            line.from().checked_sub(1).is_some_and(|before| {
                self.folded.previewed.contains(&before) && !self.touches_line(index)
            })
        } else {
            self.metrics.previews
        };
        shown.then_some(kind)
    }

    pub fn details(&self, index: usize) -> Option<&Details> {
        match self.outline.html.get(&index)? {
            HtmlBlock::DetailsOpen(details) | HtmlBlock::DetailsWhole(details) => Some(details),
            _ => None,
        }
    }

    pub fn embed_target(&self, index: usize) -> Option<String> {
        embed_of(self.line(index)?, markdown::types())
    }

    pub fn visible_text(&self, index: usize) -> String {
        let (Some(line), Some(syntax)) = (self.line(index), markdown::types().syntax) else {
            return String::new();
        };
        let text = self.line_text(index);
        let mut letters = text.chars();
        let mut shown = String::with_capacity(text.len());
        for run in line.runs() {
            let piece = letters.by_ref().take(run.char_to - run.char_from);
            if run.marks.iter().any(|mark| mark.ty == syntax) {
                piece.for_each(drop);
                continue;
            }
            match &run.content {
                RunContent::Text(_) => shown.extend(piece),
                RunContent::Atom(node) => {
                    piece.for_each(drop);
                    shown.push_str(&atom_text(node));
                }
            }
        }
        shown.trim().to_owned()
    }

    pub fn headings(&self) -> Arc<[Heading]> {
        let headings = self.headings.get_or_init(|| self.read_headings());
        headings.clone()
    }

    fn read_headings(&self) -> Arc<[Heading]> {
        let sections = self.outline.sections.iter();
        sections
            .map(|section| Heading {
                before: section.before,
                line: section.line,
                level: section.level,
                title: self.visible_text(section.line),
            })
            .filter(|heading| !heading.title.is_empty())
            .collect()
    }

    pub fn item_before(&self, index: usize) -> Option<usize> {
        let line = self.line(index)?;
        let types = markdown::types();
        let depth = line
            .ancestors()
            .iter()
            .rposition(|ancestor| kind_of(types, ancestor).is_item())?;
        Some(line.ancestor_before(depth))
    }

    pub fn is_editing(&self) -> bool {
        self.metrics.mode != EditorMode::Preview
    }

    pub(super) fn refold(&mut self) {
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
