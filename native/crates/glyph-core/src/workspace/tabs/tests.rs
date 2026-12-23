use super::super::split_layout::SplitEdge;
use super::super::{RestorableSession, PRIMARY_EDITOR_PANE_ID};
use super::*;

fn opened(paths: &[&str]) -> WorkspaceTabs {
    let mut tabs = WorkspaceTabs::default();
    for path in paths {
        assert!(tabs.open_file(path));
    }
    tabs
}

fn targets(tabs: &WorkspaceTabs) -> Vec<Option<&str>> {
    tabs.tabs().iter().map(|tab| tab.content.target()).collect()
}

#[test]
fn replaces_the_active_file_tab_instead_of_appending() {
    let mut tabs = opened(&["notes/first.md"]);
    assert_eq!(targets(&tabs), [Some("notes/first.md")]);
    tabs.open_file("notes/second.md");
    assert_eq!(targets(&tabs), [Some("notes/second.md")]);
    assert_eq!(tabs.active_target(), Some("notes/second.md"));
    assert!(!tabs.open_file("notes/photo.png"));
}

#[test]
fn fills_a_blank_tab_with_the_chosen_file() {
    let mut tabs = opened(&["notes/first.md"]);
    tabs.open_blank();
    assert_eq!(targets(&tabs), [Some("notes/first.md"), None]);
    tabs.open_file("notes/second.md");
    assert_eq!(
        targets(&tabs),
        [Some("notes/first.md"), Some("notes/second.md")]
    );
    assert_eq!(tabs.active_target(), Some("notes/second.md"));
}

#[test]
fn jumps_to_an_open_tab_and_leaves_the_blank_tab() {
    let mut tabs = opened(&["notes/first.md"]);
    tabs.open_blank();
    tabs.open_file("notes/second.md");
    tabs.open_blank();
    tabs.open_file("notes/first.md");
    assert_eq!(
        targets(&tabs),
        [Some("notes/first.md"), Some("notes/second.md"), None]
    );
    assert_eq!(tabs.active_target(), Some("notes/first.md"));
}

#[test]
fn pushes_note_history_in_the_same_tab() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md"]);
    assert!(tabs.can_go_back());
    assert!(!tabs.can_go_forward());
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
    assert!(!tabs.can_go_back());
    assert!(tabs.can_go_forward());
}

#[test]
fn supports_repeated_back_presses() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md", "notes/c.md"]);
    tabs.go_back();
    tabs.go_back();
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
    assert!(!tabs.can_go_back());
    assert!(tabs.can_go_forward());
}

#[test]
fn does_not_push_consecutive_duplicates() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md", "notes/b.md"]);
    assert!(tabs.can_go_back());
    assert!(!tabs.can_go_forward());
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
}

#[test]
fn truncates_forward_history_after_opening_from_a_back_state() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md", "notes/c.md"]);
    tabs.go_back();
    tabs.go_back();
    assert!(tabs.can_go_forward());
    tabs.open_file("notes/d.md");
    assert!(!tabs.can_go_forward());
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
}

#[test]
fn keeps_history_isolated_per_tab() {
    let mut tabs = opened(&["notes/a.md"]);
    tabs.open_blank();
    tabs.open_file("notes/b.md");
    let (first, second) = (tabs.tabs()[0].id, tabs.tabs()[1].id);
    tabs.activate(first);
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
    assert!(!tabs.can_go_back() && !tabs.can_go_forward());
    tabs.activate(second);
    assert_eq!(tabs.active_target(), Some("notes/b.md"));
    assert!(!tabs.can_go_back());
}

#[test]
fn keeps_the_other_tab_history_when_jumping_to_an_open_note() {
    let mut tabs = opened(&["notes/a.md"]);
    tabs.open_blank();
    tabs.open_file("notes/b.md");
    let second = tabs.active_tab_id().unwrap();
    tabs.open_file("notes/a.md");
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
    tabs.activate(second);
    assert_eq!(tabs.active_target(), Some("notes/b.md"));
    assert!(!tabs.can_go_back());
}

#[test]
fn ignores_special_tabs_for_history() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md"]);
    tabs.open_special("all-docs");
    assert_eq!(tabs.active_target(), Some("all-docs"));
    assert!(tabs.can_go_back());
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
}

#[test]
fn removes_tab_history_on_close() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md"]);
    tabs.close(tabs.active_tab().unwrap().id);
    assert!(tabs.tabs().is_empty());
    assert!(!tabs.can_go_back() && !tabs.can_go_forward());
}

#[test]
fn rewrites_history_entries_on_rename() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md"]);
    tabs.go_back();
    tabs.set_dirty("notes/a.md", true);
    tabs.rename_path("notes", "archive", true);
    assert_eq!(tabs.active_target(), Some("archive/a.md"));
    assert_eq!(
        tabs.active_tab().unwrap().renamed_from.as_deref(),
        Some("notes/a.md")
    );
    assert!(tabs.is_dirty("archive/a.md"));
    tabs.go_forward();
    assert_eq!(tabs.active_target(), Some("archive/b.md"));
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("archive/a.md"));
}

#[test]
fn prunes_history_entries_on_delete() {
    let mut tabs = opened(&["notes/a.md", "notes/b.md", "notes/c.md"]);
    tabs.remove_path("notes/b.md", false);
    assert!(!tabs.can_go_forward());
    tabs.go_back();
    assert_eq!(tabs.active_target(), Some("notes/a.md"));
}

#[test]
fn clears_history_when_replacing_a_blank_tab() {
    let mut tabs = opened(&["notes/a.md"]);
    tabs.open_blank();
    tabs.open_file("notes/b.md");
    assert!(!tabs.can_go_back() && !tabs.can_go_forward());
}

#[test]
fn keeps_pinned_tabs_open() {
    let mut tabs = opened(&["a.md"]);
    let pinned = tabs.active_tab_id().unwrap();
    tabs.toggle_pinned(pinned);
    tabs.open_file("b.md");
    assert_eq!(targets(&tabs), [Some("a.md"), Some("b.md")]);
    tabs.close(pinned);
    tabs.close_all();
    assert_eq!(targets(&tabs), [Some("a.md")]);
    assert_eq!(tabs.active_tab_id(), Some(pinned));
}

#[test]
fn leaves_a_blank_tab_when_a_deleted_folder_empties_a_pane() {
    let mut tabs = opened(&["notes/a.md"]);
    tabs.split_with_file(PRIMARY_EDITOR_PANE_ID, SplitEdge::Right, "keep.md");
    tabs.focus_pane(PRIMARY_EDITOR_PANE_ID);
    tabs.remove_path("notes", true);
    assert_eq!(targets(&tabs), [Some("keep.md"), None]);
    assert_eq!(tabs.focused_pane_id(), PRIMARY_EDITOR_PANE_ID);
    assert_eq!(tabs.active_target(), None);
}

#[test]
fn moves_tabs_between_panes_and_collapses_empty_ones() {
    let mut tabs = opened(&["a.md"]);
    let first = tabs.active_tab_id().unwrap();
    tabs.split_with_file(PRIMARY_EDITOR_PANE_ID, SplitEdge::Left, "b.md");
    let new_pane = tabs.focused_pane_id().to_string();
    assert_eq!(
        tabs.layout().pane_ids(),
        [new_pane.as_str(), PRIMARY_EDITOR_PANE_ID]
    );
    tabs.move_tab(first, &new_pane, TabDrop::Center);
    assert_eq!(tabs.layout().pane_ids(), [new_pane.as_str()]);
    assert_eq!(tabs.pane(&new_pane).tabs.len(), 2);
    tabs.move_tab(first, &new_pane, TabDrop::Edge(SplitEdge::Bottom));
    assert_eq!(tabs.panes().len(), 2);
    tabs.close(first);
    assert_eq!(tabs.layout().pane_ids(), [new_pane.as_str()]);
    assert_eq!(tabs.active_target(), Some("b.md"));
}

#[test]
fn cycles_and_reorders_tabs_in_a_pane() {
    let mut tabs = opened(&["a.md"]);
    tabs.open_blank();
    tabs.open_file("b.md");
    tabs.activate_next();
    assert_eq!(tabs.active_target(), Some("a.md"));
    tabs.activate_previous();
    assert_eq!(tabs.active_target(), Some("b.md"));
    assert!(tabs.activate_index(0));
    assert!(!tabs.activate_index(5));
    let ids: Vec<TabId> = tabs.tabs().iter().map(|tab| tab.id).collect();
    tabs.reorder(ids[0], ids[1]);
    assert_eq!(targets(&tabs), [Some("b.md"), Some("a.md")]);
}

#[test]
fn reports_each_newly_opened_file_once() {
    let mut tabs = opened(&["a.md"]);
    assert_eq!(tabs.take_opened_file().as_deref(), Some("a.md"));
    tabs.open_file("a.md");
    assert_eq!(tabs.take_opened_file(), None);
}

#[test]
fn restores_its_own_session_only_into_an_untouched_workspace() {
    let mut tabs = opened(&["a.md"]);
    tabs.split_with_file(PRIMARY_EDITOR_PANE_ID, SplitEdge::Right, "b.md");
    tabs.open_blank();
    tabs.open_special("tasks");
    tabs.focus_pane(PRIMARY_EDITOR_PANE_ID);
    let session = tabs.session();
    let restorable = RestorableSession {
        tabs: session.tabs.clone(),
        session,
        is_full: true,
    };
    let mut restored = WorkspaceTabs::default();
    assert!(restored.restore(&restorable));
    assert_eq!(targets(&restored), targets(&tabs));
    assert_eq!(restored.layout(), tabs.layout());
    assert_eq!(restored.active_target(), Some("a.md"));
    let right = restored.layout().pane_ids()[1].to_string();
    let active = restored.pane(&right).active_tab.unwrap();
    assert_eq!(active.content.target(), Some("tasks"));
    assert!(!restored.restore(&restorable));
}
