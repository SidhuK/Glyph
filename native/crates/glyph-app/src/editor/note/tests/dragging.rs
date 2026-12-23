use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px};

use super::Opened;
use crate::editor::EditorMode;

fn spot(opened: &mut Opened, text: &str) -> Point<Pixels> {
    opened.cx.run_until_parked();
    let view = opened
        .note
        .read_with(opened.cx, |note, _| note.view.clone());
    let view = view.expect("the note is open");
    view.read_with(opened.cx, |view, _| {
        let lines = view.placed_text();
        let place = |line: &markraft_gpui::PlacedLine| {
            let words = view.projection().line_text(line.index)?.to_owned();
            let before = words[..words.find(text)?].chars().count();
            let from = line.from + before;
            view.bounds_of(from..from + text.chars().count())
        };
        let bounds = lines.iter().find_map(place).expect("the text is drawn");
        point(bounds.center().x, bounds.center().y)
    })
}

fn drag(opened: &mut Opened, from: &str, to: &str, then: impl FnOnce(&mut Opened)) {
    let start = spot(opened, from);
    let end = spot(opened, to);
    opened.cx.simulate_event(gpui::MouseDownEvent {
        position: start,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    opened
        .cx
        .simulate_mouse_up(start, MouseButton::Left, Modifiers::default());
    opened
        .cx
        .simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    let near = start + point(px(1.), px(0.));
    for step in [near, end] {
        opened
            .cx
            .simulate_mouse_move(step, MouseButton::Left, Modifiers::default());
    }
    then(opened);
    opened
        .cx
        .simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
}

#[gpui::test]
fn selected_words_can_be_dragged_and_taken_back(cx: &mut TestAppContext) {
    let text = "one two\n\nthree \u{2014} four\n";
    for mode in [EditorMode::Edit, EditorMode::Raw] {
        let mut opened = Opened::in_mode(text, mode, cx);
        drag(&mut opened, "one", "\u{2014}", |_| ());
        let moved = opened.saved();
        let (first, second) = moved.split_once("\n\n").expect("both paragraphs stay");
        assert_eq!(first.trim_start(), "two", "{moved:?}");
        assert_eq!(second.matches("one").count(), 1, "{moved:?}");
        opened.cx.simulate_keystrokes("cmd-z");
        assert_eq!(opened.saved(), text);
        drag(&mut opened, "one", "\u{2014}", |opened| {
            opened.cx.simulate_keystrokes("escape");
        });
        assert_eq!(opened.saved(), text);
    }
}
