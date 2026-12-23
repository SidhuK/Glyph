use std::sync::LazyLock;

use markraft_core::{
    Attrs, Change, EditorState, Fragment, MarkSet, ResolvedPos, Selection, Slice, TransactionSpec,
    commands::changes_spec,
};
use regex::Regex;

use super::{callouts::name_callout, tables::caret_cell};
use crate::editor::text::markdown;

const BLANK_LINES: &str = "\n\n";
static DELIMITER_ROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*\\?\|?(\s*:?-+:?\s*\\?\|)*\s*:?-+:?\s*(\\?\|)?\s*$")
        .expect("valid row pattern")
});

fn text_of(state: &EditorState, at: &ResolvedPos) -> String {
    let (from, to) = (at.start(at.depth()), at.end(at.depth()));
    let schema = state.schema();
    state.doc().text_between(schema, from, to, None, None)
}

fn leave_code(state: &EditorState) -> Option<TransactionSpec> {
    let head = state.resolved_head()?;
    let schema = state.schema();
    let block = head.parent();
    let is_code = schema.node_type(block.type_id()).is_code();
    let at_end = head.parent_offset() == block.content_size();
    if !state.selection().is_cursor() || !is_code || !at_end {
        return None;
    }
    if !text_of(state, &head).ends_with(BLANK_LINES) {
        return None;
    }
    let (at, below) = (state.head(), head.after(head.depth()));
    let paragraph = markdown::types().paragraph?;
    let empty = schema
        .create(
            paragraph,
            Attrs::empty(),
            MarkSet::empty(),
            Fragment::empty(),
        )
        .ok()?;
    let changes = vec![
        Change::delete(at - BLANK_LINES.len(), at),
        Change::insert(below, Slice::from_fragment(Fragment::from_node(empty))),
    ];
    changes_spec(state, changes, "input")
        .map(|spec| spec.selection(Selection::cursor(below - BLANK_LINES.len() + 1)))
}

fn drop_delimiter_row(state: &EditorState) -> Option<TransactionSpec> {
    let (place, _, _) = caret_cell(state)?;
    let head = state.resolved_head()?;
    let text = text_of(state, &head);
    if (place.row, place.column) != (1, 0) || !text.contains('|') || !DELIMITER_ROW.is_match(&text)
    {
        return None;
    }
    let (from, to) = (head.start(head.depth()), head.end(head.depth()));
    changes_spec(state, vec![Change::delete(from, to)], "input")
        .map(|spec| spec.selection(Selection::cursor(from)))
}

pub fn enter(state: &EditorState) -> Option<TransactionSpec> {
    leave_code(state)
        .or_else(|| drop_delimiter_row(state))
        .or_else(|| name_callout(state))
}

pub fn holds_item(state: &EditorState) -> bool {
    let types = markdown::types();
    let Some(head) = state.resolved_head() else {
        return false;
    };
    let is_item = |depth: usize| {
        let kind = Some(head.node(depth).type_id());
        kind == types.list_item || kind == types.task_item
    };
    let items = (0..=head.depth()).filter(|depth| is_item(*depth)).count();
    items == 1 && !state.schema().node_type(head.parent().type_id()).is_code()
}

#[cfg(test)]
mod tests {
    use super::super::testing::{after, state, written};
    use super::*;

    #[test]
    fn a_third_enter_leaves_a_code_block() {
        let code = state("```js\na\n\n@\n```\n\nafter");
        assert!(leave_code(&code).is_some());
        let left = after(&code, enter(&code));
        assert_eq!(written(&left), "```js\na\n```\n\n@\n\nafter");
        assert!(enter(&state("```\na\n@\n```")).is_none());
        assert!(enter(&state("a@")).is_none());
    }

    #[test]
    fn a_delimiter_row_typed_into_a_new_table_goes_away() {
        let table = state("| a | b |\n| - | - |\n| \\| - \\| - \\|@ |  |");
        let cleared = written(&after(&table, enter(&table)));
        assert!(!cleared.contains("\\|"), "{cleared}");
        assert!(enter(&state("| a | b |\n| - | - |\n| -@ |  |")).is_none());
    }

    #[test]
    fn only_a_top_level_item_is_held() {
        assert!(holds_item(&state("- a@")));
        assert!(holds_item(&state("- [ ] a@")));
        assert!(!holds_item(&state("- a\n  - b@")));
        assert!(!holds_item(&state("a@")));
    }
}
