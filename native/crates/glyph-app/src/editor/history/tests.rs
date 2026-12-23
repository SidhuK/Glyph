use std::{path::Path, process::Command as Process, time::Duration};

use glyph_core::api::SpaceEntry;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use markraft_core::Node;

use super::NoteHistory;
use crate::{
    app::testing::TestApp,
    commands::Command,
    editor::{NoteEditor, file::note_history, open_note},
    shell::{
        ShellContext,
        tests::{open_shell, run},
    },
};

const WAITS: usize = 200;
const WAIT: Duration = Duration::from_millis(25);
const FIRST: &str = "---\ntags: [one]\n---\n\nFirst words\n";
const SECOND: &str = "Second words\n";

fn git(folder: &Path, arguments: &[&str]) {
    let output = Process::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

struct Opened<'a> {
    _app: TestApp,
    context: ShellContext,
    cx: &'a mut VisualTestContext,
}

fn wait_for(
    what: &str,
    cx: &mut VisualTestContext,
    mut is_done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..WAITS {
        cx.run_until_parked();
        if is_done(cx) {
            return;
        }
        cx.executor().advance_clock(WAIT);
        std::thread::sleep(WAIT);
    }
    panic!("{what} did not happen");
}

fn click(selector: &str, cx: &mut VisualTestContext) {
    let selector: &'static str = selector.to_owned().leak();
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not shown"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

impl Opened<'_> {
    fn wait_until(&mut self, what: &str, mut is_done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..WAITS {
            if is_done(self) {
                return;
            }
            std::thread::sleep(WAIT);
            self.cx.run_until_parked();
        }
        panic!("{what} did not happen");
    }

    fn history<T>(&mut self, read: impl FnOnce(&NoteHistory) -> T) -> T {
        self.cx.update(|_, cx| {
            let history = note_history(&self.context, cx).expect("a note is open");
            read(history.read(cx))
        })
    }

    fn stored(&self) -> String {
        std::fs::read_to_string(self.context.absolute("a.md")).unwrap()
    }

    fn type_text(&mut self, text: &str) {
        self.cx.update(|_, cx| {
            let note = open_note(&self.context, cx).expect("a note is open");
            let session = note.read(cx).session().clone();
            session.update(cx, |session, cx| {
                let (_, doc): (_, Node) =
                    crate::editor::text::Buffer::open(session.mode(), text).unwrap();
                session.edited(doc, cx);
            });
        });
    }

    fn note_text(&mut self) -> String {
        self.cx.update(|_, cx| {
            let note = open_note(&self.context, cx).expect("a note is open");
            NoteEditor::session(note.read(cx)).read(cx).text().unwrap()
        })
    }

    fn open_first_version(&mut self) {
        let first = self.history(|history| {
            let versions = history.versions.clone().unwrap();
            assert_eq!(versions.len(), 2);
            versions[1].hash.clone()
        });
        click(&format!("version:{first}"), self.cx);
        let is_open = |opened: &NoteHistory| {
            opened
                .opened()
                .is_some_and(|version| version.commit.hash == first)
        };
        self.wait_until("the version", |opened| opened.history(is_open));
    }
}

fn start(cx: &mut TestAppContext) -> Opened<'_> {
    let (app, shell, cx) = open_shell(cx);
    let space = app.space(&[("a.md", FIRST), ("b.md", "Other")]);
    git(&space, &["init", "-b", "main"]);
    git(&space, &["add", "a.md"]);
    git(&space, &["commit", "-m", "First"]);
    std::fs::write(space.join("a.md"), SECOND).unwrap();
    git(&space, &["commit", "-am", "Second"]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&space, SpaceEntry::Open, window, cx)
        })
    });
    wait_for("the space", cx, |cx| {
        shell.read_with(cx, |shell, _| shell.context().is_some())
    });
    let context = shell
        .read_with(cx, |shell, _| shell.context().cloned())
        .unwrap();
    cx.update(|_, cx| context.open_file("a.md", cx));
    run(Command::ToggleNoteInfoSidebar, cx);
    wait_for("the history tab", cx, |cx| {
        if cx.has_pending_prompt() {
            cx.simulate_prompt_answer("Not Now");
        }
        cx.debug_bounds("info-tab-history").is_some()
    });
    let mut opened = Opened {
        _app: app,
        context,
        cx,
    };
    click("info-tab-history", opened.cx);
    opened.wait_until("the list", |opened| {
        opened.history(|history| history.versions.is_some())
    });
    opened
}

#[gpui::test]
fn a_version_replaces_the_editor_until_it_is_closed(cx: &mut TestAppContext) {
    let mut opened = start(cx);
    opened.open_first_version();
    assert!(opened.cx.debug_bounds("version-view").is_some());
    click("version-note", opened.cx);
    click("version:current", opened.cx);
    assert!(!opened.history(NoteHistory::is_open));
    assert!(opened.cx.debug_bounds("version-view").is_none());
    opened.open_first_version();
    opened
        .cx
        .update(|_, cx| opened.context.open_file("b.md", cx));
    opened.cx.run_until_parked();
    assert!(!opened.history(NoteHistory::is_open));
}

#[gpui::test]
fn undoing_a_restore_brings_unsaved_edits_back(cx: &mut TestAppContext) {
    let mut opened = start(cx);
    opened.type_text("Unsaved words");
    opened.open_first_version();
    assert_eq!(opened.stored(), SECOND);
    click("restore-version", opened.cx);
    opened.wait_until("the restore", |opened| {
        opened.cx.debug_bounds("undo-restore").is_some()
    });
    assert_eq!(opened.stored(), FIRST);
    opened.cx.executor().advance_clock(Duration::from_secs(2));
    opened.cx.run_until_parked();
    assert_eq!(opened.note_text(), FIRST);
    click("undo-restore", opened.cx);
    opened.wait_until("the undo", |opened| {
        opened.history(|history| history.restored.is_none())
    });
    assert_eq!(opened.stored().trim_end(), "Unsaved words");
}

#[gpui::test]
fn a_later_edit_is_not_undone(cx: &mut TestAppContext) {
    let mut opened = start(cx);
    opened.open_first_version();
    click("restore-version", opened.cx);
    opened.wait_until("the restore", |opened| {
        opened.cx.debug_bounds("undo-restore").is_some()
    });
    std::fs::write(opened.context.absolute("a.md"), "Changed elsewhere").unwrap();
    click("undo-restore", opened.cx);
    opened.wait_until("the answer", |opened| {
        !opened.history(NoteHistory::is_writing)
    });
    assert_eq!(opened.stored(), "Changed elsewhere");
    assert!(opened.history(|history| history.restored.is_some()));
}
