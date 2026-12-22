mod board;
mod table;

use std::time::Duration;

use glyph_core::api::{DatabaseDefinition, space_write_text};
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use serde_json::{Value, json};

use crate::{
    app::testing::TestApp,
    commands::Command,
    shell::{
        Shell, ShellContext,
        tests::{open_files, open_shell, run},
    },
};

const REFRESH_STEPS: usize = 3;
const REFRESH_STEP: Duration = Duration::from_secs(1);
const DATABASES: &str = ".glyph/databases.json";
const COLUMNS: [(&str, &str); 4] = [
    ("status", "status"),
    ("owner", "text"),
    ("done", "checkbox"),
    ("teams", "multi_select"),
];

struct Opened<'a> {
    app: TestApp,
    context: ShellContext,
    cx: &'a mut VisualTestContext,
    _shell: Entity<Shell>,
}

fn note(status: &str, owner: &str) -> String {
    format!(
        "---\n# kept\nstatus: {status}\nowner:   \"{owner}\"\ndone: false\nteams: [Core]\n---\n\nBody\n"
    )
}

fn columns() -> Vec<Value> {
    let title = json!({
        "id": "title", "type": "title", "label": "Title", "width": 200, "visible": true
    });
    let properties = COLUMNS.map(|(key, kind)| {
        json!({
            "id": format!("property:{key}"), "type": "property", "label": key, "width": 140,
            "visible": true, "property_key": key, "property_kind": kind
        })
    });
    std::iter::once(title).chain(properties).collect()
}

fn definitions(layout: &str) -> String {
    let view = json!({
        "id": "view", "name": "View", "layout": layout, "columns": columns(),
        "grouping": (layout == "board").then(|| json!({
            "column_id": "property:status", "ascending": true
        })),
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    });
    let database = json!({
        "id": "plans", "name": "Plans",
        "source": { "kind": "folder", "value": "Work", "recursive": true },
        "new_note": { "folder": "Work" }, "views": [view],
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    });
    json!({ "version": 1, "databases": [database] }).to_string()
}

fn open<'a>(layout: &str, cx: &'a mut TestAppContext) -> Opened<'a> {
    let (app, shell, cx) = open_shell(cx);
    let (first, second, third) = (
        note("Todo", "Jo"),
        note("Todo", "Sam"),
        note("Done", "Alex"),
    );
    let files = [
        ("Work/First.md", first.as_str()),
        ("Work/Second.md", second.as_str()),
        ("Work/Third.md", third.as_str()),
        (DATABASES, &definitions(layout)),
    ];
    let context = open_files(&files, &app, &shell, cx);
    run(Command::OpenDatabases, cx);
    Opened {
        app,
        context,
        cx,
        _shell: shell,
    }
}

impl Opened<'_> {
    fn middle(&mut self, selector: &'static str) -> Point<Pixels> {
        let bounds = self.cx.debug_bounds(selector);
        bounds
            .unwrap_or_else(|| panic!("{selector} is not shown"))
            .center()
    }

    fn click(&mut self, selector: &'static str, count: usize) {
        let position = self.middle(selector);
        for click_count in 1..=count {
            self.cx.simulate_event(MouseDownEvent {
                position,
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position,
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
            });
        }
        self.cx.run_until_parked();
    }

    fn drag(&mut self, from: &'static str, to: Point<Pixels>) {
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

    fn write_over(&mut self, text: &str) {
        self.cx.simulate_keystrokes("cmd-a");
        self.cx.simulate_input(text);
        self.cx.simulate_keystrokes("enter");
        self.cx.run_until_parked();
    }

    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.context.absolute(path)).unwrap()
    }

    fn save_elsewhere(&mut self, path: &str, text: String) {
        let window = self.context.window.clone();
        space_write_text(&self.app.core, &window, path.to_owned(), text, None).unwrap();
        for _ in 0..REFRESH_STEPS {
            self.cx.run_until_parked();
            self.cx.executor().advance_clock(REFRESH_STEP);
        }
        self.cx.run_until_parked();
    }

    fn saved(&self) -> DatabaseDefinition {
        let document: Value = serde_json::from_str(&self.text(DATABASES)).unwrap();
        serde_json::from_value(document["databases"][0].clone()).unwrap()
    }
}
