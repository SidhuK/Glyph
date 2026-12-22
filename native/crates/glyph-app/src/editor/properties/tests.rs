use std::{cell::RefCell, rc::Rc};

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_base::Root;

use super::{PropertiesEvent, PropertiesPanel, edit::Part, panel::PanelView};
use crate::app::testing::TestApp;

const BLOCK: &str = "---\n# kept\ntitle: Old\nstatus: todo\ntags: [one]\nnested:\n  a: 1\n---\n";

type Written = Rc<RefCell<Vec<String>>>;

struct Opened<'a> {
    _app: TestApp,
    panel: Entity<PropertiesPanel>,
    written: Written,
    cx: &'a mut VisualTestContext,
}

fn open<'a>(block: &str, cx: &'a mut TestAppContext) -> Opened<'a> {
    let app = TestApp::start(cx);
    let mut held = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| PropertiesPanel::new(None, block, cx));
        held = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    let panel = held.unwrap();
    let written = Written::default();
    let kept = written.clone();
    cx.update(|_, cx| {
        cx.subscribe(&panel, move |_, event, _| {
            if let PropertiesEvent::Changed(block) = event {
                kept.borrow_mut().push(block.clone());
            }
        })
        .detach();
    });
    Opened {
        _app: app,
        panel,
        written,
        cx,
    }
}

fn id_of(panel: &Entity<PropertiesPanel>, key: &str, cx: &VisualTestContext) -> usize {
    panel.read_with(cx, |panel, _| {
        let row = panel.rows.iter().find(|row| row.property.key == key);
        row.map(|row| row.id).unwrap_or_default()
    })
}

#[gpui::test]
fn typing_a_value_changes_only_its_line(cx: &mut TestAppContext) {
    let Opened {
        _app,
        panel,
        written,
        cx,
    } = open(BLOCK, cx);
    let title = id_of(&panel, "title", cx);
    panel.update_in(cx, |panel, window, cx| panel.edit_text(title, window, cx));
    cx.simulate_input("!");
    cx.simulate_keystrokes("enter");
    let last = written.borrow().last().cloned();
    assert_eq!(last.as_deref(), Some(BLOCK.replace("Old", "Old!").as_str()));
    assert!(panel.read_with(cx, |panel, _| panel.editing.is_none()));
}

#[gpui::test]
fn escape_puts_the_old_value_back(cx: &mut TestAppContext) {
    let Opened {
        _app,
        panel,
        written,
        cx,
    } = open(BLOCK, cx);
    let title = id_of(&panel, "title", cx);
    panel.update_in(cx, |panel, window, cx| panel.edit_text(title, window, cx));
    cx.simulate_input("er");
    cx.simulate_keystrokes("escape");
    assert_eq!(written.borrow().last().map(String::as_str), Some(BLOCK));
}

#[gpui::test]
fn commas_and_enter_add_tags_and_backspace_takes_one_away(cx: &mut TestAppContext) {
    let Opened {
        _app,
        panel,
        written,
        cx,
    } = open(BLOCK, cx);
    let tags = id_of(&panel, "tags", cx);
    panel.update_in(cx, |panel, window, cx| panel.edit_tag(tags, window, cx));
    cx.simulate_input("two,");
    cx.simulate_input("three");
    cx.simulate_keystrokes("enter backspace");
    let blocks = written.borrow().clone();
    let expected = |tags: &str| BLOCK.replace("[one]", tags);
    assert_eq!(
        blocks,
        [
            expected("[one, two]"),
            expected("[one, two, three]"),
            expected("[one, two]")
        ]
    );
}

#[gpui::test]
fn a_new_row_is_written_once_it_has_a_name(cx: &mut TestAppContext) {
    let Opened {
        _app,
        panel,
        written,
        cx,
    } = open(BLOCK, cx);
    panel.update_in(cx, |panel, window, cx| panel.add(window, cx));
    assert!(written.borrow().is_empty());
    cx.simulate_input("area");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("home");
    cx.simulate_keystrokes("enter");
    let last = written.borrow().last().cloned().unwrap_or_default();
    assert_eq!(last, BLOCK.replace("  a: 1\n", "  a: 1\narea: home\n"));
}

#[gpui::test]
fn a_name_that_is_taken_is_refused(cx: &mut TestAppContext) {
    let Opened {
        _app,
        panel,
        written,
        cx,
    } = open(BLOCK, cx);
    let title = id_of(&panel, "title", cx);
    panel.update_in(cx, |panel, window, cx| {
        panel.rename(title, "Status", window, cx)
    });
    assert!(written.borrow().is_empty());
    assert_eq!(id_of(&panel, "title", cx), title);
}

#[gpui::test]
fn broken_front_matter_is_shown_as_text(cx: &mut TestAppContext) {
    let Opened {
        _app, panel, cx, ..
    } = open("---\na: [1\n---\n", cx);
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.view, PanelView::Raw);
        assert!(!panel.can_list());
    });
}

#[gpui::test]
fn an_outside_change_keeps_the_open_field(cx: &mut TestAppContext) {
    let Opened {
        _app, panel, cx, ..
    } = open(BLOCK, cx);
    let title = id_of(&panel, "title", cx);
    panel.update_in(cx, |panel, window, cx| {
        panel.edit_text(title, window, cx);
        panel.set_block(&BLOCK.replace("todo", "done"), cx);
    });
    assert!(panel.read_with(cx, |panel, _| panel.editing(title, Part::Text).is_some()));
}
