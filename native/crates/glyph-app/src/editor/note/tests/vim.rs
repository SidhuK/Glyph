use gpui::TestAppContext;

use super::Opened;
use crate::editor::{ActiveSettings, EditorMode, vim::Mode};

fn vim<'a>(text: &str, cx: &'a mut TestAppContext) -> Opened<'a> {
    let opened = Opened::in_mode(text, EditorMode::Raw, cx);
    opened
        .cx
        .update(|_, cx| ActiveSettings::update(cx, |settings| settings.vim = true));
    opened.cx.run_until_parked();
    opened
}

fn keys(opened: &mut Opened<'_>, keys: &str) {
    for part in keys.split('|') {
        match part.strip_prefix('<') {
            Some(key) => opened.cx.simulate_keystrokes(key),
            None => part
                .chars()
                .for_each(|key| opened.cx.simulate_input(&key.to_string())),
        }
    }
    opened.cx.run_until_parked();
}

#[gpui::test]
fn keys_change_the_note_and_undo_as_one(cx: &mut TestAppContext) {
    let cases = [
        ("dw", "two\nb\n"),
        ("cwnew|<escape", "new two\nb\n"),
        ("cwnew|<escape|u", "one two\nb\n"),
        ("xx", "e two\nb\n"),
        ("xx|u", "ne two\nb\n"),
        ("ddp", "b\none two\n"),
        ("onew|<enter|line|<escape|u", "one two\nb\n"),
        ("ihello |<escape|u|<ctrl-r", "hello one two\nb\n"),
        ("vjd", "\n"),
        ("A!|<escape|j.", "one two!\nb!\n"),
        ("dwu.", "two\nb\n"),
    ];
    let mut wrong = Vec::new();
    for (typed, expected) in cases {
        let mut opened = vim("one two\nb\n", cx);
        keys(&mut opened, typed);
        let saved = opened.saved();
        if saved != expected {
            wrong.push((typed, saved));
        }
    }
    assert_eq!(wrong, []);
}

#[gpui::test]
fn command_lines_are_typed_in_the_bar(cx: &mut TestAppContext) {
    let mut opened = vim("one two\none\n", cx);
    keys(&mut opened, ":%s/one/1/|<enter");
    assert_eq!(opened.saved(), "1 two\n1\n");
    keys(&mut opened, "u");
    assert_eq!(opened.saved(), "one two\none\n");
    keys(&mut opened, "/two|<enter|D");
    assert_eq!(opened.saved(), "one \none\n");
    keys(&mut opened, "gg/x|<escape|x");
    assert_eq!(opened.saved(), "ne \none\n");
}

#[gpui::test]
fn marks_follow_edits_made_elsewhere(cx: &mut TestAppContext) {
    let mut opened = vim("a\nb\nc\n", cx);
    keys(&mut opened, "Gkmaggo|new|<escape|'ax");
    assert_eq!(opened.saved(), "a\nnew\nb\n\n");
    opened.step_back(1);
    assert_eq!(opened.saved(), "a\nnew\nb\nc\n");
    assert_eq!(
        opened
            .note
            .read_with(opened.cx, |note, _| note.vim.state.mode()),
        Mode::Normal
    );
}
