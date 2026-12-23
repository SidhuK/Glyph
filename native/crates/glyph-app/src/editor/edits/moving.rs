use markraft_core::{
    EditorState, Selection, Slice, TrackMode, TransactionSpec,
    commands::{delete_selection, replace_selection},
};

pub fn drop_text(
    state: &EditorState,
    dragged: Slice,
    to: usize,
    is_copy: bool,
) -> Option<TransactionSpec> {
    let (doc, selection) = (state.doc(), state.selection());
    let is_inside = (selection.from(doc)..=selection.to(doc)).contains(&to);
    if is_inside && !is_copy {
        return None;
    }
    let held = if is_copy {
        state.update([TransactionSpec::new().selection(Selection::cursor(to))])
    } else {
        let deletion = delete_selection()(state)?;
        let taken = state.update([deletion.clone()]).ok()?;
        let place = taken.changes().map_pos(to, 1, TrackMode::Simple)?;
        state.update([deletion.selection(Selection::cursor(place))])
    }
    .ok()?;
    let current = held.state();
    let start = current.selection().from(current.doc());
    let put = current
        .update([replace_selection(dragged)(current)?])
        .ok()?;
    let end = put.new_selection().head(put.new_doc());
    let changes = held.changes().compose(put.changes()).ok()?;
    Some(
        TransactionSpec::new()
            .change_set(changes)
            .selection(Selection::text(start.min(end), end))
            .user_event("move.drop")
            .scroll_into_view(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{
        edits::testing::{after, state},
        text::markdown,
    };

    fn dropped(text: &str, from: &str, to: &str, is_copy: bool) -> String {
        let start = state(&text.replacen(from, &format!("@{from}"), 1));
        let place = state(&text.replacen(to, &format!("{to}@"), 1));
        let place = place.selection().head(place.doc());
        let head = start.selection().head(start.doc());
        let selection = Selection::text(head, head + from.chars().count());
        let held = after(&start, Some(TransactionSpec::new().selection(selection)));
        let slice = held
            .selection()
            .content_with_schema(held.doc(), held.schema());
        let moved = after(&held, drop_text(&held, slice, place, is_copy));
        let chosen = moved
            .selection()
            .content_with_schema(moved.doc(), moved.schema());
        assert_eq!(chosen.text_content(None), from);
        markraft_commonmark::to_markdown(markdown::schema(), moved.doc())
    }

    #[test]
    fn dragged_words_move_or_are_copied() {
        assert_eq!(
            dropped("one two\n\nthree \u{2014} four", "one", "\u{2014}", false),
            "two\n\nthree \u{2014}one four"
        );
        let text = "one two three\n\nfour";
        assert_eq!(
            dropped(text, "two ", "four", false),
            "one three\n\nfourtwo "
        );
        assert_eq!(dropped(text, "four", "one ", false), "one fourtwo three");
        assert_eq!(
            dropped(text, "one ", "two ", false),
            "two one three\n\nfour"
        );
        assert_eq!(
            dropped(text, "four", "two ", true),
            "one two fourthree\n\nfour"
        );
    }
}
