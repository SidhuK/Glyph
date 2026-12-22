use std::ops::Range;

use gpui::{Context, Focusable as _, Window, prelude::*};
use markraft_core::{
    Change, EditorState, Fragment, Slice, TransactionSpec,
    commands::{changes_spec, insert_text},
    kind::math::formula_spans,
    projection::Projection,
};

use super::{
    Popup,
    formula_edit::{FormulaEditor, FormulaEvent},
};
use crate::editor::{
    NoteEditor,
    edits::{Blocks, Caret},
    text::markdown,
};

const INLINE_STARTER: &str = "x";
const DISPLAY_STARTER: &str = "\\begin{aligned}\n  a &= b + c\n\\end{aligned}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formula {
    pub source: Range<usize>,
    pub content: Range<usize>,
    pub tex: String,
    pub display: bool,
}

pub fn formulas_on(projection: &Projection, index: usize) -> Vec<Formula> {
    let (Some(line), Some(text)) = (projection.line(index), projection.line_text(index)) else {
        return Vec::new();
    };
    let place = |range: Range<usize>| {
        Some(line.offset_to_pos(range.start)?..line.offset_to_pos(range.end)?)
    };
    let found = formula_spans(line, text, markdown::types()).into_iter();
    found
        .filter_map(|span| {
            Some(Formula {
                source: place(span.source)?,
                content: place(span.content)?,
                tex: span.tex,
                display: span.display,
            })
        })
        .collect()
}

fn formula_near(projection: &Projection, at: usize, display: bool) -> Option<Formula> {
    let index = projection.line_at(at).unwrap_or(0);
    let near = index.saturating_sub(1)..(index + 3).min(projection.lines().len());
    let found = near.flat_map(|index| formulas_on(projection, index));
    found
        .filter(|formula| formula.display == display)
        .min_by_key(|formula| formula.source.start.abs_diff(at))
}

fn replaced(state: &EditorState, range: Range<usize>, text: &str) -> Option<TransactionSpec> {
    let change = if text.is_empty() {
        Change::delete(range.start, range.end)
    } else {
        let node = state.schema().text(text);
        let slice = Slice::from_fragment(Fragment::from_node(node));
        Change::replace(range.start, range.end, slice)
    };
    changes_spec(state, vec![change], "input.type")
}

fn rewritten(formula: &Formula, tex: &str) -> String {
    let tex = tex.trim();
    if formula.display && formula.tex.starts_with('\n') {
        format!("\n{tex}\n")
    } else if formula.display {
        tex.replace('\n', " ")
    } else {
        tex.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl NoteEditor {
    pub(in crate::editor) fn insert_formula(
        &mut self,
        display: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.view.as_ref().map(|view| view.read(cx).head()) else {
            return;
        };
        let in_table = self
            .view
            .as_ref()
            .is_some_and(|view| view.read(cx).table_at_caret().is_some());
        match (display, in_table) {
            (true, false) => {
                let blocks = Blocks::parse(&format!("$$\n{DISPLAY_STARTER}\n$$"), Caret::After);
                self.insert(blocks.ok(), cx);
            }
            (true, true) => self.edit(&insert_text(&format!("$${INLINE_STARTER}$$")), cx),
            (false, _) => self.edit(&insert_text(&format!("${INLINE_STARTER}$")), cx),
        }
        let Some(view) = &self.view else {
            return;
        };
        if let Some(formula) = formula_near(&view.read(cx).projection(), at, display) {
            self.edit_formula(formula, window, cx);
        }
    }

    pub(in crate::editor) fn edit_formula(
        &mut self,
        formula: Formula,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_format(cx) {
            return;
        }
        let tex = formula.tex.trim().to_owned();
        let display = formula.display;
        let editor = cx.new(|cx| FormulaEditor::new(tex, display, window, cx));
        let held = formula.clone();
        let events = cx.subscribe_in(&editor, window, move |note, _, event, window, cx| {
            let edited = match event {
                FormulaEvent::Applied(tex) => Some((held.content.clone(), rewritten(&held, tex))),
                FormulaEvent::Deleted => Some((held.source.clone(), String::new())),
                FormulaEvent::Cancelled => None,
            };
            note.close_popup(window, cx);
            if let Some((range, text)) = edited {
                note.apply(cx, |state| replaced(state, range, &text));
                note.report_refusal(window, cx);
            }
        });
        let popup = Popup {
            focus: editor.focus_handle(cx),
            view: editor.into(),
            at: formula.source,
            _events: vec![events],
        };
        self.show_popup(popup, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::{after, state, written};

    fn found(text: &str) -> (EditorState, Formula) {
        let state = state(text);
        let projection = Projection::of(state.doc(), state.schema());
        let at = state.selection().head(state.doc());
        let formula = formulas_on(&projection, projection.line_at(at).unwrap());
        (state, formula.into_iter().next().unwrap())
    }

    #[test]
    fn a_formula_keeps_its_fences_when_its_source_changes() {
        let (state, formula) = found("a@ $x$ b");
        assert_eq!((formula.tex.as_str(), formula.display), ("x", false));
        let text = rewritten(&formula, "x^2 +\n 1");
        let edited = after(&state, replaced(&state, formula.content, &text));
        assert_eq!(written(&edited).replace('@', ""), "a $x^2 + 1$ b");
    }

    #[test]
    fn a_display_formula_stays_on_its_own_lines() {
        let (state, formula) = found("@$$\na\n$$");
        assert!(formula.display);
        let text = rewritten(&formula, "b\nc");
        let edited = after(&state, replaced(&state, formula.content, &text));
        assert_eq!(written(&edited).replace('@', ""), "$$\nb\nc\n$$");
    }
}
