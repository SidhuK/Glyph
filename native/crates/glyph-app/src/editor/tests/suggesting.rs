use std::path::PathBuf;

use glyph_core::api::{SettingsScope, people_mentions_as_tags_set, settings_set_templates_folder};
use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::{
    app::testing::TestApp,
    commands::Command,
    editor::{NoteEditor, file::open_note, ribbon::NoteMenu},
    shell::{
        Shell,
        tests::{open_shell, run},
    },
};

const NOTES: [(&str, &str); 4] = [
    ("a.md", "one\n"),
    ("b.md", "# Plans\n\n## Next week\n\nAsk @sam and @sofia\n"),
    ("other/c d.md", "See @sam\n"),
    (
        "Templates/Meeting.md",
        "---\nkind: x\n---\n## About {{title}}\n\n- [ ] follow up\n",
    ),
];

fn open_a_note(
    app: &TestApp,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> (PathBuf, Entity<NoteEditor>) {
    let folder = app.space(&NOTES);
    let core = app.core.clone();
    settings_set_templates_folder(
        &core,
        Some("Templates"),
        &SettingsScope::space(&folder.to_string_lossy()),
    )
    .expect("the setting is written");
    let context = super::enter(&folder, shell, cx);
    let window = context.window.clone();
    people_mentions_as_tags_set(&core, &window, true).expect("the setting is written");
    cx.run_until_parked();
    cx.update(|_, cx| context.open_file("a.md", cx));
    cx.run_until_parked();
    let note = cx
        .update(|_, cx| open_note(&context, cx))
        .expect("the note opened");
    note.update_in(cx, |note, window, cx| note.focus_text(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-down enter");
    (folder, note)
}

fn text(note: &Entity<NoteEditor>, cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    note.read_with(cx, |note, cx| note.session().read(cx).text())
        .expect("the note has text")
}

#[gpui::test]
fn a_picked_template_replaces_the_typed_command(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let (folder, note) = open_a_note(&app, &shell, cx);
    cx.simulate_input("/templ");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![folder.join("Templates/Meeting.md")]));
    assert_eq!(
        text(&note, cx).trim_end(),
        "one\n\n## About a\n\n- [ ] follow up"
    );
}

#[gpui::test]
fn people_notes_and_headings_are_offered(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let (_, note) = open_a_note(&app, &shell, cx);
    cx.simulate_input("@so");
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.simulate_input(" [[b#wee");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&note, cx).trim_end(), "one\n\n@sofia [[b#next-week]]");
}

#[gpui::test]
fn links_are_offered_in_raw_mode(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let (_, note) = open_a_note(&app, &shell, cx);
    run(Command::SwitchToRaw, cx);
    cx.run_until_parked();
    assert!(note.read_with(cx, |note, _| note.mode().is_raw()));
    note.update_in(cx, |note, window, cx| note.focus_text(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-down");
    cx.simulate_input("[[c");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&note, cx), "one\n[[other/c d]]");
    cx.simulate_input(" [x](c");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&note, cx), "one\n[[other/c d]] [x](other/c%20d.md)");
}

#[gpui::test]
fn the_name_of_an_extracted_note_is_not_typed_into_the_note(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let (folder, note) = open_a_note(&app, &shell, cx);
    cx.simulate_input("moved");
    cx.simulate_keystrokes("shift-home");
    cx.update(|window, cx| {
        let format = note.read(cx).active_format(cx);
        let menu = NoteMenu {
            note: &note,
            format,
        };
        menu.more(cx).choose("Extract to note", window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("Taken");
    assert_eq!(text(&note, cx).trim_end(), "one\n\nmoved");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&note, cx).trim_end(), "one\n\n[[Taken]]");
    let taken = std::fs::read_to_string(folder.join("Taken.md")).expect("the note was made");
    assert_eq!(taken.trim_end(), "moved");
}
