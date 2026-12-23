use glyph_core::settings::{
    SidebarItem, SidebarVisibility, app_settings::SIDEBAR_VISIBILITY, setting_write,
};
use gpui::TestAppContext;

use super::{testing::OpenedSpace, tests::run};
use crate::commands::Command;

const FILES: &[(&str, &str)] = &[
    (
        "Work/Plan.md",
        "---\ntags: [trip]\nstatus: active\n---\n\n- [ ] Pack #trip 📅 2030-01-02\n    - [ ] Socks\n",
    ),
    ("Work/Second.md", "Hello [[Plan]]"),
    ("Third.md", "Three"),
];
#[gpui::test]
fn every_control_has_a_name_for_a_screen_reader(cx: &mut TestAppContext) {
    let show_calendar = |app: &crate::app::testing::TestApp| {
        let mut visible = SidebarVisibility::default();
        visible.set(SidebarItem::Calendar, true);
        setting_write(&app.core, &SIDEBAR_VISIBILITY, &visible).unwrap();
    };
    let mut space = OpenedSpace::prepared(FILES, show_calendar, cx);
    space.hear(&["Button: Third"]);
    run(Command::OpenTasks, space.cx);
    space.click("tasks-all", 1);
    space.hear(&["Tab: All", "Button: Mark “Pack” as done"]);
    run(Command::OpenDatabases, space.cx);
    space.hear(&["Button: Create board"]);
    space.hear(&["TreeItem: Work", "ListBoxOption: Third"]);
    run(Command::OpenCommandPalette, space.cx);
    space.hear(&["ListBoxOption: Third"]);
}
