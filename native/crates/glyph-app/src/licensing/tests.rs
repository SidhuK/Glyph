use glyph_core::api::{LicenseMode, LicenseStatus};
use gpui::{AppContext as _, Focusable as _, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{Activation, License};
use crate::{
    commands::Command,
    settings::settings_in,
    shell::tests::{open_files, open_shell, run},
};

fn status(mode: LicenseMode) -> LicenseStatus {
    serde_json::from_value(json!({
        "mode": mode,
        "can_use_app": mode != LicenseMode::TrialExpired,
        "can_auto_update": false,
        "is_official_build": true,
        "purchase_url": "https://example.com/buy",
        "support_url": "https://example.com/help",
        "trial_remaining_seconds": 0,
    }))
    .unwrap()
}

fn set(mode: LicenseMode, cx: &mut VisualTestContext) {
    cx.update(|_, cx| License::set(status(mode), cx));
    cx.run_until_parked();
}

#[gpui::test]
fn an_ended_trial_locks_the_window_until_a_key_is_accepted(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_files(&[("a.md", "Hello")], &app, &shell, cx);
    run(Command::OpenSettings, cx);
    assert!(cx.update(|window, cx| settings_in(window, cx).is_some()));

    set(LicenseMode::TrialExpired, cx);
    assert!(cx.update(|window, cx| settings_in(window, cx).is_none()));
    let is_enabled = |command: Command, cx: &mut VisualTestContext| {
        cx.update(|window, cx| command.is_enabled(window, cx))
    };
    for command in [Command::OpenSettings, Command::NewTab, Command::OpenSpace] {
        assert!(!is_enabled(command, cx), "{}", command.id());
    }
    assert!(is_enabled(Command::BuyGlyphLicense, cx));
    run(Command::OpenSettings, cx);
    assert!(cx.update(|window, cx| settings_in(window, cx).is_none()));

    set(LicenseMode::Licensed, cx);
    assert!(is_enabled(Command::OpenSettings, cx));
    let has_focus = cx.update(|window, cx| shell.focus_handle(cx).is_focused(window));
    assert!(has_focus);
    assert!(shell.read_with(cx, |shell, _| {
        shell
            .context()
            .is_some_and(|open| open.space == context.space)
    }));
}

#[gpui::test]
fn a_missing_key_is_reported_without_asking_the_server(cx: &mut TestAppContext) {
    let (_app, _, cx) = open_shell(cx);
    let activation = cx.update(|window, cx| cx.new(|cx| Activation::new(window, cx)));
    cx.update(|window, cx| {
        activation.update(cx, |activation, cx| {
            activation
                .key()
                .clone()
                .update(cx, |key, cx| key.set_value("  ", window, cx));
            activation.activate(window, cx);
        });
    });
    activation.read_with(cx, |activation, _| {
        assert_eq!(activation.error().as_deref(), Some("Enter a license key."));
        assert!(!activation.is_working());
    });
}
