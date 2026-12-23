use std::{cell::Cell, rc::Rc};

use gpui::TestAppContext;

use super::Opened;
use crate::commands::{Command, RunCommand};

fn typed(text: &str, before: &str, keys: &str, cx: &mut TestAppContext) -> String {
    let mut opened = Opened::new(text, cx);
    opened.place(before);
    for part in keys.split('|') {
        match part.strip_prefix('<') {
            Some(key) => opened.cx.simulate_keystrokes(key),
            None => opened.cx.simulate_input(part),
        }
    }
    opened.saved()
}

#[gpui::test]
fn markdown_is_formatted_while_it_is_typed(cx: &mut TestAppContext) {
    let cases = [
        ("## Title", "## Title\n"),
        ("- a|<enter|b", "- a\n- b\n"),
        ("- [ ] a|<enter|b", "- [ ] a\n- [ ] b\n"),
        ("1. a|<enter|<tab|b", "1. a\n   1. b\n"),
        ("> a", "> a\n"),
        ("**a** b", "**a** b\n"),
        ("`a` b", "`a` b\n"),
        ("~~a~~ b", "~~a~~ b\n"),
        ("```js|<enter|x", "```js\nx\n```\n"),
    ];
    for (keys, expected) in cases {
        let mut opened = Opened::new("", cx);
        for part in keys.split('|') {
            match part.strip_prefix('<') {
                Some(key) => opened.cx.simulate_keystrokes(key),
                None => part
                    .chars()
                    .for_each(|key| opened.cx.simulate_input(&key.to_string())),
            }
        }
        assert_eq!(opened.saved().trim_end(), expected.trim_end(), "{keys}");
    }
}

#[gpui::test]
fn enter_and_tab_work_in_tasks(cx: &mut TestAppContext) {
    let text = "- [x] one\n- [ ] two\n";
    assert_eq!(typed(text, "two", "<tab", cx), "- [x] one\n  - [ ] two\n");
    assert_eq!(
        typed(text, "one", "<end|<enter|new", cx),
        "- [x] one\n- [ ] new\n- [ ] two\n"
    );
}

#[gpui::test]
fn the_quote_shortcut_works_as_in_the_old_editor(cx: &mut TestAppContext) {
    assert_eq!(
        typed("one\n\ntwo\n", "two", "<cmd-shift-b", cx),
        "one\n\n> two\n"
    );
    assert_eq!(typed("> one\n", "one", "<cmd-shift-b", cx), "one\n");
}

#[gpui::test]
fn tab_keeps_the_caret_in_the_note(cx: &mut TestAppContext) {
    assert_eq!(typed("one\n", "", "<end|<tab|two", cx), "onetwo\n");
    assert_eq!(typed("- a\n- b\n", "b", "<shift-tab|c", cx), "- a\n- cb\n");
}

#[gpui::test]
fn a_third_enter_goes_below_a_code_block(cx: &mut TestAppContext) {
    let text = "```\na\n```\n";
    assert_eq!(
        typed(text, "a", "<end|<enter|<enter|<enter|b", cx),
        "```\na\n```\n\nb\n"
    );
}

#[gpui::test]
fn tab_and_enter_move_between_cells(cx: &mut TestAppContext) {
    let text = "| a | b |\n| - | - |\n| 1 | 2 |\n";
    let row = "| 1 | 2 |\n";
    assert_eq!(
        typed(text, "a", "<tab|X", cx).lines().next(),
        Some("| a | X |")
    );
    let added = typed(text, "2", "<tab|3", cx);
    assert_eq!(added.lines().count(), 4, "{added}");
    assert!(added.starts_with(text.trim_end_matches(row)), "{added}");
}

#[gpui::test]
fn commands_write_the_old_syntax(cx: &mut TestAppContext) {
    let cases = [
        (Command::Bold, "a **word** b"),
        (Command::Italic, "a *word* b"),
        (Command::Underline, "a <u>word</u> b"),
        (Command::Strikethrough, "a ~~word~~ b"),
        (
            Command::ColorRed,
            "a <span data-glyph-color=\"red\" style=\"color: var(--glyph-inline-color-red)\">word</span> b",
        ),
        (Command::HighlightYellow, "a ==word== b"),
        (Command::Heading2, "## a word b"),
        (Command::BulletList, "- a word b"),
        (Command::NumberedList, "1. a word b"),
        (Command::TodoList, "- [ ] a word b"),
        (Command::Quote, "> a word b"),
    ];
    for (command, expected) in cases {
        let mut opened = Opened::new("a word b\n", cx);
        opened.place("word");
        opened
            .cx
            .simulate_keystrokes("shift-right shift-right shift-right shift-right");
        opened.run(command);
        assert_eq!(opened.saved(), format!("{expected}\n"), "{command:?}");
    }
}

#[gpui::test]
fn typing_words_keeps_the_lines_around_them(cx: &mut TestAppContext) {
    let text = "*  one\n*  two\n\nSetext\n======\n\n+  [ ] task\n";
    let mut opened = Opened::new(text, cx);
    for (line, typed) in [("two", " more"), ("Setext", " x"), ("task", " y")] {
        opened.place(line);
        opened.cx.simulate_keystrokes("end");
        opened.cx.simulate_input(typed);
    }
    assert_eq!(
        opened.saved(),
        "*  one\n*  two more\n\nSetext x\n======\n\n+  [ ] task y\n"
    );
}

#[gpui::test]
fn the_find_previous_keys_reach_the_app_while_the_find_bar_is_closed(cx: &mut TestAppContext) {
    let opened = Opened::new("one one\n", cx);
    let heard = Rc::new(Cell::new(0));
    let listener = heard.clone();
    opened.cx.update(|_, cx| {
        cx.on_action(move |command: &RunCommand, _| {
            assert_eq!(command.0, Command::OpenLocalConnections);
            listener.set(listener.get() + 1);
        });
    });
    opened.cx.simulate_keystrokes("cmd-shift-g");
    assert_eq!(heard.get(), 1);
    opened.cx.simulate_keystrokes("cmd-f");
    opened
        .note
        .read_with(opened.cx, |note, _| assert!(note.find.is_some()));
    opened.cx.simulate_keystrokes("o n e cmd-shift-g");
    assert_eq!(heard.get(), 1);
}

#[gpui::test]
fn writing_goes_on_below_an_added_picture(cx: &mut TestAppContext) {
    let mut open = Opened::new("One\n", cx);
    open.place("One");
    open.cx.simulate_keystrokes("end enter");
    open.note
        .update(open.cx, |note, cx| note.insert_files("![a](a.png)", cx));
    open.cx.simulate_input("below");
    assert_eq!(open.saved(), "One\n\n![a](a.png)\n\nbelow\n");
}

#[gpui::test]
fn writing_goes_on_beside_a_picture_added_to_a_sentence(cx: &mut TestAppContext) {
    let mut open = Opened::new("One\n", cx);
    open.place("One");
    open.cx.simulate_keystrokes("end");
    open.note
        .update(open.cx, |note, cx| note.insert_files("![a](a.png)", cx));
    open.cx.simulate_input(" two");
    assert_eq!(open.saved(), "One![a](a.png) two\n");
}
