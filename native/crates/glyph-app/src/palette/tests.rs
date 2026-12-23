use std::time::{Duration, Instant};

use glyph_core::{
    api::{SpaceEntry, setting_write, settings_load_for_window},
    palette::{PaletteResultKind, PaletteTarget},
    settings::app_settings,
};
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size};
use gpui_base::Root;

use super::{Palette, PaletteLaunch, palette_in, state::Step};
use crate::{
    app::testing::TestApp,
    commands::{Command, dispatch},
    shell::{Shell, ShellContext, shell_in},
};

const INDEXING_LIMIT: Duration = Duration::from_secs(20);
const INDEXING_POLL: Duration = Duration::from_millis(20);
const FILES: &[(&str, &str)] = &[
    ("Plan.md", "The words of the plan"),
    ("Work/Budget.md", "A plan inside a budget\n\n#money"),
    ("Work/Deep/Old.md", "Nothing"),
];

struct Opened<'a> {
    app: TestApp,
    context: ShellContext,
    cx: &'a mut VisualTestContext,
}

fn start(cx: &mut TestAppContext) -> Opened<'_> {
    let app = TestApp::start(cx);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        Root::new(shell, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    let folder = app.space(FILES);
    let shell = cx.update(|window, cx| shell_in(window, cx)).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&folder, SpaceEntry::Open, window, cx);
        });
    });
    cx.run_until_parked();
    let context = shell.read_with(cx, |shell, _| shell.context().cloned());
    let context = context.unwrap();
    let is_indexed =
        |cx: &mut VisualTestContext| cx.update(|_, cx| !context.tags.read(cx).tags().is_empty());
    let started = Instant::now();
    while !is_indexed(cx) {
        assert!(
            started.elapsed() < INDEXING_LIMIT,
            "the space was not indexed"
        );
        std::thread::sleep(INDEXING_POLL);
        cx.update(|_, cx| context.tags.update(cx, |tags, cx| tags.load(cx)));
        cx.run_until_parked();
    }
    Opened { app, context, cx }
}

impl Opened<'_> {
    fn run(&mut self, command: Command) {
        self.cx.update(|_, cx| dispatch(command, cx)).unwrap();
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.executor().advance_clock(Duration::from_millis(500));
        self.cx.run_until_parked();
    }

    fn palette(&mut self) -> Option<Entity<Palette>> {
        self.cx.update(|window, cx| palette_in(window, cx))
    }

    fn see<T>(&mut self, read: impl FnOnce(&Palette, &gpui::App) -> T) -> T {
        let palette = self.palette().expect("the palette is open");
        palette.read_with(self.cx, read)
    }

    fn open_path(&mut self) -> Option<String> {
        let context = self.context.clone();
        self.cx.update(|_, cx| context.open_path(cx))
    }
}

#[gpui::test]
fn commands_run_after_the_palette_closes(cx: &mut TestAppContext) {
    let mut app = start(cx);
    app.run(Command::OpenCommandPalette);
    let palette = app.palette().unwrap();
    let is_focused = app.cx.update(|window, cx| {
        let input = palette.read(cx).input.focus_handle(cx);
        input.is_focused(window)
    });
    assert!(is_focused);
    app.write("new tab");
    assert_eq!(
        app.see(|palette, _| palette.results[0].label.clone()),
        "New tab"
    );
    app.keys("enter");
    assert!(app.palette().is_none());
    let navigation = app.context.navigation.clone();
    let tabs = navigation.read_with(app.cx, |navigation, _| navigation.tabs().tabs().len());
    assert_eq!(tabs, 1);
}

#[gpui::test]
fn search_opens_the_chosen_note(cx: &mut TestAppContext) {
    let mut app = start(cx);
    app.run(Command::OpenSearchPalette);
    app.write("budget");
    let first = app.see(|palette, _| palette.selected_result().unwrap().target.clone());
    assert_eq!(first, PaletteTarget::Note("Work/Budget.md".into()));
    app.keys("enter");
    assert_eq!(app.open_path().as_deref(), Some("Work/Budget.md"));

    app.run(Command::OpenSearchPalette);
    app.write("inside");
    let kinds: Vec<_> = app.see(|palette, _| {
        let results = palette.results.iter();
        results.map(|result| result.kind).collect()
    });
    assert!(kinds.contains(&PaletteResultKind::Content), "{kinds:?}");
    app.keys("cmd-enter");
    assert_eq!(app.open_path().as_deref(), Some("Work/inside.md"));
    assert!(app.context.absolute("Work/inside.md").exists());
}

#[gpui::test]
fn only_quick_search_lists_the_open_note_as_recent(cx: &mut TestAppContext) {
    let mut app = start(cx);
    let context = app.context.clone();
    app.cx.update(|_, cx| context.open_file("Plan.md", cx));
    app.cx.run_until_parked();
    app.run(Command::OpenSearchPalette);
    let palette = app.palette().unwrap();
    let mut lists_open_note = |launch| {
        palette.update(app.cx, |palette, cx| {
            palette.launch = launch;
            let results = palette.find_results(cx);
            results
                .iter()
                .any(|result| result.target == PaletteTarget::Note("Plan.md".into()))
        })
    };
    assert!(!lists_open_note(PaletteLaunch::Search));
    assert!(lists_open_note(PaletteLaunch::QuickSearch));
}

#[gpui::test]
fn escape_clears_the_text_then_the_scope_then_closes(cx: &mut TestAppContext) {
    let mut app = start(cx);
    app.run(Command::OpenSearchPalette);
    app.write("#mon");
    let state =
        |app: &mut Opened| app.see(|palette, cx| (palette.prefix.clone(), palette.typed_text(cx)));
    assert_eq!(state(&mut app), ("#".into(), "mon".into()));
    app.keys("escape");
    assert_eq!(state(&mut app), ("#".into(), "".into()));
    app.keys("backspace");
    assert_eq!(state(&mut app), ("".into(), "".into()));
    app.write(">split");
    app.keys("home backspace");
    assert_eq!(state(&mut app), ("".into(), "split".into()));
    app.keys("escape");
    app.keys("escape");
    assert!(app.palette().is_none());
}

#[gpui::test]
fn closing_the_palette_gives_the_focus_back(cx: &mut TestAppContext) {
    let mut app = start(cx);
    let focused = |app: &mut Opened| app.cx.update(|window, cx| window.focused(cx));
    app.keys("tab tab");
    let before = focused(&mut app);
    assert!(before.is_some());
    app.run(Command::OpenCommandPalette);
    app.keys("escape");
    assert!(app.palette().is_none());
    app.cx.executor().advance_clock(Duration::from_millis(500));
    app.cx.run_until_parked();
    assert_eq!(focused(&mut app), before);
}

#[gpui::test]
fn settings_flip_in_place_and_choices_open_a_list(cx: &mut TestAppContext) {
    let mut app = start(cx);
    let load = |app: &Opened| settings_load_for_window(&app.app.core, &app.context.window);
    let before = load(&app).ui.folio_mode;
    app.run(Command::OpenCommandPalette);
    app.write("settings:workspace layout");
    app.keys("enter");
    assert_eq!(load(&app).ui.folio_mode, !before);
    app.keys("escape escape");
    app.write("settings:date format");
    app.keys("enter");
    assert!(app.see(|palette, _| matches!(palette.step, Some(Step::Setting(_)))));
    let format = load(&app).ui.date_display_format;
    app.keys("down enter");
    assert_ne!(load(&app).ui.date_display_format, format);
    app.keys("escape");
    assert!(app.see(|palette, _| palette.step.is_none()));
}

#[gpui::test]
fn move_to_lists_folders_and_moves_the_note(cx: &mut TestAppContext) {
    let mut app = start(cx);
    let context = app.context.clone();
    app.cx.update(|_, cx| context.open_file("Plan.md", cx));
    app.run(Command::MoveActiveFile);
    app.write("deep");
    let target = app.see(|palette, _| palette.selected_result().unwrap().target.clone());
    assert_eq!(target, PaletteTarget::MoveTo("Work/Deep".into()));
    app.keys("enter");
    assert_eq!(app.open_path().as_deref(), Some("Work/Deep/Plan.md"));
    assert!(app.context.absolute("Work/Deep/Plan.md").exists());
}

#[gpui::test]
fn zen_mode_keeps_the_palette_closed(cx: &mut TestAppContext) {
    let mut app = start(cx);
    app.run(Command::OpenCommandPalette);
    assert!(app.palette().is_some());
    setting_write(
        &app.app.core,
        &glyph_core::settings::editor_settings::EDITOR_ZEN_MODE,
        &true,
    )
    .unwrap();
    app.cx.run_until_parked();
    assert!(app.palette().is_none());
    app.run(Command::OpenCommandPalette);
    assert!(app.palette().is_none());
}

#[gpui::test]
fn the_secret_phrase_shows_no_results(cx: &mut TestAppContext) {
    let mut app = start(cx);
    setting_write(&app.app.core, &app_settings::FOLIO_MODE, &false).unwrap();
    app.run(Command::OpenCommandPalette);
    app.write("glyphglyph");
    assert!(app.see(|palette, cx| palette.results.is_empty() && palette.is_secret(cx)));
}
