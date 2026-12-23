use futures::FutureExt as _;
use gpui::{TestAppContext, point, px};

use super::page::{Drawn, EMPTY, PATH};
use crate::{
    canvas::editor::messages::{HostMessage, PageMessage},
    shell::Location,
};

const DRAWN: &str = "{\"type\":\"excalidraw\",\"elements\":[1]}";
const REDRAWN: &str = "{\"type\":\"excalidraw\",\"elements\":[1,2]}";

#[gpui::test]
fn a_canvas_is_dressed_and_loaded_once_its_page_is_ready(cx: &mut TestAppContext) {
    let mut drawn = Drawn::prepared(EMPTY, cx);
    assert_eq!(drawn.page().heard(), []);
    drawn.page().say(PageMessage::Ready);
    drawn.settle();
    let heard = drawn.page().heard();
    assert!(matches!(&heard[0], HostMessage::Look { look } if !look.dark));
    assert_eq!(heard[1], HostMessage::Language { code: "en".into() });
    let load = HostMessage::Load {
        revision: 1,
        text: EMPTY.into(),
        name: PATH.into(),
        hint_seen: false,
    };
    assert_eq!(heard.iter().filter(|message| **message == load).count(), 1);
    assert_eq!(drawn.space.text(PATH), EMPTY);
    assert!(!drawn.is_dirty(PATH));
}

#[gpui::test]
fn drawing_is_saved_after_a_pause_without_reloading(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.page().draw(DRAWN);
    drawn.space.cx.run_until_parked();
    assert!(drawn.is_dirty(PATH));
    assert_eq!(drawn.space.text(PATH), EMPTY);
    drawn.settle();
    assert_eq!(drawn.space.text(PATH), DRAWN);
    assert!(!drawn.is_dirty(PATH));
    drawn.page().draw(REDRAWN);
    drawn.settle();
    drawn.space.wait();
    assert_eq!(drawn.space.text(PATH), REDRAWN);
    assert_eq!(drawn.page().loads().len(), 1);
}

#[gpui::test]
fn an_outside_change_is_shown_in_place(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.space.save_elsewhere(PATH, DRAWN.into());
    drawn.settle();
    let loads = [(1, EMPTY.to_owned()), (2, DRAWN.to_owned())];
    assert_eq!(drawn.page().loads(), loads);
    assert_eq!(drawn.space.text(PATH), DRAWN);
}

#[gpui::test]
fn closing_or_quitting_saves_the_last_edits(cx: &mut TestAppContext) {
    let drawn = Drawn::open(EMPTY, cx);
    drawn.page().draw(DRAWN);
    drawn.space.cx.run_until_parked();
    let saves = drawn.space.context.saves.clone();
    let saved = drawn.space.cx.update(|_, cx| saves.flush(cx));
    drawn.space.cx.run_until_parked();
    assert_eq!(drawn.space.text(PATH), DRAWN);
    assert_eq!(saved.now_or_never().unwrap(), Ok(()));

    drawn.page().draw(REDRAWN);
    drawn.space.cx.run_until_parked();
    let navigation = drawn.space.context.navigation.clone();
    drawn.space.cx.update(|_, cx| {
        navigation.update(cx, |navigation, cx| {
            let tab = navigation.tabs().active_tab().unwrap().id;
            navigation.change(cx, |tabs| tabs.close(tab));
        });
    });
    drawn.space.cx.run_until_parked();
    assert_eq!(drawn.space.text(PATH), REDRAWN);
}

#[gpui::test]
fn a_renamed_canvas_keeps_saving_where_it_went(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.page().draw(DRAWN);
    let context = drawn.space.context.clone();
    let renamed = "Plans/Map.excalidraw";
    drawn.space.cx.run_until_parked();
    drawn.space.cx.update(|window, cx| {
        context.rename_path(PATH, "Map.excalidraw", window, cx, |_, _, _, _| {});
    });
    drawn.settle();
    assert_eq!(drawn.space.text(renamed), DRAWN);
    assert!(!context.absolute(PATH).exists());
    assert!(!drawn.is_dirty(renamed));
}

#[gpui::test]
fn a_dropped_note_lands_where_it_was_let_go(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    let page = drawn.space.cx.debug_bounds("canvas-page").unwrap();
    let place = point(px(120.), px(80.));
    drawn.space.drag("tree-row:Trip.md", page.origin + place);
    let heard = drawn.page().heard();
    let dropped = HostMessage::DropNote {
        path: "Trip.md".into(),
        x: 120.,
        y: 80.,
    };
    assert_eq!(heard.last(), Some(&dropped));
}

#[gpui::test]
fn links_open_notes_and_focus_reaches_the_page(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.space.click("canvas-page", 1);
    let active = HostMessage::Active { active: true };
    assert!(drawn.page().heard().contains(&active));
    drawn.page().say(PageMessage::OpenNote {
        path: "Trip.md".into(),
    });
    drawn.space.cx.run_until_parked();
    let navigation = drawn.space.context.navigation.clone();
    let shown = drawn.space.cx.read(|cx| navigation.read(cx).current());
    assert_eq!(shown, Some(Location::File("Trip.md".into())));
    let inactive = HostMessage::Active { active: false };
    assert_eq!(drawn.page().heard().last(), Some(&inactive));
}

#[gpui::test]
fn exported_pictures_are_saved_where_the_user_chooses(cx: &mut TestAppContext) {
    let drawn = Drawn::open(EMPTY, cx);
    drawn.page().say(PageMessage::Export {
        name: "Sketch.svg".into(),
        data: "PHN2Zy8+".into(),
    });
    drawn.space.cx.run_until_parked();
    let chosen = drawn.space.context.absolute("Sketch.svg");
    assert!(drawn.space.cx.did_prompt_for_new_path());
    drawn.space.cx.simulate_new_path_selection(|_| Some(chosen));
    drawn.space.cx.run_until_parked();
    assert_eq!(drawn.space.text("Sketch.svg"), "<svg/>");
}

#[gpui::test]
fn the_panning_hint_is_shown_until_something_is_drawn(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.page().say(PageMessage::Drawn);
    drawn.space.save_elsewhere(PATH, DRAWN.into());
    drawn.settle();
    let hints: Vec<bool> = drawn
        .page()
        .heard()
        .iter()
        .filter_map(|message| match message {
            HostMessage::Load { hint_seen, .. } => Some(*hint_seen),
            _ => None,
        })
        .collect();
    assert_eq!(hints, [false, true]);
    let core = drawn.space.app.core.clone();
    let state = glyph_core::api::interface_state_load(&core).unwrap();
    let space = drawn.space.context.space.to_string();
    assert_eq!(state.canvas_hint_seen_spaces, [space]);
}
