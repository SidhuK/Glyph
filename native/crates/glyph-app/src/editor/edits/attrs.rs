use markraft_core::{
    AttrValue, Change, EditorState, Fragment, Slice, TransactionSpec, commands::changes_spec,
};

pub fn set_attrs(
    state: &EditorState,
    before: usize,
    attrs: &[(&str, AttrValue)],
) -> Option<TransactionSpec> {
    let node = state.doc().node_at(before)?;
    let changed = attrs
        .iter()
        .fold(node.attrs().clone(), |held, (name, value)| {
            held.with(*name, value.clone())
        });
    if &changed == node.attrs() {
        return None;
    }
    let slice = Slice::from_fragment(Fragment::from_node(node.with_attrs(changed)));
    let change = Change::replace(before, before + node.node_size(), slice);
    changes_spec(state, vec![change], "format.block")
        .map(|spec| spec.selection(state.selection().clone()))
}

pub fn set_task_status(
    state: &EditorState,
    before: usize,
    status: char,
) -> Option<TransactionSpec> {
    let checked = status.eq_ignore_ascii_case(&'x');
    set_attrs(
        state,
        before,
        &[
            ("checked", AttrValue::Bool(checked)),
            ("status", AttrValue::from(status.to_string())),
        ],
    )
}
