use markraft_commonmark::{read_callout, schema as md};
use markraft_core::{
    AttrValue, Change, EditorState, Selection, Slice, Token, TransactionSpec,
    commands::{changes_spec, structure::markup_of},
};

use crate::editor::text::markdown;

pub fn name_callout(state: &EditorState) -> Option<TransactionSpec> {
    let head = state.resolved_head()?;
    let depth = head.depth().checked_sub(1).filter(|depth| *depth > 0)?;
    let (line, quote) = (head.parent(), head.node(depth));
    let (types, schema) = (markdown::types(), state.schema());
    let is_typed = state.selection().is_cursor()
        && head.parent_offset() == line.content_size()
        && Some(line.type_id()) == types.paragraph
        && Some(quote.type_id()) == types.blockquote
        && head.index(depth) == 0;
    let kind = quote.attrs().get("callout").and_then(AttrValue::as_str);
    if !is_typed || kind.is_some_and(|kind| !kind.is_empty()) {
        return None;
    }
    let (from, to) = (head.start(head.depth()), head.end(head.depth()));
    let text = state.doc().text_between(schema, from, to, None, None);
    let callout = read_callout(text.trim_end()).filter(|_| !text.contains('\n'))?;
    let attrs = quote
        .attrs()
        .clone()
        .with("callout", callout.kind.to_lowercase())
        .with("fold", callout.fold)
        .with("title", callout.title);
    let markup = markup_of(schema, schema.node_id(md::BLOCKQUOTE)?, &attrs);
    let (open, close) = (head.before(depth), head.after(depth));
    let has_body = quote.child_count() > 1;
    let line = if has_body {
        Change::delete(from - 1, to + 1)
    } else {
        Change::delete(from, to)
    };
    let changes = vec![
        Change::replace(
            open,
            open + 1,
            Slice::from_tokens(&[Token::Open(markup.clone())]),
        ),
        line,
        Change::replace(
            close - 1,
            close,
            Slice::from_tokens(&[Token::Close(markup)]),
        ),
    ];
    changes_spec(state, changes, "input").map(|spec| spec.selection(Selection::cursor(from)))
}

#[cfg(test)]
mod tests {
    use markraft_core::commands::insert_text;

    use super::super::testing::{after, state, written};
    use super::*;

    fn entered(note: &str) -> Option<String> {
        let state = state(note);
        name_callout(&state).map(|spec| written(&after(&state, Some(spec))))
    }

    #[test]
    fn enter_after_a_marker_and_its_title_makes_a_callout() {
        let typing = "> [!Tip]- My **title**".chars();
        let quote = typing.fold(state("@"), |state, letter| {
            after(&state, insert_text(&letter.to_string())(&state))
        });
        let callout = after(&quote, name_callout(&quote));
        assert_eq!(written(&callout), "> [!tip]- My **title**\n> @");
    }

    #[test]
    fn only_the_first_line_of_a_plain_quote_names_a_callout() {
        for note in [
            "[!note]@",
            "> a\n>\n> [!note]@",
            "> a@",
            "> [!note] a\n>\n> [!tip]@",
        ] {
            assert_eq!(entered(note), None, "{note}");
        }
    }
}
