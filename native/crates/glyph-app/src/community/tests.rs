use glyph_core::{
    api::SpaceEntry,
    community_invite::{CommunityAction, community_invite_claim, community_invite_state},
};
use gpui::{AppContext as _, TestAppContext, VisualTestContext, px, size};
use gpui_base::Root;
use gpui_component::WindowExt as _;

use super::Community;
use crate::{
    app::{settings, testing::TestApp},
    shell::Shell,
};

const LONG_AGO: i64 = 1_600_000_000_000;

fn start(cx: &mut TestAppContext, first_seen: Option<i64>) -> (TestApp, &mut VisualTestContext) {
    let app = TestApp::start(cx);
    if let Some(first_seen) = first_seen {
        assert_eq!(
            community_invite_claim(&app.core, "main", first_seen),
            Ok(false)
        );
    }
    let mut opened = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        opened = Some(shell.clone());
        Root::new(shell, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    let (shell, space) = (opened.unwrap(), app.space(&[("a.md", "")]));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&space, SpaceEntry::Open, window, cx);
        });
    });
    cx.run_until_parked();
    (app, cx)
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

#[gpui::test]
fn a_new_reader_is_not_invited(cx: &mut TestAppContext) {
    let (app, cx) = start(cx, None);
    assert!(!is_open(cx));
    assert!(community_invite_state(&app.core).first_seen_at.is_some());
}

#[gpui::test]
fn a_due_invite_opens_once_and_escape_closes_it(cx: &mut TestAppContext) {
    let (app, cx) = start(cx, Some(LONG_AGO));
    assert!(is_open(cx));
    assert_eq!(community_invite_state(&app.core).times_shown, 1);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_open(cx));
    assert!(cx.update(|_, cx| settings(cx).ui.community_invite));
}

#[gpui::test]
fn acting_is_remembered(cx: &mut TestAppContext) {
    let (app, cx) = start(cx, Some(LONG_AGO));
    cx.update(|window, cx| {
        let community = Community::shared(cx);
        community.update(cx, |community, cx| {
            community.act(CommunityAction::Starred, window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/SidhuK/Glyph")
    );
    assert!(community_invite_state(&app.core).starred);
    let is_done = cx.update(|_, cx| {
        let community = Community::shared(cx);
        community.read(cx).is_done(CommunityAction::Starred)
    });
    assert!(is_done);
}
