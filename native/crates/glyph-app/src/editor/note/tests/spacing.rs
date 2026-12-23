use gpui::TestAppContext;

use super::Opened;
use crate::editor::present::flow::FlowLine;

const NOTE: &str = "# One\n\nalpha\n\n- [ ] first\n  - nested\n- [x] second\n\n## Folded\n\nunseen\n\n> hidden quote\n\n## Next\n\n<details open>\n<summary>More</summary>\n\ninside\n\n> [!note]\n> called\n\n</details>\n\n<details>\n<summary>Closed</summary>\n\nshut\n\n</details>\n\n| a | b |\n| - | - |\n| c | d |\n\nomega\n";

fn spacing(opened: &mut Opened, afresh: bool) -> Vec<FlowLine> {
    opened.note.update(opened.cx, |note, _| {
        let presenter = note.presenter.clone().expect("the note is open");
        if afresh {
            let (theme, metrics) = {
                let facts = presenter.facts();
                (facts.theme.clone(), facts.metrics.clone())
            };
            let mut other = metrics.clone();
            other.settings.collapsible_lists ^= true;
            presenter.set_look(theme.clone(), other);
            presenter.set_look(theme, metrics);
        }
        let facts = presenter.facts();
        (0..).map_while(|line| facts.flow(line).cloned()).collect()
    })
}

#[gpui::test]
fn spacing_after_an_edit_is_the_spacing_of_the_whole_note(cx: &mut TestAppContext) {
    let mut opened = Opened::new(NOTE, cx);
    opened.note.update(opened.cx, |note, _| {
        let presenter = note.presenter.clone().expect("the note is open");
        presenter.change_folds(|outline, folded| {
            folded.headings.insert(outline.sections[1].before);
        });
    });
    for place in [
        "alpha", "first", "nested", "second", "Folded", "Next", "inside", "called", "d", "omega",
    ] {
        opened.place(place);
        for keys in ["x", "enter", "y", "backspace", "backspace", "backspace"] {
            opened.cx.simulate_keystrokes(keys);
            let kept = spacing(&mut opened, false);
            assert!(kept.len() > 10);
            assert_eq!(kept, spacing(&mut opened, true), "{keys} at {place}");
        }
    }
}

#[gpui::test]
fn a_list_folds_from_the_item_that_holds_it(cx: &mut TestAppContext) {
    let opened = Opened::new("- one\n- two\n  - inner\n    - deep\n- three\n", cx);
    let branches = opened.note.update(opened.cx, |note, _| {
        let presenter = note.presenter.clone().expect("the note is open");
        let branches = presenter.facts().outline.branches.clone();
        branches
            .iter()
            .map(|branch| (branch.line, branch.first, branch.end))
            .collect::<Vec<_>>()
    });
    assert_eq!(branches, [(1, 2, 4), (2, 3, 4)]);
}

#[gpui::test]
fn the_mark_of_a_heading_stands_before_the_marker_of_its_item(cx: &mut TestAppContext) {
    let text = "- [ ] # Task\n\n  # Below\n- a\n  - ## Inner\n\n> # Quote\n";
    let mut opened = Opened::new(text, cx);
    let places: Vec<_> = spacing(&mut opened, false)
        .iter()
        .map(|flow| flow.own().left - flow.outer_left() > gpui::px(0.))
        .collect();
    assert_eq!(places, [true, false, true, true, false]);
}
