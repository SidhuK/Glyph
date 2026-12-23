use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use glyph_core::{api::license_bootstrap_status, deeplink::build_note_deeplink};
use gpui::{AnyWindowHandle, App, TestAppContext, VisualTestContext, Window};

use super::{
    WindowRole, is_hidden, main_window, open::window_with, opened::follow_request, shortcuts,
};
use crate::{
    app::testing::TestApp,
    commands::{Command, Shortcut, dispatch, set_shortcuts, shortcut_for},
    licensing::License,
    platform::{ShortcutRefusal, SystemRequest, SystemShortcuts},
    shell::{self, ShellContext, main_context},
};

const LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(10);

pub(super) struct Opened {
    pub app: TestApp,
    pub space: PathBuf,
    pub cx: VisualTestContext,
}

impl Opened {
    pub fn with(files: &[(&str, &str)], cx: &mut TestAppContext) -> Self {
        let app = TestApp::start(cx);
        let space = app.space(files);
        let folder = space.clone();
        let license = license_bootstrap_status(&app.core).unwrap();
        cx.update(|cx| {
            License::set(license, cx);
            drop(shell::open_main_window(Some(folder), cx));
        });
        cx.run_until_parked();
        let window = cx.update(|cx| main_window(cx)).unwrap();
        let mut opened = Self {
            app,
            space,
            cx: VisualTestContext::from_window(window, cx),
        };
        opened.until(|cx| main_context(cx).is_some());
        opened
    }

    pub fn until(&mut self, done: impl Fn(&App) -> bool) {
        let started = Instant::now();
        while !self.cx.update(|_, cx| done(cx)) {
            assert!(started.elapsed() < LIMIT, "it did not happen in time");
            std::thread::sleep(POLL);
            self.cx.run_until_parked();
        }
    }

    pub fn context(&mut self) -> ShellContext {
        self.cx.update(|_, cx| main_context(cx)).unwrap()
    }

    pub fn open_path(&mut self) -> Option<String> {
        let context = self.context();
        self.cx.update(|_, cx| context.open_path(cx))
    }

    pub fn run(&mut self, command: Command) {
        self.cx.update(|_, cx| dispatch(command, cx)).unwrap();
        self.cx.run_until_parked();
    }

    pub fn window(&mut self, role: &WindowRole) -> Option<AnyWindowHandle> {
        self.cx.update(|_, cx| window_with(role, cx))
    }

    pub fn is_hidden(&mut self, role: &WindowRole) -> bool {
        let window = self.window(role).unwrap();
        self.cx.update(|_, cx| is_hidden(window.window_id(), cx))
    }

    pub fn in_window(&mut self, role: &WindowRole) -> VisualTestContext {
        let window = self.window(role).unwrap();
        let mut cx = VisualTestContext::from_window(window, &self.cx);
        cx.update(|window: &mut Window, _| window.activate_window());
        cx.run_until_parked();
        cx
    }

    pub fn ask(&mut self, request: SystemRequest) {
        self.cx.update(|_, cx| follow_request(request, cx));
        self.cx.run_until_parked();
    }

    fn follow(&mut self, link: &str) {
        self.ask(SystemRequest::Open(vec![link.to_owned()]));
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.space.join(path)).unwrap()
    }
}

#[gpui::test]
fn a_link_opens_its_note_and_refuses_paths_outside_the_space(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A"), ("b.md", "B")], cx);
    let space = opened.space.to_string_lossy().into_owned();
    opened.follow(&build_note_deeplink(&space, "b.md").unwrap());
    opened.until(|cx| {
        let context = main_context(cx).unwrap();
        context.open_path(cx).as_deref() == Some("b.md")
    });
    for path in [
        "missing.md",
        "../b.md",
        "/etc/passwd",
        ".glyph/x.md",
        "a.md%00",
    ] {
        opened.follow(&format!("glyph://open/note?space={space}&path={path}"));
        std::thread::sleep(POLL * 5);
        opened.cx.run_until_parked();
        assert_eq!(opened.open_path().as_deref(), Some("b.md"), "{path}");
    }
}

#[gpui::test]
fn closing_the_main_window_hides_it_and_a_link_brings_it_back(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    opened.cx.update(super::close_window);
    opened.cx.run_until_parked();
    assert!(opened.is_hidden(&WindowRole::Main));
    let space = opened.space.to_string_lossy().into_owned();
    opened.follow(&build_note_deeplink(&space, "a.md").unwrap());
    opened.until(|cx| !is_hidden(main_window(cx).unwrap().window_id(), cx));
    opened.until(|cx| main_context(cx).unwrap().open_path(cx).as_deref() == Some("a.md"));
    assert_eq!(opened.cx.update(|_, cx| cx.windows().len()), 1);
}

#[gpui::test]
fn commands_of_a_floating_window_reach_the_main_window(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    opened.run(Command::OpenQuickNote);
    drop(opened.in_window(&WindowRole::QuickNote));
    let context = opened.context();
    let tabs = |cx: &App| context.navigation.read(cx).tabs().tabs().len();
    let before = opened.cx.update(|_, cx| tabs(cx));
    opened.run(Command::NewTab);
    opened.until(|cx| tabs(cx) == before + 1);
}

#[derive(Default)]
struct Keyboard {
    taken: RefCell<Vec<Shortcut>>,
    held: RefCell<Vec<Shortcut>>,
}

impl SystemShortcuts for Keyboard {
    fn register(&self, shortcut: &Shortcut) -> Result<u32, ShortcutRefusal> {
        if self.taken.borrow().contains(shortcut) {
            return Err(ShortcutRefusal::Taken("taken".into()));
        }
        self.held.borrow_mut().push(shortcut.clone());
        Ok(shortcut.key.bytes().map(u32::from).sum())
    }

    fn unregister(&self, shortcut: &Shortcut) -> Result<(), ShortcutRefusal> {
        self.held.borrow_mut().retain(|held| held != shortcut);
        Ok(())
    }
}

#[gpui::test]
fn global_shortcuts_follow_the_settings_and_report_taken_ones(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let keyboard = Rc::new(Keyboard::default());
    let system = keyboard.clone();
    let held = |keyboard: &Keyboard| {
        let mut keys: Vec<String> = keyboard
            .held
            .borrow()
            .iter()
            .map(|shortcut| shortcut.key.to_string())
            .collect();
        keys.sort();
        keys
    };
    opened.cx.update(|_, cx| {
        shortcuts::use_shortcuts_of(system, cx);
        shortcuts::follow_shortcuts(cx);
    });
    assert_eq!(held(&keyboard), ["g", "q"]);
    let change = |key: &'static str, opened: &mut Opened| {
        opened.cx.update(|_, cx| {
            let mut shortcut = shortcut_for(Command::OpenQuickNote, cx).unwrap();
            shortcut.key = key.into();
            let overrides = [(Command::OpenQuickNote, Some(shortcut))];
            set_shortcuts(overrides.into_iter().collect(), cx);
            shortcuts::follow_shortcuts(cx);
            shortcuts::shortcut_refusal(Command::OpenQuickNote, cx)
        })
    };
    let mut taken = keyboard.held.borrow()[0].clone();
    taken.key = "t".into();
    keyboard.taken.borrow_mut().push(taken);
    let refusal = change("t", &mut opened);
    assert_eq!(refusal, Some(ShortcutRefusal::Taken("taken".into())));
    assert_eq!(held(&keyboard), ["g", "q"]);
    assert_eq!(change("n", &mut opened), None);
    assert_eq!(held(&keyboard), ["g", "n"]);
    opened
        .cx
        .update(|_, cx| shortcuts::press(u32::from(b'n'), cx));
    opened.until(|cx| window_with(&WindowRole::QuickNote, cx).is_some());
}
