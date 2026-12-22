use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div,
};
use gpui_base::Root;

use super::{EditorOptions, NoteEditor};
use crate::{app::testing::TestApp, editor::host::memory::MemoryHost};

struct Holder(Option<Entity<NoteEditor>>);

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.0.clone())
    }
}

#[gpui::test]
fn a_closed_note_is_let_go(cx: &mut TestAppContext) {
    let _app = TestApp::start(cx);
    let mut held = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = Arc::new(MemoryHost::new("# One\n\ntext #tag\n"));
        let note = cx.new(|cx| NoteEditor::new(host, EditorOptions::default(), window, cx));
        let holder = cx.new(|_| Holder(Some(note)));
        held = Some(holder.clone());
        Root::new(holder, window, cx)
    });
    cx.run_until_parked();
    let holder = held.expect("the window built the note");
    let (note, session, view) = holder.read_with(cx, |holder, cx| {
        let note = holder.0.as_ref().expect("the note is shown");
        let read = note.read(cx);
        let view = read.view().expect("the note is open").downgrade();
        (note.downgrade(), read.session().downgrade(), view)
    });
    holder.update(cx, |holder, cx| {
        holder.0 = None;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let alive = [
        note.upgrade().is_some(),
        session.upgrade().is_some(),
        view.upgrade().is_some(),
    ];
    assert_eq!(alive, [false; 3]);
}
