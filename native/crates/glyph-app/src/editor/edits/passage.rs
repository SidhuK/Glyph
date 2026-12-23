use std::ops::Range;

use markraft_core::{
    Change, EditorState, Fragment, Slice, TransactionSpec,
    commands::{changes_spec, replace_selection_changes},
};

use crate::editor::text::markdown;

fn parsed(text: &str) -> Option<Vec<markraft_core::Node>> {
    let doc = markdown::parse(text).ok()?;
    let nodes: Vec<_> = doc.children().cloned().collect();
    (!nodes.is_empty()).then_some(nodes)
}

pub fn replace_passage(
    state: &EditorState,
    passage: Range<usize>,
    text: &str,
) -> Option<TransactionSpec> {
    let nodes = parsed(text)?;
    let content = match nodes.as_slice() {
        [only] if Some(only.type_id()) == markdown::types().paragraph => only.content().clone(),
        _ => Fragment::from_nodes(nodes),
    };
    let slice = Slice::from_fragment(content);
    let changes = replace_selection_changes(
        markdown::schema(),
        state.doc(),
        passage.start,
        passage.end,
        &slice,
    );
    changes_spec(state, changes, "insert")
}

pub fn insert_below(state: &EditorState, end: usize, text: &str) -> Option<TransactionSpec> {
    let nodes = parsed(text)?;
    let resolved = state.doc().resolve(end).ok()?;
    if resolved.depth() == 0 {
        return None;
    }
    let slice = Slice::from_fragment(Fragment::from_nodes(nodes));
    let at = resolved.after(1);
    changes_spec(state, vec![Change::insert(at, slice)], "insert")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::{after, state};

    fn edited(
        text: &str,
        chars: Range<usize>,
        edit: impl Fn(&EditorState, Range<usize>) -> Option<TransactionSpec>,
    ) -> String {
        let state = state(text);
        let start = state.selection().head(state.doc());
        let passage = start + chars.start..start + chars.end;
        let edited = after(&state, edit(&state, passage));
        markraft_commonmark::to_markdown(markdown::schema(), edited.doc())
            .trim()
            .to_owned()
    }

    #[test]
    fn one_paragraph_joins_the_sentence() {
        let replaced = |answer: &'static str| {
            edited("say @old words now", 0..9, move |state, passage| {
                replace_passage(state, passage, answer)
            })
        };
        assert_eq!(replaced("**new** ones"), "say **new** ones now");
        assert_eq!(replaced("one\n\n- two"), "say \n\none\n\n- two\n\nnow");
    }

    #[test]
    fn an_answer_goes_below_the_whole_block() {
        let below = edited("- @one\n- two\n\nend", 0..3, |state, passage| {
            insert_below(state, passage.end, "# Answer")
        });
        assert_eq!(below, "- one\n- two\n\n# Answer\n\nend");
    }
}
