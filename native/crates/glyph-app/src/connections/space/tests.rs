use gpui::{AppContext as _, Entity, Modifiers, SharedString, TestAppContext};

use super::view::SpaceView;
use crate::{
    commands::{Command, dispatch},
    shell::{Section, testing::OpenedSpace},
};

const NOTES: &[(&str, &str)] = &[
    ("Hub.md", "# Hub\n\n[[Near]] and [[Middle]]\n"),
    ("Near.md", "# Near\n"),
    ("Middle.md", "# Middle\n\n[[End]]\n"),
    ("End.md", "# End\n"),
    ("Alone.md", "# Alone\n"),
];

fn open<'a>(notes: &[(&str, &str)], cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let mut space = OpenedSpace::with(notes, cx);
    space.wait();
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.open_section(Section::Connections, cx));
    space.wait();
    space
}

fn view(space: &mut OpenedSpace) -> Entity<SpaceView> {
    let context = space.context.clone();
    let view = space
        .cx
        .update(|window, cx| cx.new(|cx| SpaceView::new(&context, window, cx)));
    space.wait();
    view
}

fn click(space: &mut OpenedSpace, view: &Entity<SpaceView>, note: &str) {
    view.update_in(space.cx, |view, window, cx| {
        let node = view.graph(cx).position(note).unwrap();
        view.clicked(node, Modifiers::default(), window, cx);
    });
    space.cx.run_until_parked();
}

fn opened(space: &mut OpenedSpace) -> Option<SharedString> {
    let navigation = space.context.navigation.clone();
    space.cx.read(|cx| {
        let location = navigation.read(cx).current();
        location.and_then(|location| location.file().cloned())
    })
}

#[gpui::test]
fn a_click_selects_a_note_and_the_card_opens_it(cx: &mut TestAppContext) {
    let mut space = open(NOTES, cx);
    assert!(space.is_shown("connections-graph") && space.is_shown("connections-legend"));
    let view = view(&mut space);
    click(&mut space, &view, "Middle.md");
    assert_eq!(opened(&mut space), None);
    view.update_in(space.cx, |view, window, cx| view.open_selected(window, cx));
    space.cx.run_until_parked();
    assert_eq!(opened(&mut space).as_deref(), Some("Middle.md"));
}

#[gpui::test]
fn a_path_runs_through_the_notes_between_its_ends(cx: &mut TestAppContext) {
    let mut space = open(NOTES, cx);
    let view = view(&mut space);
    view.update(space.cx, |view, cx| view.set_path_mode(true, cx));
    click(&mut space, &view, "Hub.md");
    click(&mut space, &view, "End.md");
    assert_eq!(opened(&mut space), None);
    let ids = view.read_with(space.cx, |view, cx| {
        let graph = view.graph(cx);
        let steps = view.route.steps(&graph).unwrap();
        let ids = steps.into_iter().map(|node| graph.nodes[node].id.clone());
        ids.collect::<Vec<_>>()
    });
    assert_eq!(ids, ["Hub.md", "Middle.md", "End.md"]);
}

#[gpui::test]
fn a_space_without_links_says_so(cx: &mut TestAppContext) {
    let mut space = open(&[("One.md", "one\n"), ("Two.md", "two\n")], cx);
    assert!(space.is_shown("connections-empty"));
    space.save_elsewhere("One.md", "[[Two]]\n".into());
    assert!(space.is_shown("connections-legend"));
}

#[gpui::test]
fn the_connections_of_one_note_open_in_a_dialog(cx: &mut TestAppContext) {
    let mut space = OpenedSpace::with(NOTES, cx);
    space.wait();
    let context = space.context.clone();
    space.cx.update(|window, cx| {
        window.activate_window();
        context.open(crate::shell::Location::File("Hub.md".into()), cx);
    });
    space.wait();
    space
        .cx
        .update(|_, cx| dispatch(Command::OpenLocalConnections, cx))
        .unwrap();
    space.wait();
    assert!(space.is_shown("local-connections"));
    space.click("close-connections", 1);
    space.wait();
    assert!(!space.is_shown("local-connections"));
}
