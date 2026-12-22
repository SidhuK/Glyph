use std::collections::BTreeMap;
use std::sync::Arc;

use super::board::{board_lanes, row_groups, BoardLane, LaneState, EMPTY_LANE_ID};
use super::board_order::{move_card, move_lane, order_lanes, CardMove, CardOrder};
use super::columns::columns_with_available_properties;
use super::types::{DatabaseCellValue, DatabaseColumn, DatabasePropertyOption, DatabaseRow};

fn property(key: &str, kind: &str) -> DatabasePropertyOption {
    DatabasePropertyOption {
        key: key.to_string(),
        kind: kind.to_string(),
        count: 1,
    }
}

fn status() -> DatabaseColumn {
    DatabaseColumn::for_property(&property("status", "status"))
}

fn checkbox() -> DatabaseColumn {
    DatabaseColumn::for_property(&property("done", "checkbox"))
}

fn built_in(id: &str) -> DatabaseColumn {
    DatabaseColumn {
        id: id.to_string(),
        column_type: id.to_string(),
        property_key: None,
        property_kind: None,
        ..status()
    }
}

fn row(title: &str, day: u32, tags: &[&str]) -> DatabaseRow {
    DatabaseRow {
        note_path: format!("Projects/{title}.md"),
        title: title.to_string(),
        folder: "Projects".to_string(),
        created: "2024-01-01T00:00:00Z".to_string(),
        updated: format!("2024-01-0{day}T00:00:00Z"),
        preview: String::new(),
        tags: strings(tags),
        linked_notes: Vec::new(),
        properties: BTreeMap::new(),
    }
}

fn with(mut row: DatabaseRow, key: &str, value: DatabaseCellValue) -> DatabaseRow {
    row.properties.insert(key.to_string(), value);
    row
}

fn one() -> DatabaseRow {
    let value = DatabaseCellValue::text("status", "Backlog");
    with(row("One", 2, &[]), "status", value)
}

fn two() -> DatabaseRow {
    let row = row("Two", 3, &["#swift", "#ios"]);
    let row = with(row, "status", DatabaseCellValue::text("status", "Doing"));
    with(row, "done", DatabaseCellValue::checkbox(Some(true)))
}

fn three() -> DatabaseRow {
    row("Three", 2, &[])
}

fn shared(rows: impl IntoIterator<Item = DatabaseRow>) -> Vec<Arc<DatabaseRow>> {
    rows.into_iter().map(Arc::new).collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn labels(lanes: &[BoardLane]) -> Vec<&str> {
    lanes.iter().map(|lane| lane.label.as_str()).collect()
}

fn lanes(column: &DatabaseColumn) -> Vec<BoardLane> {
    board_lanes(&shared([one(), two(), three()]), column, &[])
}

fn available() -> [DatabasePropertyOption; 3] {
    [
        property("status", "status"),
        property("published", "date"),
        property("source", "url"),
    ]
}

#[test]
fn finds_compatible_board_grouping_columns() {
    let columns = [built_in("title"), status(), checkbox(), built_in("tags")];
    let ids: Vec<&str> = columns
        .iter()
        .filter(|column| column.can_group_board())
        .map(|column| column.id.as_str())
        .collect();
    assert_eq!(ids, ["property:status", "property:done", "tags"]);
}

#[test]
fn table_groups_include_properties_without_visible_columns() {
    let columns = columns_with_available_properties(&[built_in("tags")], &available());
    let groups: Vec<(&str, bool)> = columns
        .iter()
        .filter(|column| column.can_group_table())
        .map(|column| (column.id.as_str(), column.visible))
        .collect();
    assert_eq!(
        groups,
        [
            ("tags", true),
            ("property:status", false),
            ("property:published", false),
            ("property:source", false)
        ]
    );
}

#[test]
fn board_groups_include_only_lane_friendly_properties() {
    let columns = columns_with_available_properties(&[built_in("tags")], &available());
    let ids: Vec<&str> = columns
        .iter()
        .filter(|column| column.can_group_board())
        .map(|column| column.id.as_str())
        .collect();
    assert_eq!(ids, ["tags", "property:status"]);
}

#[test]
fn creates_lanes_from_the_current_property_values() {
    let lanes = lanes(&status());
    assert_eq!(labels(&lanes), ["Backlog", "In progress", "No status yet"]);
    assert_eq!(lanes[0].rows[0].title, "One");
    assert_eq!(lanes[2].id, EMPTY_LANE_ID);
}

#[test]
fn configured_lanes_stay_when_they_are_empty() {
    let configured = strings(&["Done", EMPTY_LANE_ID, "Canceled"]);
    let lanes = board_lanes(&shared([one()]), &status(), &configured);
    assert_eq!(
        labels(&lanes),
        ["Done", "Canceled", "Backlog", "No status yet"]
    );
    assert_eq!(lanes[0].state, LaneState::Done);
    assert_eq!(lanes[1].state, LaneState::Archived);
}

#[test]
fn sorts_cards_by_most_recently_updated_first() {
    let copy = |name: &str, day: u32| DatabaseRow {
        note_path: name.to_string(),
        updated: format!("2024-01-0{day}T00:00:00Z"),
        ..one()
    };
    let rows = shared([
        copy("undated.md", 0),
        copy("Older.md", 2),
        copy("Newer.md", 4),
    ]);
    let lanes = board_lanes(&rows, &status(), &[]);
    let paths: Vec<&str> = lanes[0]
        .rows
        .iter()
        .map(|row| row.note_path.as_str())
        .collect();
    assert_eq!(paths, ["Newer.md", "Older.md", "undated.md"]);
}

#[test]
fn creates_multiple_lanes_from_tag_values() {
    let tags = built_in("tags");
    assert_eq!(labels(&lanes(&tags)), ["swift", "ios", "No tags yet"]);
    assert_eq!(tags.lane_ids(&two()), ["swift", "ios"]);
    assert_eq!(tags.first_lane_id(&two()), "swift");
}

#[test]
fn groups_rows_while_preserving_their_order() {
    let groups = row_groups(&shared([two(), one(), three()]), &status());
    let summary: Vec<(&str, &str)> = groups
        .iter()
        .map(|group| (group.label.as_str(), group.rows[0].title.as_str()))
        .collect();
    assert_eq!(
        summary,
        [
            ("Backlog", "One"),
            ("In progress", "Two"),
            ("No status yet", "Three")
        ]
    );
}

#[test]
fn priority_groups_run_from_urgent_to_custom() {
    let column = DatabaseColumn::for_property(&property("priority", "priority"));
    let rows = ["no", "zeta", "urgent", "low", "alpha"].map(|value| {
        with(
            three(),
            "priority",
            DatabaseCellValue::text("priority", value),
        )
    });
    let groups = row_groups(&shared(rows.into_iter().chain([three()])), &column);
    let labels: Vec<&str> = groups.iter().map(|group| group.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Urgent", "Low", "No", "alpha", "zeta", "No priority yet"]
    );
}

#[test]
fn groups_multi_value_rows_into_only_their_first_group() {
    let groups = row_groups(&shared([two()]), &built_in("tags"));
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].id, "swift");
}

#[test]
fn creates_stable_checkbox_lanes_including_blank_values() {
    let lanes = lanes(&checkbox());
    assert_eq!(labels(&lanes), ["Unchecked", "Checked", "Not set yet"]);
    assert_eq!(lanes[1].rows[0].title, "Two");
}

#[test]
fn preserves_existing_lane_order_when_rows_refresh() {
    let lanes = ["done", "backlog", EMPTY_LANE_ID, "review"].map(|id| BoardLane {
        id: id.to_string(),
        label: id.to_string(),
        rows: Vec::new(),
        state: LaneState::Open,
    });
    let ordered = order_lanes(lanes.to_vec(), &strings(&["backlog", "done"]));
    assert_eq!(
        labels(&ordered),
        ["backlog", "done", "review", EMPTY_LANE_ID]
    );
}

#[test]
fn moves_lanes_while_keeping_no_value_last() {
    let shown = strings(&["backlog", "doing", "review", EMPTY_LANE_ID]);
    assert_eq!(
        move_lane(&shown, "review", 0, &[]),
        ["review", "backlog", "doing"]
    );
    assert_eq!(
        move_lane(&shown, "backlog", 2, &[]),
        ["doing", "review", "backlog"]
    );
    assert_eq!(
        move_lane(
            &strings(&["doing", "review", "done", EMPTY_LANE_ID]),
            "done",
            0,
            &strings(&["backlog", "doing", "blocked", "review", "done"]),
        ),
        ["backlog", "done", "blocked", "doing", "review"]
    );
}

fn order(entries: &[(&str, &[&str])]) -> CardOrder {
    entries
        .iter()
        .map(|(lane, paths)| (lane.to_string(), strings(paths)))
        .collect()
}

#[test]
fn moves_cards_without_removing_unrelated_lanes() {
    let current = order(&[
        ("swift", &["One.md", "Two.md"]),
        ("ios", &["Two.md", "Three.md"]),
        ("project", &["Three.md", "Two.md"]),
    ]);
    let moved = move_card(
        &current,
        &current,
        &CardMove {
            note_path: "Two.md",
            target_lane: "project",
            before_note: Some("Three.md"),
            source_lanes: Some(&strings(&["swift"])),
        },
    );
    assert_eq!(
        moved,
        order(&[
            ("swift", &["One.md"]),
            ("ios", &["Two.md", "Three.md"]),
            ("project", &["Two.md", "Three.md"]),
        ])
    );
}

#[test]
fn cards_that_are_not_loaded_keep_their_place() {
    let saved = order(&[("todo", &["Hidden.md", "One.md"]), ("done", &["Gone.md"])]);
    let loaded = order(&[("todo", &["One.md", "New.md"]), ("doing", &[])]);
    let moved = move_card(
        &saved,
        &loaded,
        &CardMove {
            note_path: "One.md",
            target_lane: "doing",
            before_note: None,
            source_lanes: None,
        },
    );
    assert_eq!(
        moved,
        order(&[
            ("todo", &["Hidden.md", "New.md"]),
            ("done", &["Gone.md"]),
            ("doing", &["One.md"]),
        ])
    );
}

#[test]
fn creates_update_payloads_for_the_target_lane() {
    assert_eq!(
        status().lane_value("Review"),
        DatabaseCellValue::text("status", "In review")
    );
    assert_eq!(
        checkbox().lane_value("true"),
        DatabaseCellValue::checkbox(Some(true))
    );
    assert_eq!(
        built_in("tags").value_after_drop(&two(), EMPTY_LANE_ID, None),
        DatabaseCellValue::list("tags", Vec::new())
    );
}

#[test]
fn adds_missing_tag_values_and_preserves_memberships() {
    assert_eq!(
        status().value_after_drop(&three(), "In Progress", None),
        DatabaseCellValue::text("status", "In progress")
    );
    let dropped = |row: DatabaseRow, lane: &str, source: Option<&str>| {
        built_in("tags")
            .value_after_drop(&row, lane, source)
            .value_list
    };
    assert_eq!(dropped(three(), "#project", None), ["project"]);
    assert_eq!(
        dropped(two(), "#project", None),
        ["swift", "ios", "project"]
    );
    assert_eq!(
        dropped(two(), "#project", Some("#swift")),
        ["swift", "ios", "project"]
    );
    assert_eq!(dropped(three(), "#Daily Notes", None), ["daily-notes"]);
    assert_eq!(dropped(three(), "日本語", None), ["日本語"]);
}

#[test]
fn normalizes_mixed_raw_and_normalized_tag_lanes() {
    let tags = built_in("tags");
    let mixed = row("Four", 3, &["#swift", "ios"]);
    let lanes = board_lanes(
        &shared([mixed.clone(), row("Five", 2, &["swift"])]),
        &tags,
        &[],
    );
    let ids: Vec<&str> = lanes.iter().map(|lane| lane.id.as_str()).collect();
    assert_eq!(ids, ["swift", "ios", EMPTY_LANE_ID]);
    assert_eq!(lanes[0].rows.len(), 2);
    assert!(tags.lane_ids(&mixed).contains(&"swift".to_string()));
    assert!(!tags.lane_ids(&mixed).contains(&"#swift".to_string()));
}
