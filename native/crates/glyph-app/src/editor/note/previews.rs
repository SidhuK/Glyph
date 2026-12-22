use gpui::{Context, Window};
use markraft_core::{
    Change, EditorState, Fragment, Selection, Slice, TransactionSpec, commands::changes_spec,
};

use super::NoteEditor;

fn step_past(state: &EditorState, before: usize) -> Option<TransactionSpec> {
    let (schema, doc) = (state.schema(), state.doc());
    let end = before + doc.node_at(before)?.node_size();
    let after = Selection::near(schema, doc, end, 1);
    if after.from(doc) >= end {
        return Some(TransactionSpec::new().selection(after));
    }
    let paragraph = Fragment::from_node(schema.node("paragraph", Vec::new()).ok()?);
    let change = Change::insert(end, Slice::from_fragment(paragraph));
    let spec = changes_spec(state, vec![change], "format.block")?;
    Some(spec.selection(Selection::cursor(end + 1)))
}

impl NoteEditor {
    pub fn run_code_preview(&mut self, before: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = &self.view else {
            return;
        };
        let Some(spec) = step_past(view.read(cx).state(), before) else {
            return;
        };
        self.edit_view(cx, |view, cx| view.dispatch([spec], cx));
        self.refold(
            |_, folded| {
                folded.previewed.insert(before);
            },
            cx,
        );
        self.focus_text(window, cx);
    }

    pub fn show_code(&mut self, before: usize, cx: &mut Context<Self>) {
        self.edit_view(cx, |view, cx| {
            let Some(node) = view.doc().node_at(before) else {
                return;
            };
            let code = Selection::text(before + 1, before + node.node_size() - 1);
            view.dispatch([TransactionSpec::new().selection(code)], cx);
        });
    }
}
