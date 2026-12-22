use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use gpui::{Context, Pixels, Window, px};

use super::NoteEditor;
use crate::{
    editor::present::{Folded, Outline},
    theme::motion::{Curve, SPRING_SMOOTH},
};

const HEADING_MARGIN: Pixels = px(20.);
const FRAME: Duration = Duration::from_millis(8);

fn flip(held: &mut HashSet<usize>, before: usize) {
    if !held.remove(&before) {
        held.insert(before);
    }
}

impl NoteEditor {
    pub(super) fn refold(
        &mut self,
        change: impl FnOnce(&Outline, &mut Folded),
        cx: &mut Context<Self>,
    ) {
        let (Some(presenter), Some(view)) = (&self.presenter, &self.view) else {
            return;
        };
        presenter.change_folds(change);
        view.update(cx, |view, cx| view.refresh_presentation(cx));
    }

    pub fn toggle_section(&mut self, before: usize, cx: &mut Context<Self>) {
        self.refold(|_, folded| flip(&mut folded.headings, before), cx);
    }

    pub fn toggle_branch(&mut self, before: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.refold(|_, folded| flip(&mut folded.branches, before), cx);
        self.keep_folded_branches(window, cx);
    }

    pub fn fold_all_headings(&mut self, folded: bool, cx: &mut Context<Self>) {
        self.refold(
            |outline, held| {
                held.headings.clear();
                if folded {
                    let sections = outline.sections.iter();
                    held.headings.extend(sections.map(|section| section.before));
                }
            },
            cx,
        );
    }

    pub fn toggle_fold_at_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.caret_line(cx) else {
            return;
        };
        let Some(presenter) = &self.presenter else {
            return;
        };
        let (branch, section) = {
            let facts = presenter.facts();
            let branches = facts.outline.branches.iter();
            let sections = facts.outline.sections.iter();
            let branch = branches
                .filter(|branch| branch.line == line)
                .map(|branch| branch.before)
                .next_back()
                .filter(|_| facts.metrics.settings.collapsible_lists);
            let section = sections
                .filter(|section| section.line <= line && line < section.end)
                .map(|section| section.before)
                .next_back()
                .filter(|_| facts.metrics.settings.collapsible_headings);
            (branch, section)
        };
        match (branch, section) {
            (Some(before), _) => self.toggle_branch(before, window, cx),
            (None, Some(before)) => self.toggle_section(before, cx),
            (None, None) => {}
        }
    }

    pub fn caret_line(&self, cx: &Context<Self>) -> Option<usize> {
        let view = self.view.as_ref()?.read(cx);
        view.projection().line_at(view.head())
    }

    pub fn jump_to_heading(&mut self, before: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(presenter) = &self.presenter else {
            return;
        };
        let sections = presenter.facts().outline.sections.clone();
        let Some(target) = sections.iter().find(|section| section.before == before) else {
            return;
        };
        let line = target.line;
        self.unfold_around(line, cx);
        self.scroll_to_line(line, HEADING_MARGIN, window, cx);
    }

    pub fn unfold_around(&mut self, line: usize, cx: &mut Context<Self>) {
        self.refold(
            |outline, folded| {
                for section in &outline.sections {
                    if section.line < line && line < section.end {
                        folded.headings.remove(&section.before);
                    }
                }
                for branch in &outline.branches {
                    if branch.first <= line && line < branch.end {
                        folded.branches.remove(&branch.before);
                    }
                }
            },
            cx,
        );
    }

    pub fn scroll_to_line(
        &mut self,
        line: usize,
        margin: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.view.clone() else {
            return;
        };
        let start = view.read(cx).scroll_offset();
        let view = view.downgrade();
        let begun = Instant::now();
        self.scrolling = Some(cx.spawn_in(window, async move |_, cx| {
            loop {
                let progress = begun.elapsed().as_secs_f32() / SPRING_SMOOTH.as_secs_f32();
                let eased = Curve::Standard.sample(progress.min(1.));
                let moved = view.update(cx, |view, cx| {
                    let target = view.line_top(line) - margin;
                    view.set_scroll_offset(start + (target - start) * eased, cx);
                });
                if moved.is_err() || progress >= 1. {
                    break;
                }
                cx.background_executor().timer(FRAME).await;
            }
        }));
    }
}
