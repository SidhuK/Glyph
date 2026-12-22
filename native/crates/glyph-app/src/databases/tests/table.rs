use gpui::TestAppContext;

use super::{note, open};

#[gpui::test]
fn a_cell_edit_changes_only_its_own_property(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.click("cell-Work/First.md-property:owner", 2);
    opened.write_over("Ada");
    let expected = note("Todo", "Jo").replace("owner:   \"Jo\"", "owner: Ada");
    assert_eq!(opened.text("Work/First.md"), expected);
    assert_eq!(opened.text("Work/Second.md"), note("Todo", "Sam"));
}
