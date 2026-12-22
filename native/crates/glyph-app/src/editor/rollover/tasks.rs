use std::sync::LazyLock;

use markraft_core::{Node, NodeTypeId, kind::DocTypes};
use regex::Regex;

use crate::editor::text::markdown;

static MOVED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bMoved to[*_]*\s*\[\[\d{4}-\d{2}-\d{2}\]\]").expect("the pattern is valid")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskPlace {
    pub before: usize,
    pub index: usize,
    pub total: usize,
}

fn is_open(task: &Node) -> bool {
    let status = task.attrs().get("status").and_then(|value| value.as_str());
    status != Some("-") && !DocTypes::task_checked(task.attrs())
}

fn was_moved(task: &Node) -> bool {
    let Some(line) = task.first_child() else {
        return false;
    };
    let mut text = String::new();
    line.descendants(&mut |node, _, _, _| {
        match node.text() {
            Some(piece) => text.push_str(piece),
            None => {
                let target = node.attrs().get("target");
                if let Some(target) = target.and_then(|value| value.as_str()) {
                    text.push_str(&format!("[[{target}]]"));
                }
            }
        }
        true
    });
    MOVED.is_match(&text)
}

fn waits(task: &Node, kind: NodeTypeId) -> bool {
    let mut open = is_open(task);
    task.descendants(&mut |node, _, _, _| {
        open |= node.type_id() == kind && is_open(node);
        !open
    });
    open && !was_moved(task)
}

pub fn task_at(doc: &Node, caret: usize) -> Option<TaskPlace> {
    let types = markdown::types();
    let task_item = types.task_item?;
    let mut waiting = Vec::new();
    let mut held = None;
    doc.descendants(&mut |node, before, _, _| {
        if Some(node.type_id()) == types.blockquote {
            return false;
        }
        if node.type_id() != task_item {
            return true;
        }
        if waits(node, task_item) {
            if (before..before + node.node_size()).contains(&caret) {
                held = Some(waiting.len());
            }
            waiting.push(before);
        }
        false
    });
    let index = held?;
    Some(TaskPlace {
        before: waiting[index],
        index,
        total: waiting.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::{TaskPlace, task_at};
    use crate::editor::edits::testing::state;

    fn at(text: &str) -> Option<(usize, usize)> {
        let state = state(text);
        let TaskPlace { index, total, .. } =
            task_at(state.doc(), state.selection().head(state.doc()))?;
        Some((index, total))
    }

    #[test]
    fn counts_the_tasks_that_can_move() {
        let tasks = "- [x] done\n- [ ] one\n- [ ] two@\n  - [ ] inner\n";
        assert_eq!(at(tasks), Some((1, 2)));
        assert_eq!(at("- [x] a\n  - [ ] inner@\n"), Some((0, 1)));
        assert_eq!(at("- [x] done@\n- [ ] one\n"), None);
    }

    #[test]
    fn leaves_out_moved_and_quoted_tasks() {
        assert_eq!(at("- [ ] a@ ***Moved to*** [[2026-05-01]]\n"), None);
        assert_eq!(at("> - [ ] quoted\n\n- [ ] b@\n"), Some((0, 1)));
    }
}
