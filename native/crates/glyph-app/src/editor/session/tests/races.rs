use std::sync::Arc;

use gpui::{AppContext as _, TestAppContext};

use super::{Fixture, conflicts_of, finish, wait};
use crate::editor::{
    EditorMode,
    host::{DocumentHost as _, memory::MemoryHost},
    session::{
        AUTOSAVE_DELAY, AUTOSAVE_LIMIT, EXTERNAL_RELOAD_DELAY, NoteSession, SaveState,
        closing::Unwritten,
    },
};

const FRONT: &str = "---\na: 1\n---\n";

fn text(note: &Fixture, cx: &TestAppContext) -> String {
    let text = note.session.read_with(cx, |session, _| session.text());
    text.expect("the note can be written")
}

fn close(note: Fixture, cx: &mut TestAppContext) -> MemoryHost {
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    host
}

fn set_front(note: &Fixture, cx: &mut TestAppContext) {
    let set = note
        .session
        .update(cx, |session, cx| session.set_front_matter(FRONT.into(), cx));
    set.expect("the note takes properties");
}

#[gpui::test]
fn properties_set_while_a_changed_file_is_read_are_kept(cx: &mut TestAppContext) {
    let note = Fixture::open("one\n\ntwo", cx);
    note.host.change_outside("ONE\n\ntwo");
    let stored = note.host.read().expect("the note is readable");
    note.session
        .update(cx, |session, cx| session.replace_with(stored, cx));
    set_front(&note, cx);
    wait(AUTOSAVE_DELAY, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.text(), format!("{FRONT}ONE\n\ntwo"));
}

#[gpui::test]
fn properties_set_while_the_mode_changes_are_kept(cx: &mut TestAppContext) {
    let note = Fixture::open("one", cx);
    let switched = note
        .session
        .update(cx, |session, cx| session.switch_mode(EditorMode::Raw, cx));
    set_front(&note, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(gpui::block_on(switched), Ok(()));
    assert_eq!(note.host.text(), format!("{FRONT}one"));
    assert_eq!(text(&note, cx), format!("{FRONT}one"));
}

#[gpui::test]
fn text_taken_back_during_a_save_is_not_left_in_the_file(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let before = note.state.clone();
    note.type_text(" two", cx);
    note.session.update(cx, |session, cx| session.save(cx));
    note.host.change_unseen("one two");
    note.session.update(cx, |session, cx| {
        session.edited(before.doc().clone(), cx);
    });
    let host = close(note, cx);
    finish(cx);
    assert_eq!(host.text(), "one");
}

#[gpui::test]
fn waiting_for_a_save_also_waits_for_the_one_after_it(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    note.session.update(cx, |session, cx| session.save(cx));
    note.type_text(" three", cx);
    note.session.update(cx, |session, cx| {
        session.save_by = Some(cx.background_executor().now());
    });
    let flushed = note.session.update(cx, |session, cx| session.flush(cx));
    assert_eq!(cx.foreground_executor().block_test(flushed), Ok(()));
    assert_eq!(note.host.text(), "one two three");
}

#[gpui::test]
fn edits_in_memory_outlive_a_file_that_cannot_be_read(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.host.fail_with(Some("read-only"));
    note.host.refuse_copies(true);
    note.type_text(" mine", cx);
    let host = close(note, cx);
    host.remove();
    let shared = Arc::new(host.clone());
    let session = cx.new(|cx| NoteSession::new(shared, EditorMode::Edit, cx));
    cx.run_until_parked();
    let state = session.read_with(cx, |session, _| session.state().clone());
    assert!(matches!(state, SaveState::Unreadable(_)));
    drop(session);
    cx.update(|_| {});
    host.change_unseen("one");
    host.fail_with(None);
    let note = Fixture::on(host, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.text(), "one mine");
}

#[gpui::test]
fn edits_of_two_panes_that_could_not_be_saved_are_both_kept(cx: &mut TestAppContext) {
    let host = MemoryHost::new("one\n\ntwo");
    let mut panes = [Fixture::on(host.clone(), cx), Fixture::on(host.clone(), cx)];
    host.fail_with(Some("read-only"));
    host.refuse_copies(true);
    panes[0].type_text(" first", cx);
    panes[1].type_text(" second", cx);
    for pane in panes {
        close(pane, cx);
        let left = cx.update(|cx| Unwritten::of(cx).left_by(&host.id()));
        assert!(left.is_some());
    }
    host.fail_with(None);
    host.refuse_copies(false);
    let note = Fixture::on(host.clone(), cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(host.text(), "one\n\ntwo second");
    close(note, cx);
    finish(cx);
    assert_eq!(host.copies(), ["one\n\ntwo first"]);
}

#[gpui::test]
fn keeping_my_text_never_replaces_a_change_i_was_not_shown(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one\n\ntwo", cx);
    let (conflicts, _subscription) = conflicts_of(&note.session, cx);
    note.type_text(" mine", cx);
    note.host.change_outside("one\n\ntheirs");
    wait(AUTOSAVE_DELAY, cx);
    let found = conflicts.borrow_mut().pop().expect("a conflict");
    note.host.change_outside("one more\n\ntheirs");
    note.session
        .update(cx, |session, cx| session.overwrite(found, cx));
    wait(AUTOSAVE_DELAY, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.text(), "one more\n\ntwo mine");
}

#[gpui::test]
fn taking_the_file_shows_what_it_holds_now(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let (conflicts, _subscription) = conflicts_of(&note.session, cx);
    note.type_text(" mine", cx);
    note.host.change_outside("theirs");
    wait(AUTOSAVE_DELAY, cx);
    let found = conflicts.borrow_mut().pop().expect("a conflict");
    note.host.change_outside("theirs again");
    wait(EXTERNAL_RELOAD_DELAY, cx);
    note.session
        .update(cx, |session, cx| session.give_way_to(found, cx));
    wait(EXTERNAL_RELOAD_DELAY, cx);
    assert_eq!(text(&note, cx), "theirs again");
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn a_note_that_was_unreadable_opens_once_it_can_be_read(cx: &mut TestAppContext) {
    let host = MemoryHost::new("one");
    host.remove();
    let shared = Arc::new(host.clone());
    let session = cx.new(|cx| NoteSession::new(shared, EditorMode::Edit, cx));
    cx.run_until_parked();
    let set = session.update(cx, |session, cx| session.set_front_matter(FRONT.into(), cx));
    assert!(set.is_err());
    host.change_outside("two");
    wait(EXTERNAL_RELOAD_DELAY, cx);
    let text = session.read_with(cx, |session, _| session.text());
    assert_eq!(text.as_deref(), Ok("two"));
}

#[gpui::test]
fn a_change_while_the_note_opens_is_shown(cx: &mut TestAppContext) {
    let host = MemoryHost::new("one");
    let shared = Arc::new(host.clone());
    let session = cx.new(|cx| NoteSession::new(shared, EditorMode::Edit, cx));
    session.update(cx, |session, cx| session.changed_outside(cx));
    cx.run_until_parked();
    host.change_unseen("two");
    wait(EXTERNAL_RELOAD_DELAY, cx);
    let text = session.read_with(cx, |session, _| session.text());
    assert_eq!(text.as_deref(), Ok("two"));
}

#[gpui::test]
fn a_save_that_fails_because_the_note_moved_is_repeated(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    note.session.update(cx, |session, cx| session.save(cx));
    note.host.remove();
    let moved = MemoryHost::new("one");
    let target = Arc::new(moved.clone());
    note.session
        .update(cx, |session, cx| session.move_to(target, cx));
    wait(AUTOSAVE_LIMIT, cx);
    assert_eq!(moved.text(), "one two");
    assert!(note.host.is_missing());
}

fn rescue(cx: &mut TestAppContext) {
    cx.update(|cx| Unwritten::of(cx).rescue());
}

#[gpui::test]
fn a_panic_writes_the_text_and_the_note_goes_on(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let (conflicts, _subscription) = conflicts_of(&note.session, cx);
    note.type_text("a", cx);
    rescue(cx);
    assert_eq!(note.host.text(), "onea");
    rescue(cx);
    assert_eq!(note.host.writes(), 1);
    note.type_text("b", cx);
    rescue(cx);
    assert_eq!(note.host.text(), "oneab");
    note.type_text("c", cx);
    wait(AUTOSAVE_LIMIT, cx);
    assert_eq!(note.host.text(), "oneabc");
    assert_eq!(note.save_state(cx), SaveState::Saved);
    assert!(conflicts.borrow().is_empty() && note.host.copies().is_empty());
}

#[gpui::test]
fn a_panic_during_a_save_writes_the_newest_text(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text("a", cx);
    note.session.update(cx, |session, cx| session.save(cx));
    note.type_text("b", cx);
    rescue(cx);
    assert_eq!(note.host.text(), "oneab");
    wait(AUTOSAVE_LIMIT, cx);
    assert_eq!(note.host.text(), "oneab");
    assert_eq!(note.save_state(cx), SaveState::Saved);
    assert!(note.host.copies().is_empty());
}

#[gpui::test]
fn a_panic_never_writes_over_someone_elses_change(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one\n\ntwo", cx);
    note.type_text("a", cx);
    note.host.change_unseen("zero one\n\ntwo");
    rescue(cx);
    assert_eq!(note.host.text(), "zero one\n\ntwoa");
    wait(AUTOSAVE_LIMIT, cx);
    let shown = note.session.read_with(cx, |session, _| session.text());
    assert_eq!(shown.as_deref(), Ok("zero one\n\ntwoa"));
}

#[gpui::test]
fn a_panic_during_a_conflict_keeps_one_copy(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text("a", cx);
    note.host.change_unseen("theirs");
    rescue(cx);
    rescue(cx);
    assert_eq!(note.host.text(), "theirs");
    assert_eq!(note.host.copies(), ["onea"]);
    drop(note);
    finish(cx);
}

#[gpui::test]
fn a_panic_writes_the_edits_of_a_closed_note(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let host = note.host.clone();
    host.fail_with(Some("disk full"));
    host.refuse_copies(true);
    note.type_text("a", cx);
    drop(note);
    finish(cx);
    assert_eq!(host.text(), "one");
    host.fail_with(None);
    rescue(cx);
    assert_eq!(host.text(), "onea");
}
