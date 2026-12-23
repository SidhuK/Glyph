use gpui::{App, TestAppContext, Window};

use super::{note, open, saved};
use crate::shell::testing::OpenedSpace;

#[gpui::test]
fn a_cell_edit_changes_only_its_own_property(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.click("cell-Work/First.md-property:owner", 2);
    opened.write_over("Ada");
    let expected = note("Todo", "Jo").replace("owner:   \"Jo\"", "owner: Ada");
    assert_eq!(opened.text("Work/First.md"), expected);
    assert_eq!(opened.text("Work/Second.md"), note("Todo", "Sam"));
}

#[gpui::test]
fn closing_an_untouched_editor_writes_nothing(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.click("cell-Work/First.md-property:owner", 2);
    opened.cx.simulate_keystrokes("enter");
    opened.cx.run_until_parked();
    assert_eq!(opened.text("Work/First.md"), note("Todo", "Jo"));
}

#[gpui::test]
fn a_new_list_value_joins_the_ones_the_note_has(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.click("cell-Work/First.md-property:teams", 2);
    opened.cx.simulate_input("Ops");
    opened.cx.simulate_keystrokes("enter");
    opened.cx.run_until_parked();
    let expected = note("Todo", "Jo").replace("[Core]", "[Core, Ops]");
    assert_eq!(opened.text("Work/First.md"), expected);
}

#[gpui::test]
fn a_header_click_sorts_up_and_then_down(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    let order = |opened: &mut OpenedSpace| {
        opened.click("head-property:owner", 1);
        let sorts = saved(&opened).views.remove(0).sorts;
        let direction = sorts.first().map(|sort| sort.direction.clone());
        let row = |opened: &mut OpenedSpace, path| opened.middle(path).y;
        let alex = row(opened, "cell-Work/Third.md-title");
        let jo = row(opened, "cell-Work/First.md-title");
        let sam = row(opened, "cell-Work/Second.md-title");
        (direction, alex < jo && jo < sam, sam < jo && jo < alex)
    };
    assert_eq!(order(&mut opened), (Some("asc".into()), true, false));
    assert_eq!(order(&mut opened), (Some("desc".into()), false, true));
}

#[gpui::test]
fn shortcuts_still_work_after_a_cell_closes(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.click("cell-Work/First.md-property:owner", 2);
    opened.write_over("Ada");
    let is_focused = |window: &mut Window, cx: &mut App| window.focused(cx).is_some();
    assert!(opened.cx.update(is_focused));
}
