mod orders;
mod races;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{AppContext as _, Entity, Subscription, TestAppContext};
use markraft_core::{EditorState, EditorStateConfig, commands};

use super::{
    AUTOSAVE_DELAY, AUTOSAVE_LIMIT, EXTERNAL_RELOAD_DELAY, NoteSession, RETRY_DELAY, RETRY_LIMIT,
    SaveState, SessionEvent, save::write,
};
use crate::editor::{
    EditorMode,
    host::{DocumentHost as _, StoredText, Version, memory::MemoryHost},
    text::markdown,
};

struct Fixture {
    host: MemoryHost,
    session: Entity<NoteSession>,
    state: EditorState,
}

impl Fixture {
    fn open(text: &str, cx: &mut TestAppContext) -> Self {
        Self::on(MemoryHost::new(text), cx)
    }

    fn on(host: MemoryHost, cx: &mut TestAppContext) -> Self {
        let session = cx.new(|cx| NoteSession::new(Arc::new(host.clone()), EditorMode::Edit, cx));
        cx.run_until_parked();
        let doc = session.read_with(cx, |session, _| session.document().cloned());
        let config = EditorStateConfig::new(markdown::schema().clone())
            .doc(doc.expect("the note opened"))
            .extensions(markdown::extensions());
        let state = EditorState::create(config).expect("a valid state");
        Self {
            host,
            session,
            state,
        }
    }

    fn type_text(&mut self, text: &str, cx: &mut TestAppContext) {
        let end = markraft_core::Selection::at_end(self.state.schema(), self.state.doc());
        let spec = markraft_core::TransactionSpec::new().selection(end);
        self.state = self
            .state
            .apply(&self.state.update([spec]).expect("a selection"));
        let spec = commands::insert_text(text)(&self.state).expect("text goes anywhere");
        let transaction = self.state.update([spec]).expect("an edit");
        let next = self.state.apply(&transaction);
        self.session.update(cx, |session, cx| {
            session.accept(&[transaction]).expect("a writable edit");
            session.edited(next.doc().clone(), cx);
        });
        self.state = next;
    }

    fn save_state(&self, cx: &TestAppContext) -> SaveState {
        self.session
            .read_with(cx, |session, _| session.state().clone())
    }
}

type Conflicts = Rc<RefCell<Vec<StoredText>>>;

fn conflicts_of(
    session: &Entity<NoteSession>,
    cx: &mut TestAppContext,
) -> (Conflicts, Subscription) {
    let conflicts = Conflicts::default();
    let seen = conflicts.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(session, move |_, event, _| {
            if let SessionEvent::Conflict(found) = event {
                seen.borrow_mut().push(found.clone());
            }
        })
    });
    (conflicts, subscription)
}

fn wait(delay: std::time::Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(delay);
    cx.run_until_parked();
}

#[gpui::test]
fn typing_without_a_pause_is_still_saved(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let steps = 2 * AUTOSAVE_LIMIT.as_millis() / AUTOSAVE_DELAY.as_millis();
    for _ in 0..=steps {
        note.type_text("a", cx);
        wait(AUTOSAVE_DELAY / 2, cx);
    }
    assert_eq!(note.host.writes(), 1);
}

#[gpui::test]
fn a_late_key_saves_without_waiting_for_a_timer(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text("a", cx);
    note.session.update(cx, |session, cx| {
        session.autosave = None;
        session.save_by = Some(cx.background_executor().now());
    });
    note.type_text("b", cx);
    assert_eq!(note.save_state(cx), SaveState::Saving);
    cx.run_until_parked();
    assert_eq!(note.host.text(), "oneab");
}

#[gpui::test]
fn a_key_notices_a_finished_save_before_the_waiting_task_does(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text("a", cx);
    note.session.update(cx, |session, cx| {
        session.save(cx);
        let written = write(&session.host, "onea".into(), session.saved.version);
        session.outcome.put(written);
        assert!(session.saving.is_some());
    });
    note.type_text("b", cx);
    note.session.read_with(cx, |session, _| {
        assert!(session.saving.is_none());
        assert_eq!(session.saved.text, "onea");
        assert!(session.is_dirty());
    });
    note.session.update(cx, |session, cx| {
        session.save_by = Some(cx.background_executor().now())
    });
    note.type_text("c", cx);
    assert_eq!(note.save_state(cx), SaveState::Saving);
    cx.run_until_parked();
    assert_eq!(note.host.text(), "oneabc");
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn typing_saves_once_after_a_pause(cx: &mut TestAppContext) {
    let mut note = Fixture::open("---\ntitle: A\n---\n*  one\r\n\r\ntwo", cx);
    note.type_text(" a", cx);
    wait(AUTOSAVE_DELAY / 2, cx);
    note.type_text("b", cx);
    wait(AUTOSAVE_DELAY / 2, cx);
    assert_eq!(note.host.writes(), 0);
    assert_eq!(note.save_state(cx), SaveState::Unsaved);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.writes(), 1);
    assert_eq!(note.host.text(), "---\ntitle: A\n---\n*  one\r\n\r\ntwo ab");
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn a_change_on_disk_is_a_conflict_until_it_is_settled(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let (conflicts, _subscription) = conflicts_of(&note.session, cx);
    note.type_text(" mine", cx);
    note.host.change_outside("theirs");
    wait(AUTOSAVE_DELAY, cx);
    let found = conflicts.borrow_mut().pop().expect("a conflict");
    assert!(conflicts.borrow().is_empty());
    assert_eq!(note.host.text(), "theirs");
    assert_eq!(note.save_state(cx), SaveState::Conflict);
    note.session
        .update(cx, |session, cx| session.overwrite(found, cx));
    cx.run_until_parked();
    assert_eq!(note.host.text(), "one mine");
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn edits_to_other_lines_are_joined_with_the_file(cx: &mut TestAppContext) {
    let mut note = Fixture::open("- [ ] task\n\none", cx);
    note.type_text(" mine", cx);
    note.host.change_outside("- [x] task\n\none");
    wait(AUTOSAVE_DELAY, cx);
    let text = note.session.read_with(cx, |session, _| session.text());
    assert_eq!(text.as_deref(), Ok("- [x] task\n\none mine"));
    let flushed = note.session.update(cx, |session, cx| session.flush(cx));
    cx.run_until_parked();
    assert_eq!(gpui::block_on(flushed), Ok(()));
    assert_eq!(note.host.text(), "- [x] task\n\none mine");
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn text_typed_while_a_changed_file_is_read_is_kept(cx: &mut TestAppContext) {
    let mut note = Fixture::open("- [ ] task\n\none", cx);
    note.host.change_outside("- [x] task\n\none");
    let stored = note.host.read().expect("the note is readable");
    note.session
        .update(cx, |session, cx| session.replace_with(stored, cx));
    note.type_text(" mine", cx);
    wait(AUTOSAVE_DELAY, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.text(), "- [x] task\n\none mine");
}

#[gpui::test]
fn the_same_text_on_disk_is_not_a_conflict(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    note.host.change_outside("one two");
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.save_state(cx), SaveState::Saved);
}

#[gpui::test]
fn an_unedited_note_follows_the_file(cx: &mut TestAppContext) {
    let note = Fixture::open("one", cx);
    note.host.change_outside("two");
    wait(EXTERNAL_RELOAD_DELAY, cx);
    let text = note.session.read_with(cx, |session, _| session.text());
    assert_eq!(text.as_deref(), Ok("two"));
}

#[gpui::test]
fn a_failed_save_keeps_the_edits_and_can_be_repeated(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.host.fail_with(Some("disk full"));
    note.type_text(" two", cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.save_state(cx), SaveState::Failed("disk full".into()));
    note.host.fail_with(None);
    note.session.update(cx, |session, cx| session.save(cx));
    cx.run_until_parked();
    assert_eq!(note.host.text(), "one two");
}

#[gpui::test]
fn closing_writes_the_last_edits(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    cx.run_until_parked();
    super::closing::finish_note(&host.id());
    assert_eq!(host.text(), "one two");
}

#[gpui::test]
fn closing_in_a_conflict_keeps_both_versions(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    note.host.change_outside("theirs");
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    cx.run_until_parked();
    super::closing::finish_note(&host.id());
    assert_eq!(host.text(), "theirs");
    assert_eq!(host.copies(), ["one two"]);
}

#[gpui::test]
fn closing_joins_the_last_edits_with_the_file(cx: &mut TestAppContext) {
    let mut note = Fixture::open("- [ ] task\n\none", cx);
    note.type_text(" mine", cx);
    note.host.change_outside("- [x] task\n\none");
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    cx.run_until_parked();
    super::closing::finish_note(&host.id());
    assert_eq!(host.text(), "- [x] task\n\none mine");
    assert!(host.copies().is_empty());
}

#[gpui::test]
fn closing_during_a_save_writes_the_newest_text(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    note.session.update(cx, |session, cx| session.save(cx));
    note.type_text(" three", cx);
    note.host.change_unseen("one two");
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    super::closing::finish_note(&host.id());
    assert_eq!(host.text(), "one two three");
    assert!(host.copies().is_empty());
}

#[gpui::test]
fn quitting_waits_for_notes_that_were_just_closed(cx: &mut TestAppContext) {
    cx.update(crate::editor::session::closing::init);
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    let host = note.host.clone();
    host.hold_for(std::time::Duration::from_millis(200));
    drop(note);
    cx.update(|_| {});
    cx.quit();
    assert_eq!(host.writes(), 1);
}

#[gpui::test]
fn a_change_noticed_during_a_save_is_shown_afterwards(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    note.type_text(" two", cx);
    let theirs = StoredText {
        text: "theirs".into(),
        version: Version(9),
    };
    note.session.update(cx, |session, cx| {
        session.save(cx);
        session.take_outside_text(theirs, cx);
    });
    cx.run_until_parked();
    assert_eq!(note.save_state(cx), SaveState::Saved);
    note.host.change_unseen("theirs");
    wait(EXTERNAL_RELOAD_DELAY, cx);
    let text = note.session.read_with(cx, |session, _| session.text());
    assert_eq!(text.as_deref(), Ok("theirs"));
}

#[gpui::test]
fn edits_nothing_could_hold_come_back_with_the_note(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one\n\ntwo", cx);
    note.host.fail_with(Some("read-only"));
    note.host.refuse_copies(true);
    note.type_text(" mine", cx);
    wait(AUTOSAVE_DELAY, cx);
    let host = note.host.clone();
    drop(note);
    cx.update(|_| {});
    cx.run_until_parked();
    super::closing::finish_note(&host.id());
    assert_eq!(host.text(), "one\n\ntwo");
    host.change_outside("ONE\n\ntwo");
    host.fail_with(None);
    let note = Fixture::on(host, cx);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.host.text(), "ONE\n\ntwo mine");
}

#[gpui::test]
fn properties_that_were_being_typed_replace_the_ones_in_raw_text(cx: &mut TestAppContext) {
    let host = MemoryHost::new("---\na: 1\n---\none\n");
    let shared = Arc::new(host.clone());
    let session = cx.new(|cx| NoteSession::new(shared, EditorMode::Raw, cx));
    cx.run_until_parked();
    let set = session.update(cx, |session, cx| {
        session.set_front_matter("---\na: 2\n---\n".into(), cx)
    });
    assert!(set.is_ok());
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(host.text(), "---\na: 2\n---\none\n");
}

#[gpui::test]
fn a_failed_save_is_tried_again_quietly_until_it_succeeds(cx: &mut TestAppContext) {
    let mut note = Fixture::open("one", cx);
    let failures = Rc::new(RefCell::new(0));
    let seen = failures.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&note.session, move |_, event, _| {
            if let SessionEvent::SaveFailed(_) = event {
                *seen.borrow_mut() += 1;
            }
        })
    });
    note.host.fail_with(Some("disk full"));
    note.type_text(" two", cx);
    wait(AUTOSAVE_DELAY, cx);
    wait(RETRY_DELAY, cx);
    note.type_text(" three", cx);
    let failed = SaveState::Failed("disk full".into());
    assert_eq!(note.save_state(cx), failed);
    wait(AUTOSAVE_DELAY, cx);
    assert_eq!(note.save_state(cx), failed);
    assert_eq!(*failures.borrow(), 1);
    note.session.update(cx, |session, cx| session.save(cx));
    cx.run_until_parked();
    assert_eq!(*failures.borrow(), 2);
    note.host.fail_with(None);
    wait(RETRY_LIMIT, cx);
    assert_eq!(note.save_state(cx), SaveState::Saved);
    assert_eq!(note.host.text(), "one two three");
}
