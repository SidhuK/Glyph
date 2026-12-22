use markraft_core::{
    Selection, TransactionSpec,
    commands::{Command, delete_selection, insert_text},
};
use markraft_gpui::EditorView;

pub fn typed(text: &str) -> Command {
    if text.is_empty() {
        delete_selection()
    } else {
        insert_text(text)
    }
}

pub fn retype(
    view: &mut EditorView,
    from: usize,
    to: usize,
    text: &str,
    cx: &mut gpui::Context<EditorView>,
) {
    let select = TransactionSpec::new().selection(Selection::text(from, to));
    view.dispatch([select], cx);
    view.run_command(&typed(text), cx);
}
