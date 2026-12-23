use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use glyph_core::{
    api::{LicenseMode, LicenseStatus, UpdateSource, last_update_check},
    settings::{SettingsScope, app_settings::RELEASE_CHANNEL, setting_write, settings_load},
};
use gpui::TestAppContext;
use serde_json::json;

use super::*;
use crate::app::{apply_settings, testing::TestApp};

const PUBLIC_KEY: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
const SIGNATURE: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";
const SIGNED_FILE: &str = "test";
const WAITS: usize = 200;
const WAIT: Duration = Duration::from_millis(25);

fn serve(version: &str) -> UpdateSource {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let manifest = json!({
        "version": version,
        "platforms": { "test": {
            "url": format!("{address}/app.tar.gz"),
            "signature": STANDARD.encode(SIGNATURE),
        } },
    })
    .to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let length = stream.read(&mut request).unwrap();
            let is_file = request[..length].starts_with(b"GET /app.tar.gz");
            let body = if is_file { SIGNED_FILE } else { &manifest };
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
        }
    });
    UpdateSource {
        endpoint: format!("{address}/latest.json"),
        public_key: STANDARD.encode(PUBLIC_KEY),
        platforms: vec!["test".into()],
    }
}

fn unreachable() -> UpdateSource {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    UpdateSource {
        endpoint: format!("http://{address}/latest.json"),
        public_key: STANDARD.encode(PUBLIC_KEY),
        platforms: vec!["test".into()],
    }
}

fn start(source: UpdateSource, cx: &mut TestAppContext) -> TestApp {
    let app = TestApp::start_with_updates(Some(source), cx);
    cx.update(|cx| cx.global_mut::<Updater>().is_allowed = true);
    app
}

fn set_license(can_auto_update: bool, cx: &mut TestAppContext) {
    let status: LicenseStatus = serde_json::from_value(json!({
        "mode": LicenseMode::Licensed,
        "can_use_app": true,
        "can_auto_update": can_auto_update,
        "is_official_build": true,
        "purchase_url": "https://example.com/buy",
        "support_url": "https://example.com/help",
    }))
    .unwrap();
    cx.update(|cx| License::set(status, cx));
    cx.run_until_parked();
}

fn settle(cx: &mut TestAppContext) {
    for _ in 0..WAITS {
        cx.run_until_parked();
        if !cx.update(|cx| Updater::is_checking(cx)) {
            return;
        }
        std::thread::sleep(WAIT);
    }
    panic!("the update check did not finish");
}

#[gpui::test]
fn a_new_version_is_downloaded_at_launch(cx: &mut TestAppContext) {
    let app = start(serve("9.0.0"), cx);
    assert!(cx.update(|cx| !Updater::is_checking(cx)));
    set_license(true, cx);
    settle(cx);
    let version = cx.update(|cx| Updater::ready_version(cx));
    assert_eq!(version.as_deref(), Some("9.0.0"));
    assert_eq!(cx.update(|cx| Updater::outcome(cx)), None);
    assert!(last_update_check(&app.core).is_some());

    cx.update(Updater::check);
    settle(cx);
    let outcome = cx.update(|cx| Updater::outcome(cx));
    assert_eq!(outcome, Some(CheckOutcome::Ready("9.0.0".into())));

    setting_write(&app.core, &RELEASE_CHANNEL, &ReleaseChannel::Alpha).unwrap();
    let settings = settings_load(&app.core, &SettingsScope::Global);
    cx.update(|cx| apply_settings(settings, cx));
    cx.update(|cx| {
        assert_eq!(cx.global::<Updater>().channel, Some(ReleaseChannel::Alpha));
        assert_eq!(Updater::ready_version(cx), None);
    });
    settle(cx);
}

#[gpui::test]
fn community_builds_never_ask_the_server(cx: &mut TestAppContext) {
    let app = start(serve("9.0.0"), cx);
    set_license(false, cx);
    cx.update(Updater::check);
    settle(cx);
    assert_eq!(cx.update(|cx| Updater::ready_version(cx)), None);
    assert_eq!(last_update_check(&app.core), None);
}

#[gpui::test]
fn only_a_requested_check_reports_a_failure(cx: &mut TestAppContext) {
    let _app = start(unreachable(), cx);
    set_license(true, cx);
    settle(cx);
    assert_eq!(cx.update(|cx| Updater::outcome(cx)), None);
    cx.update(Updater::check);
    settle(cx);
    let outcome = cx.update(|cx| Updater::outcome(cx));
    assert!(matches!(outcome, Some(CheckOutcome::Failed(_))));
}
