use std::time::Duration;

use glyph_core::api::space_write_text;
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

use super::{
    Shell, ShellContext,
    tests::{open_files, open_shell},
};
use crate::app::testing::TestApp;

const REFRESH_STEPS: usize = 3;
const REFRESH_STEP: Duration = Duration::from_secs(1);

pub(crate) struct OpenedSpace<'a> {
    pub app: TestApp,
    pub context: ShellContext,
    pub cx: &'a mut VisualTestContext,
    _shell: Entity<Shell>,
}

impl<'a> OpenedSpace<'a> {
    pub fn with(files: &[(&str, &str)], cx: &'a mut TestAppContext) -> Self {
        Self::prepared(files, |_| {}, cx)
    }

    pub fn prepared(
        files: &[(&str, &str)],
        prepare: impl FnOnce(&TestApp),
        cx: &'a mut TestAppContext,
    ) -> Self {
        let (app, shell, cx) = open_shell(cx);
        prepare(&app);
        let context = open_files(files, &app, &shell, cx);
        Self {
            app,
            context,
            cx,
            _shell: shell,
        }
    }

    pub fn is_shown(&mut self, selector: &str) -> bool {
        self.cx.debug_bounds(selector.to_owned().leak()).is_some()
    }

    pub fn middle(&mut self, selector: &str) -> Point<Pixels> {
        let bounds = self.cx.debug_bounds(selector.to_owned().leak());
        bounds
            .unwrap_or_else(|| panic!("{selector} is not shown"))
            .center()
    }

    pub fn click(&mut self, selector: &str, count: usize) {
        self.press(selector, MouseButton::Left, count);
    }

    pub fn press(&mut self, selector: &str, button: MouseButton, count: usize) {
        let position = self.middle(selector);
        for click_count in 1..=count {
            self.cx.simulate_event(MouseDownEvent {
                position,
                modifiers: Modifiers::default(),
                button,
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position,
                modifiers: Modifiers::default(),
                button,
                click_count,
            });
        }
        self.cx.run_until_parked();
    }

    pub fn drag(&mut self, from: &str, to: Point<Pixels>) {
        let start = self.middle(from);
        let (held, none) = (Some(MouseButton::Left), Modifiers::default());
        self.cx.simulate_mouse_down(start, MouseButton::Left, none);
        self.cx
            .simulate_mouse_move(start + point(px(8.), px(0.)), held, none);
        self.cx.simulate_mouse_move(to, held, none);
        self.cx
            .simulate_mouse_move(to - point(px(1.), px(0.)), held, none);
        self.cx.simulate_mouse_up(to, MouseButton::Left, none);
        self.cx.run_until_parked();
    }

    pub fn write_over(&mut self, text: &str) {
        self.cx.simulate_keystrokes("cmd-a");
        self.cx.simulate_input(text);
        self.cx.simulate_keystrokes("enter");
        self.cx.run_until_parked();
    }

    pub fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.context.absolute(path)).unwrap()
    }

    pub fn save_elsewhere(&mut self, path: &str, text: String) {
        let window = self.context.window.clone();
        space_write_text(&self.app.core, &window, path.to_owned(), text, None).unwrap();
        self.wait();
    }

    pub fn wait(&mut self) {
        for _ in 0..REFRESH_STEPS {
            self.cx.run_until_parked();
            self.cx.executor().advance_clock(REFRESH_STEP);
        }
        self.cx.run_until_parked();
    }
}
