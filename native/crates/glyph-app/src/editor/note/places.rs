use std::sync::LazyLock;

use glyph_core::{
    note_text::headings::{heading_for_anchor, note_headings},
    notes::frontmatter::split_frontmatter,
};
use gpui::{Context, Window};
use markraft_core::{Selection, TransactionSpec, projection::Projection};
use regex::Regex;

use super::NoteEditor;
use crate::editor::text::markdown;

static TASK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[ \t]*(?:([-*+])|\d{1,9}[.)])[ \t]\[[^\]\n]\](?:[ \t]|$)"));
static FENCE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[ \t]*(```|~~~)"));

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("the pattern is valid")
}

#[derive(Debug, Default, PartialEq, Eq)]
struct TaskLines {
    any: Option<usize>,
    bullet: Option<usize>,
    any_total: usize,
    bullet_total: usize,
}

impl TaskLines {
    fn of(text: &str, byte: usize) -> Self {
        let mut found = Self::default();
        let mut fenced = false;
        let mut start = text.len() - split_frontmatter(text).1.len();
        for line in text[start..].split_inclusive('\n') {
            let here = start..start + line.len();
            start = here.end;
            if FENCE.is_match(line) {
                fenced = !fenced;
                continue;
            }
            let task = TASK.captures(line.trim_end()).filter(|_| !fenced);
            let Some(task) = task else {
                continue;
            };
            if here.contains(&byte) {
                found.any = Some(found.any_total);
                found.bullet = task.get(1).map(|_| found.bullet_total);
            }
            found.any_total += 1;
            found.bullet_total += usize::from(task.get(1).is_some());
        }
        found
    }

    fn ordinal(&self, shown: usize) -> Option<usize> {
        if shown == self.any_total {
            self.any
        } else {
            self.bullet
        }
    }
}

fn position_of(projection: &Projection, byte: usize) -> Option<usize> {
    let text = projection.plain_text();
    let line = projection
        .lines()
        .iter()
        .find(|line| byte <= line.byte_range().end)?;
    let start = line.byte_range().start;
    Some(line.from() + text.get(start..byte)?.chars().count())
}

impl NoteEditor {
    pub(super) fn select_raw_heading(
        &mut self,
        anchor: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.view else {
            return;
        };
        let projection = view.read(cx).projection();
        let text = projection.plain_text();
        let body = split_frontmatter(text).1;
        let headings = note_headings(body);
        let Some(heading) = heading_for_anchor(&headings, anchor) else {
            return;
        };
        let byte = text.len() - body.len() + heading.offset;
        if let Some(position) = position_of(&projection, byte) {
            self.put_caret(position, window, cx);
        }
    }

    fn put_caret(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = &self.view else {
            return;
        };
        view.update(cx, |view, cx| {
            let caret = TransactionSpec::new().selection(Selection::cursor(position));
            view.dispatch([caret], cx);
        });
        self.scroll_to_position(position, window, cx);
        self.focus_text(window, cx);
    }

    pub fn caret_to_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = &self.view else {
            return;
        };
        let end = {
            let state = view.read(cx).state();
            Selection::at_end(state.schema(), state.doc()).head(state.doc())
        };
        self.put_caret(end, window, cx);
    }

    pub fn go_to_task(&mut self, byte: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        if self.mode.is_raw() {
            let position = position_of(&view.read(cx).projection(), byte);
            if let Some(position) = position {
                self.put_caret(position, window, cx);
            }
            return;
        }
        let Ok(text) = self.session.read(cx).text() else {
            return;
        };
        let task_item = markdown::types().task_item;
        let mut places = Vec::new();
        view.read(cx).doc().descendants(&mut |node, before, _, _| {
            if Some(node.type_id()) == task_item {
                places.push(before);
            }
            true
        });
        let ordinal = TaskLines::of(&text, byte).ordinal(places.len());
        if let Some(before) = ordinal.and_then(|ordinal| places.get(ordinal)) {
            self.put_caret(before + 2, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TaskLines;

    #[test]
    fn a_task_is_counted_outside_code_and_front_matter() {
        let text = "---\na: |\n  - [ ] no\n---\n- [ ] one\n```\n- [ ] code\n```\n1. [x] two\n- [ ] three\n";
        let found = TaskLines::of(text, text.find("- [ ] three").unwrap());
        assert_eq!((found.any_total, found.bullet_total), (3, 2));
        assert_eq!(found.ordinal(3), Some(2));
        assert_eq!(found.ordinal(2), Some(1));
        assert_eq!(TaskLines::of(text, 0).ordinal(3), None);
    }
}
