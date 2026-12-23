use glyph_core::{
    api::space_setting_write,
    settings::{
        SettingsScope,
        space_settings::{ARCHIVE_ENABLED, NOTE_CREATION_DEFAULT_FOLDER},
    },
};
use gpui::TestAppContext;

use crate::{
    commands::Command,
    shell::{Location, Section, testing::OpenedSpace, tests::run},
};

const NOTES: &[(&str, &str)] = &[
    ("Inbox/First.md", "# First\n\n- [ ] one\n"),
    ("Inbox/Second.md", "Second\n"),
    ("Work/Other.md", "Other\n"),
];

fn card(path: &str) -> String {
    format!("activity-card:{path}")
}

fn open<'a>(cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let mut space = OpenedSpace::with(NOTES, cx);
    let (core, scope) = (
        space.app.core.clone(),
        SettingsScope::space(&space.context.space),
    );
    space_setting_write(&core, &ARCHIVE_ENABLED, &true, &scope).unwrap();
    let folder = Some("Inbox".to_owned());
    space_setting_write(&core, &NOTE_CREATION_DEFAULT_FOLDER, &folder, &scope).unwrap();
    space.wait();
    space
}

fn show(section: Section, space: &mut OpenedSpace) {
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.open(Location::Section(section), cx));
    space.wait();
}

#[gpui::test]
fn the_inbox_shows_the_notes_of_its_folder(cx: &mut TestAppContext) {
    let mut space = open(cx);
    show(Section::Inbox, &mut space);
    assert!(space.is_shown(&card("Inbox/First.md")));
    assert!(!space.is_shown(&card("Work/Other.md")));
    space.save_elsewhere("Inbox/Third.md", "Third\n".into());
    assert!(space.is_shown(&card("Inbox/Third.md")));
}

#[gpui::test]
fn a_card_is_selected_by_a_click_and_opened_by_two(cx: &mut TestAppContext) {
    let mut space = open(cx);
    show(Section::Inbox, &mut space);
    let open_path = |space: &mut OpenedSpace| {
        let context = space.context.clone();
        space.cx.read(|cx| context.open_path(cx))
    };
    space.click(&card("Inbox/First.md"), 1);
    assert_eq!(open_path(&mut space), None);
    space.click(&card("Inbox/First.md"), 2);
    assert_eq!(open_path(&mut space).as_deref(), Some("Inbox/First.md"));
}

#[gpui::test]
fn an_archived_note_moves_to_the_archive(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let context = space.context.clone();
    space.cx.update(|window, cx| {
        context.set_archived(vec!["Inbox/First.md".into()], true, window, cx);
    });
    space.wait();
    show(Section::Inbox, &mut space);
    assert!(!space.is_shown(&card("Inbox/First.md")));
    show(Section::Archive, &mut space);
    assert!(space.is_shown(&card("Inbox/First.md")));
}

#[gpui::test]
fn the_open_note_is_archived_from_its_header(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.open_file("Work/Other.md", cx));
    space.wait();
    for is_archived in [true, false] {
        space.click("archive-note", 1);
        space.wait();
        let files = context.files.clone();
        let archived = space
            .cx
            .read(|cx| files.read(cx).is_archived("Work/Other.md"));
        assert_eq!(archived, is_archived);
    }
}

#[gpui::test]
fn a_pane_without_a_note_offers_no_note_buttons(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let context = space.context.clone();
    let open_file = context.clone();
    space
        .cx
        .update(|_, cx| open_file.open_file("Work/Other.md", cx));
    run(Command::SplitEditorRight, space.cx);
    show(Section::Inbox, &mut space);
    let note = space.cx.debug_bounds("pane:editor-pane-primary").unwrap();
    let button = space.cx.debug_bounds("archive-note").unwrap();
    assert!(note.contains(&button.center()));
}

#[gpui::test]
fn an_inbox_without_a_folder_offers_to_set_one_up(cx: &mut TestAppContext) {
    let mut space = OpenedSpace::with(NOTES, cx);
    show(Section::Inbox, &mut space);
    let setup = space.cx.debug_bounds("activity-setup").unwrap();
    assert!(setup.size.width > gpui::px(200.));
}
