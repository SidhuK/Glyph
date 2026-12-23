use glyph_core::api::space_write_text;
use gpui::{TestAppContext, point, px};

use super::{note, open, saved};

const LONG_BOARD: usize = 60;

#[gpui::test]
fn a_card_dropped_on_a_lane_takes_its_status(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    let target = opened.middle("card-Done-Work/Third.md");
    opened.drag("card-Todo-Work/First.md", target + point(px(0.), px(80.)));
    let expected = note("Todo", "Jo").replace("Todo", "Done");
    assert_eq!(opened.text("Work/First.md"), expected);
    let view = saved(&opened).views.remove(0);
    let done = &view.board_card_order["property:status"]["Done"];
    assert_eq!(done, &["Work/Third.md", "Work/First.md"]);
}

#[gpui::test]
fn a_note_saved_elsewhere_moves_its_card(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    opened.middle("card-Todo-Work/First.md");
    opened.save_elsewhere("Work/First.md", note("Done", "Jo"));
    opened.middle("card-Done-Work/First.md");
}

#[gpui::test]
fn a_card_that_cannot_be_saved_goes_back(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    std::fs::remove_file(opened.context.absolute("Work/First.md")).unwrap();
    let target = opened.middle("card-Done-Work/Third.md");
    opened.drag("card-Todo-Work/First.md", target + point(px(0.), px(80.)));
    assert!(opened.cx.debug_bounds("card-Done-Work/First.md").is_none());
}

#[gpui::test]
fn every_card_gets_its_cover_on_a_long_board(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    let plain = opened.cx.debug_bounds("card-Todo-Work/First.md").unwrap();
    std::fs::write(opened.context.absolute("Work/cover.png"), "image").unwrap();
    let with_cover = |status: &str| note(status, "Jo") + "\n![](cover.png)\n";
    let window = opened.context.window.clone();
    for index in 0..LONG_BOARD {
        let path = format!("Work/Other {index}.md");
        space_write_text(&opened.app.core, &window, path, with_cover("Later"), None).unwrap();
    }
    opened.save_elsewhere("Work/First.md", with_cover("Todo"));
    let covered = opened.cx.debug_bounds("card-Todo-Work/First.md").unwrap();
    assert!(covered.size.height > plain.size.height + px(50.));
}

#[gpui::test]
fn a_card_moves_with_the_keyboard(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    let start = opened.middle("card-Todo-Work/First.md");
    let goal = opened.middle("card-Done-Work/Third.md");
    let way = if goal.x > start.x { "right" } else { "left" };
    opened.click("card-Todo-Work/First.md", 1);
    opened
        .cx
        .simulate_keystrokes(&format!("space {way} escape"));
    opened.wait();
    assert_eq!(opened.text("Work/First.md"), note("Todo", "Jo"));
    opened.cx.simulate_keystrokes(&format!("space {way} space"));
    opened.wait();
    opened.middle("card-Done-Work/First.md");
    assert_eq!(opened.text("Work/First.md"), note("Done", "Jo"));
    opened.cx.simulate_keystrokes("space down enter");
    opened.wait();
    let view = saved(&opened).views.remove(0);
    let done = &view.board_card_order["property:status"]["Done"];
    assert_eq!(done, &["Work/Third.md", "Work/First.md"]);
}

#[gpui::test]
fn a_card_added_to_a_lane_gets_the_focus(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    opened.click("add-card-Done", 1);
    opened.wait();
    opened.middle("card-Done-Work/Untitled.md");
    opened.cx.simulate_keystrokes("space down enter");
    opened.wait();
    let second = opened.context.absolute("Work/Untitled 2.md");
    assert!(!second.exists());
    let view = saved(&opened).views.remove(0);
    let done = &view.board_card_order["property:status"]["Done"];
    assert_eq!(done.last().unwrap(), "Work/Untitled.md");
}
