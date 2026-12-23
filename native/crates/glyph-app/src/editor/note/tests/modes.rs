use gpui::TestAppContext;

use super::Opened;
use crate::{commands::Command, editor::EditorMode};

const NOTE: &str = "---\ntitle: x # kept\n---\n\n*  odd   \n*  list\n\n1) one\n";

#[gpui::test]
fn switching_modes_changes_nothing_and_keeps_edits(cx: &mut TestAppContext) {
    let mut opened = Opened::new(NOTE, cx);
    for command in [
        Command::SwitchToRaw,
        Command::SwitchToPreview,
        Command::SwitchToEdit,
    ] {
        opened.run(command);
        assert_eq!(opened.saved(), NOTE);
    }
    opened.place("one");
    opened.cx.simulate_input("A");
    opened.run(Command::SwitchToRaw);
    opened.place("Aone");
    opened.cx.simulate_input("B");
    opened.run(Command::SwitchToPreview);
    opened.cx.simulate_input("C");
    let mode = opened.note.read_with(opened.cx, |note, _| note.mode());
    assert_eq!(mode, EditorMode::Preview);
    assert_eq!(opened.saved(), NOTE.replace("one", "BAone"));
}

#[gpui::test]
fn undo_and_redo_go_back_to_the_same_text(cx: &mut TestAppContext) {
    let mut opened = Opened::new(NOTE, cx);
    opened.place("list");
    opened.cx.simulate_input("new ");
    assert_eq!(opened.saved(), NOTE.replace("list", "new list"));
    opened.cx.simulate_keystrokes("cmd-z");
    assert_eq!(opened.saved(), NOTE);
    opened.cx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(opened.saved(), NOTE.replace("list", "new list"));
}

#[gpui::test]
fn replacing_every_match_keeps_the_marks_around_it(cx: &mut TestAppContext) {
    let mut opened = Opened::new("a **cat** and cat\n\n|x|\n|-|\n|cat|\n", cx);
    opened.note.update_in(opened.cx, |note, window, cx| {
        note.open_find(true, window, cx);
    });
    opened.cx.simulate_input("cat");
    opened.cx.run_until_parked();
    opened.note.update_in(opened.cx, |note, window, cx| {
        note.focus_replacement(window, cx);
    });
    opened.cx.simulate_input("dog");
    opened.cx.simulate_keystrokes("secondary-enter");
    assert_eq!(opened.saved(), "a **dog** and dog\n\n|x|\n|-|\n|dog|\n");
}

#[gpui::test]
fn raw_mode_types_over_the_brackets_it_closed(cx: &mut TestAppContext) {
    let mut opened = Opened::in_mode("one\n", EditorMode::Raw, cx);
    opened.place("one");
    opened.cx.simulate_keystrokes("end");
    opened.cx.simulate_input(" [x](y) and (a) [[b]].");
    assert_eq!(opened.saved(), "one [x](y) and (a) [[b]].\n");
}

#[gpui::test]
fn a_heading_is_found_in_every_mode(cx: &mut TestAppContext) {
    let text = "# One\n\nwords\n\n## Two words\n\nmore\n";
    let mut opened = Opened::in_mode(text, EditorMode::Raw, cx);
    opened.note.update_in(opened.cx, |note, window, cx| {
        note.scroll_to_anchor("Two words", window, cx)
    });
    opened.cx.run_until_parked();
    opened.cx.simulate_keystrokes("end");
    opened.cx.simulate_input("!");
    assert_eq!(opened.saved(), text.replace("Two words", "Two words!"));
}

#[gpui::test]
fn properties_set_in_raw_mode_take_the_place_of_the_old_ones(cx: &mut TestAppContext) {
    let mut opened = Opened::in_mode(NOTE, EditorMode::Raw, cx);
    let block = |opened: &mut Opened| {
        opened.note.read_with(opened.cx, |note, cx| {
            note.session().read(cx).front_block().expect("raw text")
        })
    };
    assert_eq!(block(&mut opened), "---\ntitle: x # kept\n---\n");
    opened.place("one");
    for front in ["---\ntitle: x\nstatus: done\n---\n", "", "---\na: 1\n---\n"] {
        opened.note.update(opened.cx, |note, cx| {
            note.set_front_matter(front.to_owned(), cx)
                .expect("the properties are closed");
        });
        assert_eq!(block(&mut opened), front);
    }
    opened.cx.simulate_input("A");
    let body = NOTE.trim_start_matches("---\ntitle: x # kept\n---\n");
    let body = body.replace("one", "Aone");
    assert_eq!(opened.saved(), format!("---\na: 1\n---\n{body}"));
}

#[gpui::test]
fn a_block_at_the_top_shows_its_source_only_once_the_note_is_entered(cx: &mut TestAppContext) {
    let mut opened = Opened::unfocused("![[Other]]\n\nafter", EditorMode::Edit, cx);
    let touches_first_line = |opened: &mut Opened| {
        opened.note.update(opened.cx, |note, _| {
            let presenter = note.presenter.clone().expect("the note is open");
            presenter.facts().touches_line(0)
        })
    };
    assert!(!touches_first_line(&mut opened));
    opened.focus();
    assert!(touches_first_line(&mut opened));
}
