use gpui::TestAppContext;

use super::Opened;
use crate::editor::suggest::Choice;

fn labels(opened: &mut Opened) -> Vec<String> {
    opened.cx.run_until_parked();
    opened.note.read_with(opened.cx, |note, _| {
        let choices = note.menu.iter().flat_map(|menu| menu.choices());
        let items = choices.filter_map(|choice| match choice {
            Choice::Slash(entry) => entry.item(),
            _ => None,
        });
        items.map(|item| item.title.to_string()).collect()
    })
}

#[gpui::test]
fn the_slash_menu_filters_and_inserts(cx: &mut TestAppContext) {
    let mut opened = Opened::new("one\n", cx);
    opened.place("one");
    opened.cx.simulate_keystrokes("end enter");
    opened.cx.simulate_input("/divi");
    assert_eq!(labels(&mut opened), ["Divider"]);
    opened.cx.simulate_keystrokes("enter");
    assert!(labels(&mut opened).is_empty());
    assert_eq!(opened.saved().trim_end(), "one\n\n---");
}

#[gpui::test]
fn escape_leaves_the_typed_text(cx: &mut TestAppContext) {
    let mut opened = Opened::new("", cx);
    opened.cx.simulate_input("/hea");
    assert!(!labels(&mut opened).is_empty());
    opened.cx.simulate_keystrokes("escape left right");
    opened.cx.simulate_input("d");
    assert!(labels(&mut opened).is_empty());
    assert_eq!(opened.saved().trim_end(), "/head");
}
