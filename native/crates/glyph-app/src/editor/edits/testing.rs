use markraft_core::{
    EditorState, EditorStateConfig, Selection, TransactionSpec,
    commands::{delete_range, insert_text},
    projection::Projection,
};

use crate::editor::text::markdown;

pub const CARET: char = '@';

fn caret_position(state: &EditorState) -> usize {
    let projection = Projection::of(state.doc(), markdown::schema());
    let text = projection.plain_text();
    let byte = text.find(CARET).unwrap();
    let mut lines = projection.lines().iter();
    let line = lines
        .find(|line| line.byte_range().contains(&byte))
        .unwrap();
    let before = text[line.byte_range().start..byte].chars().count();
    line.offset_to_pos(before).unwrap()
}

pub fn state(text: &str) -> EditorState {
    let config = EditorStateConfig::new(markdown::schema().clone())
        .doc(markdown::parse(text).unwrap())
        .extensions(markdown::extensions());
    let mut state = EditorState::create(config).unwrap();
    let from = caret_position(&state);
    state = after(&state, delete_range(from, from + 1)(&state));
    let selection = Selection::cursor(from);
    after(&state, Some(TransactionSpec::new().selection(selection)))
}

pub fn after(state: &EditorState, spec: Option<TransactionSpec>) -> EditorState {
    let spec = spec.expect("the edit applies");
    state.update([spec]).unwrap().state().clone()
}

pub fn written(state: &EditorState) -> String {
    let marked = after(state, insert_text(&CARET.to_string())(state));
    markraft_commonmark::to_markdown(markdown::schema(), marked.doc())
}
