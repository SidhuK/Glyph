mod board;
mod table;

use glyph_core::{
    api::{DatabaseDefinition, setting_write},
    settings::app_settings::FOLIO_MODE,
};
use gpui::TestAppContext;
use serde_json::{Value, json};

use crate::{
    app::testing::TestApp,
    commands::Command,
    shell::{testing::OpenedSpace, tests::run},
};

const DATABASES: &str = ".glyph/databases.json";
const COLUMNS: [(&str, &str); 4] = [
    ("status", "status"),
    ("owner", "text"),
    ("done", "checkbox"),
    ("teams", "multi_select"),
];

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

fn open<'a>(layout: &str, cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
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
    let folio_off = |app: &TestApp| setting_write(&app.core, &FOLIO_MODE, &false).unwrap();
    let opened = OpenedSpace::prepared(&files, folio_off, cx);
    run(Command::OpenDatabases, opened.cx);
    opened
}

fn saved(opened: &OpenedSpace) -> DatabaseDefinition {
    let document: Value = serde_json::from_str(&opened.text(DATABASES)).unwrap();
    serde_json::from_value(document["databases"][0].clone()).unwrap()
}

#[gpui::test]
fn every_part_of_a_collection_has_a_name(cx: &mut TestAppContext) {
    let mut opened = open("table", cx);
    opened.hear(&["Tab: View", "Switch: Done"]);
    opened.click("cell-Work/First.md-property:teams", 2);
    opened.hear(&[]);
    opened.cx.simulate_keystrokes("escape");
    opened.click("display-options", 1);
    opened.hear(&["Button: Display"]);
}

#[gpui::test]
fn every_card_and_lane_has_a_name(cx: &mut TestAppContext) {
    let mut opened = open("board", cx);
    opened.hear(&["Button: First"]);
}
