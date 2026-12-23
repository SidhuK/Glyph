use std::time::{Duration, Instant};

use gpui::Context;
use markraft_core::{Node, kind::DocTypes};

use super::NoteEditor;
use crate::editor::text::markdown;

const UNFOLDS: Duration = Duration::from_millis(600);
const BLOOMS: Duration = Duration::from_millis(720);
const DIVIDER: &str = "***";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    Unfolds,
    Blooms,
}

#[derive(Clone, Copy, Debug)]
pub struct FreshBlock {
    pub before: usize,
    pub arrival: Arrival,
    since: Instant,
}

impl FreshBlock {
    pub fn elapsed(&self) -> Option<Duration> {
        let whole = match self.arrival {
            Arrival::Unfolds => UNFOLDS,
            Arrival::Blooms => BLOOMS,
        };
        let elapsed = self.since.elapsed();
        (elapsed < whole).then_some(elapsed)
    }
}

impl NoteEditor {
    pub(super) fn follow_new_blocks(&mut self, doc: &Node, caret: usize, cx: &Context<Self>) {
        let Some(old) = self.seen.replace(doc.clone()) else {
            return;
        };
        if cx.reduce_motion() {
            return;
        }
        if let Some((before, arrival)) = arrived(&old, doc, caret) {
            self.fresh = Some(FreshBlock {
                before,
                arrival,
                since: Instant::now(),
            });
        }
    }
}

fn arrived(old: &Node, new: &Node, caret: usize) -> Option<(usize, Arrival)> {
    let same = |pair: &(&Node, &Node)| pair.0.ptr_eq(pair.1);
    let shorter = old.child_count().min(new.child_count());
    let head = old.children().zip(new.children()).take_while(same).count();
    let tail = old.children().rev().zip(new.children().rev());
    let tail = tail.take_while(same).count().min(shorter - head);
    let replaces_all = head + tail == 0 && old.child_count() > 2;
    if replaces_all {
        return None;
    }
    let changed = |node: &Node| head..node.child_count() - tail;
    let old_blocks = &old.content().as_slice()[changed(old)];
    let new_blocks = &new.content().as_slice()[changed(new)];
    let mut before = new.children().take(head).map(Node::node_size).sum();
    for block in new_blocks {
        let after = before + block.node_size();
        if caret >= before && caret <= after + 1 {
            return arrival_of(block, old_blocks).map(|arrival| (before, arrival));
        }
        before = after;
    }
    None
}

fn arrival_of(block: &Node, old_blocks: &[Node]) -> Option<Arrival> {
    if is_divider(block) {
        return (!old_blocks.iter().any(is_divider)).then_some(Arrival::Blooms);
    }
    let was_there = old_blocks.iter().any(is_structural);
    (is_structural(block) && !was_there).then_some(Arrival::Unfolds)
}

fn is_divider(block: &Node) -> bool {
    let is_text = |node: &Node| node.text() == Some(DIVIDER);
    block.child_count() == 1 && block.first_child().is_some_and(is_text)
}

fn is_structural(block: &Node) -> bool {
    let types: &DocTypes = markdown::types();
    let ty = Some(block.type_id());
    let is_callout = || {
        let callout = block.attrs().get("callout");
        callout.is_some_and(|kind| kind.as_str().is_some_and(|kind| !kind.is_empty()))
    };
    ty == types.table || ty == types.code_block || (ty == types.blockquote && is_callout())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrival(old: &str, new: &str, caret: usize) -> Option<(usize, Arrival)> {
        let (old, new) = (markdown::parse(old).unwrap(), markdown::parse(new).unwrap());
        arrived(&old, &new, caret)
    }

    #[test]
    fn only_a_block_that_was_not_there_arrives() {
        let table = "| a | b |\n| - | - |\n| c | d |";
        let unfolds = Some((0, Arrival::Unfolds));
        assert_eq!(arrival("", table, 3), unfolds);
        assert_eq!(arrival("", "```\n\n```", 1), unfolds);
        assert_eq!(arrival("", "> [!note]\n> Hello", 3), unfolds);
        assert_eq!(arrival("", "Hello", 1), None);
        assert_eq!(arrival("```\none\n```", "```\ntwo\n```", 2), None);
        assert_eq!(arrival("a\n\nb\n\nc", table, 3), None);
    }

    #[test]
    fn a_block_away_from_the_caret_does_not_move() {
        assert_eq!(arrival("", "```\none\n```\n\nafter", 11), None);
    }
}
