use gpui::{TestAppContext, point, px};

use super::{note, open};

#[gpui::test]
fn a_card_dropped_on_a_lane_takes_its_status(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    let target = opened.middle("card-Done-Work/Third.md");
    opened.drag("card-Todo-Work/First.md", target + point(px(0.), px(80.)));
    let expected = note("Todo", "Jo").replace("Todo", "Done");
    assert_eq!(opened.text("Work/First.md"), expected);
    let view = opened.saved().views.remove(0);
    let done = &view.board_card_order["property:status"]["Done"];
    assert_eq!(done, &["Work/Third.md", "Work/First.md"]);
}
