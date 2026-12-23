use markraft_commonmark::{read_callout, schema as md};
use markraft_core::{
    AttrValue, Change, EditorState, Extension, Fragment, Node, Selection, Slice, Token, TrackMode,
    Transaction, TransactionSpec,
    commands::{changes_spec, structure::markup_of},
    transaction_extender,
};
use std::sync::Arc;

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

fn title(node: &Node) -> Option<&str> {
    let title = node.attrs().get("title").and_then(AttrValue::as_str)?;
    let is_quote = Some(node.type_id()) == markdown::types().blockquote;
    (is_quote && !title.trim().is_empty()).then_some(title)
}

fn lost_title(edit: &Transaction) -> Option<TransactionSpec> {
    if !edit.doc_changed() || edit.replays_history() || edit.user_event_name().is_none() {
        return None;
    }
    let (before, after) = (edit.start_state().doc(), edit.new_doc());
    let head = edit.start_state().resolved_head()?;
    let depth = (1..=head.depth())
        .rev()
        .find(|depth| title(head.node(*depth)).is_some())?;
    let title_text = title(head.node(depth))?;
    let (from, to) = (head.start(depth), head.end(depth));
    let place = |at, side| edit.changes().map_pos(at, side, TrackMode::Simple);
    let (new_from, new_to) = (place(from, 1)?, place(to, -1)?);
    if new_from >= new_to {
        return None;
    }
    let mut is_kept = false;
    after.nodes_between(new_from.saturating_sub(1), new_to, &mut |node, _, _, _| {
        is_kept |= title(node) == Some(title_text);
        !is_kept
    });
    let schema = edit.start_state().schema();
    let words = |doc: &Node, from, to| doc.text_between(schema, from, to, None, None);
    if is_kept || words(before, from, to) != words(after, new_from, new_to) {
        return None;
    }
    let blocks = markdown::parse(title_text).ok()?;
    let slice = Slice::from_fragment(Fragment::from_nodes(blocks.children().cloned()));
    Some(TransactionSpec::new().changes([Change::insert(new_from, slice)]))
}

pub fn kept_titles() -> Extension {
    transaction_extender().of(Arc::new(lost_title))
}

#[cfg(test)]
mod tests {
    use markraft_core::{
        commands::{Command, insert_text},
        kind::chains,
    };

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
    fn a_title_becomes_text_when_its_callout_goes() {
        let types = markdown::types();
        let edited = |note: &str, command: Command| {
            let state = state(note);
            written(&after(&state, command(&state)))
        };
        let titled = "> [!note] My **title**\n> @body";
        assert_eq!(
            edited(titled, chains::backspace(types)),
            "My **title**\n\n@body"
        );
        assert_eq!(
            edited(titled, chains::outdent(types, "\t")),
            "My **title**\n\n@body"
        );
        assert_eq!(
            edited(titled, chains::toggle_quote(types)),
            "> My **title**\n>\n> @body"
        );
        assert_eq!(
            edited("> [!note] Title\n> @", chains::enter(types)),
            "Title\n\n@"
        );
        assert_eq!(
            edited("> [!note] Title\n> a@", chains::backspace(types)),
            "> [!note] Title\n> @"
        );
        assert_eq!(edited("> [!note]\n> @a", chains::backspace(types)), "@a");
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
