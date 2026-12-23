use glyph_core::{
    api::setting_write,
    folio::FolioScope,
    settings::{
        FolioArea, FolioDetail, FolioVisibility,
        app_settings::{FOLIO_MODE, FOLIO_VISIBILITY},
    },
};
use gpui::TestAppContext;

use crate::{
    commands::Command,
    shell::{testing::OpenedSpace, tests::run},
};

const NOTES: &[(&str, &str)] = &[
    ("Alpha.md", "# Alpha\n\n- [x] one\n- [ ] two\n"),
    ("Beta.md", "Words about rivers\n"),
    ("Tagged.md", "---\ntags: [plan]\n---\nPlans\n"),
    ("Work/Gamma.md", "Gamma text\n"),
    ("Zulu.md", "Last\n"),
    ("sketch.png", "not a picture"),
];

fn open<'a>(cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let mut space = OpenedSpace::prepared(
        NOTES,
        |app| setting_write(&app.core, &FOLIO_MODE, &true).unwrap(),
        cx,
    );
    space.wait();
    space
}

fn row(path: &str) -> String {
    format!("folio-row:{path}")
}

impl OpenedSpace<'_> {
    fn open_path(&mut self) -> Option<String> {
        let context = self.context.clone();
        self.cx.read(|cx| context.open_path(cx))
    }

    fn hide(&mut self, details: &[FolioDetail]) {
        let mut visibility = FolioVisibility::default();
        for detail in details {
            visibility.set(FolioArea::List, *detail, false);
        }
        setting_write(&self.app.core, &FOLIO_VISIBILITY, &visibility).unwrap();
        self.wait();
    }

    fn row_height(&mut self, path: &'static str) -> f32 {
        let selector: &'static str = Box::leak(row(path).into_boxed_str());
        let bounds = self.cx.debug_bounds(selector).unwrap();
        bounds.size.height.into()
    }

    fn browse(&mut self, scope: FolioScope) {
        let context = self.context.clone();
        self.cx.update(|_, cx| context.browse(scope, cx));
        self.wait();
    }
}

#[gpui::test]
fn the_column_lists_notes_and_files_of_the_browsed_folder(cx: &mut TestAppContext) {
    let mut space = open(cx);
    for path in ["Alpha.md", "Beta.md", "Work/Gamma.md", "sketch.png"] {
        assert!(space.is_shown(&row(path)), "{path} is missing");
    }
    space.browse(FolioScope::Folder("Work".into()));
    assert!(space.is_shown(&row("Work/Gamma.md")));
    assert!(!space.is_shown(&row("Alpha.md")));
}

#[gpui::test]
fn the_arrow_keys_open_the_next_note_and_wrap(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click(&row("Alpha.md"), 1);
    assert_eq!(space.open_path().as_deref(), Some("Alpha.md"));
    space.cx.simulate_keystrokes("down");
    space.wait();
    assert_eq!(space.open_path().as_deref(), Some("Beta.md"));
    space.cx.simulate_keystrokes("up");
    space.wait();
    space.cx.simulate_keystrokes("up");
    space.wait();
    assert_eq!(space.open_path().as_deref(), Some("Zulu.md"));
}

#[gpui::test]
fn the_filter_takes_the_shortcut_and_escape_clears_it(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click(&row("Alpha.md"), 1);
    space.cx.simulate_keystrokes("cmd-f");
    space.cx.simulate_input("rivers");
    space.wait();
    assert!(space.is_shown(&row("Beta.md")));
    assert!(!space.is_shown(&row("Alpha.md")));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert!(space.is_shown(&row("Alpha.md")));
}

#[gpui::test]
fn a_note_is_renamed_in_its_row(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click(&row("Work/Gamma.md"), 1);
    let context = space.context.clone();
    space.cx.update(|_, cx| {
        context.files.update(cx, |files, cx| {
            files.start_rename("Work/Gamma.md", true, cx);
        });
    });
    space.cx.run_until_parked();
    space.write_over("Delta");
    space.wait();
    assert_eq!(space.text("Work/Delta.md"), "Gamma text\n");
    assert!(space.is_shown(&row("Work/Delta.md")));
    assert_eq!(space.open_path().as_deref(), Some("Work/Delta.md"));
}

#[gpui::test]
fn a_renamed_note_is_scrolled_to_its_new_place(cx: &mut TestAppContext) {
    let names: Vec<String> = (10..60).map(|at| format!("Note {at}.md")).collect();
    let notes: Vec<_> = names.iter().map(|name| (name.as_str(), "Text\n")).collect();
    let mut space = OpenedSpace::prepared(
        &notes,
        |app| setting_write(&app.core, &FOLIO_MODE, &true).unwrap(),
        cx,
    );
    space.wait();
    space.click(&row("Note 10.md"), 1);
    let context = space.context.clone();
    space.cx.update(|_, cx| {
        context.files.update(cx, |files, cx| {
            files.start_rename("Note 10.md", true, cx);
        });
    });
    space.cx.run_until_parked();
    space.write_over("Zebra");
    space.wait();
    assert!(space.is_shown(&row("Zebra.md")));
    assert!(!space.is_shown(&row("Note 11.md")));
}

#[gpui::test]
fn a_second_new_note_can_be_named_while_the_first_still_is(cx: &mut TestAppContext) {
    let mut space = open(cx);
    run(Command::NewNote, space.cx);
    space.wait();
    space.cx.simulate_input("First");
    run(Command::NewNote, space.cx);
    space.wait();
    space.write_over("Second");
    space.wait();
    assert_eq!(space.open_path().as_deref(), Some("Second.md"));
    assert!(space.is_shown(&row("First.md")));
}

#[gpui::test]
fn the_list_follows_changes_made_elsewhere(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.save_elsewhere("Epsilon.md", "New words\n".into());
    assert!(space.is_shown(&row("Epsilon.md")));
}

#[gpui::test]
fn a_note_created_from_a_tag_opens_without_a_rename(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.browse(FolioScope::Tag("plan".into()));
    assert!(space.is_shown(&row("Tagged.md")));
    assert!(!space.is_shown(&row("Alpha.md")));
    run(Command::NewNote, space.cx);
    space.wait();
    assert_eq!(space.open_path().as_deref(), Some("Untitled.md"));
    let context = space.context.clone();
    let renaming = space
        .cx
        .read(|cx| context.files.read(cx).renaming().is_some());
    assert!(!renaming);
    space.cx.simulate_input("Typed");
    space.wait();
    run(Command::SaveNote, space.cx);
    space.wait();
    assert_eq!(space.text("Untitled.md"), "Typed");
}

#[gpui::test]
fn a_new_note_the_list_does_not_show_is_ready_for_writing(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.browse(FolioScope::Folder("Work".into()));
    let context = space.context.clone();
    space.cx.update(|window, cx| {
        context.create_note("", None, true, window, cx);
    });
    space.wait();
    space.cx.simulate_input("Typed");
    run(Command::SaveNote, space.cx);
    space.wait();
    assert_eq!(space.text("Untitled.md"), "Typed");
}

#[gpui::test]
fn rows_shrink_to_what_they_show(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let full = space.row_height("Beta.md");
    space.hide(&[FolioDetail::Preview]);
    let meta = space.row_height("Beta.md");
    assert!(meta < full);
    space.hide(&[FolioDetail::Preview, FolioDetail::Date]);
    let line = space.row_height("Beta.md");
    assert!(line < meta);
    assert_eq!(line, space.row_height("sketch.png"));
    assert_eq!(space.row_height("Tagged.md"), meta);
    assert_eq!(space.row_height("Work/Gamma.md"), meta);
}

#[gpui::test]
fn a_hidden_filter_comes_back_with_the_shortcut_and_leaves_with_escape(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.hide(&[FolioDetail::FilterField]);
    assert!(!space.is_shown("folio-filter"));
    space.click(&row("Alpha.md"), 1);
    space.cx.simulate_keystrokes("cmd-f");
    space.cx.simulate_input("rivers");
    space.wait();
    assert!(space.is_shown("folio-filter"));
    assert!(!space.is_shown(&row("Alpha.md")));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert!(space.is_shown("folio-filter") && space.is_shown(&row("Alpha.md")));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert!(!space.is_shown("folio-filter"));
    space.cx.simulate_keystrokes("down");
    space.wait();
    assert_eq!(space.open_path().as_deref(), Some("Beta.md"));
}
