use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use futures_util::{FutureExt, StreamExt};
use serde_json::json;

use super::install::install_into;
use super::service::download_ready;
use super::signature::verify;
use super::source::UpdateSource;
use super::{AvailableUpdate, ReadyUpdate};
use crate::events::CoreEvent;
use crate::settings::last_update_check;
use crate::settings::options::ReleaseChannel;
use crate::test_support::TestCore;

const PUBLIC_KEY: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
const SIGNATURE: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

struct Server {
    address: String,
    requests: Arc<AtomicUsize>,
}

fn serve(version: &str, file: &'static [u8]) -> Server {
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
    let requests = Arc::new(AtomicUsize::new(0));
    let seen = requests.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4_096];
            let length = stream.read(&mut request).unwrap();
            seen.fetch_add(1, Ordering::SeqCst);
            let is_file = request[..length].starts_with(b"GET /app.tar.gz");
            let body = if is_file { file } else { manifest.as_bytes() };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    Server { address, requests }
}

fn source(server: &Server) -> UpdateSource {
    UpdateSource {
        endpoint: format!("{}/latest.json", server.address),
        public_key: STANDARD.encode(PUBLIC_KEY),
        platforms: vec!["test".to_string()],
    }
}

#[test]
fn accepts_only_files_signed_with_the_release_key() {
    let (signature, key) = (STANDARD.encode(SIGNATURE), STANDARD.encode(PUBLIC_KEY));
    assert_eq!(verify(b"test", &signature, &key), Ok(()));
    assert!(verify(b"tess", &signature, &key).is_err());
    assert!(verify(b"test", "", &key).is_err());
    let glyph_key = UpdateSource::for_channel(ReleaseChannel::Stable).public_key;
    assert!(verify(b"test", &signature, &glyph_key).is_err());
}

#[test]
fn downloads_a_signed_update_once_per_channel() {
    let core = TestCore::new();
    let mut events = core.subscribe();
    let server = serve("9.0.0", b"test");
    let source = source(&server);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let download = || {
        runtime
            .block_on(download_ready(&core, ReleaseChannel::Stable, &source))
            .unwrap()
            .unwrap()
    };
    let update = download();
    assert_eq!(update.update.version, "9.0.0");
    assert_eq!(update.archive, b"test");
    assert!(last_update_check(&core).is_some());
    let again = download();
    assert!(Arc::ptr_eq(&update, &again));
    assert_eq!(server.requests.load(Ordering::SeqCst), 2);
    assert!(super::update_ready(&core).is_some());
    let event = events.next().now_or_never().flatten().unwrap();
    assert!(matches!(event.event, CoreEvent::UpdateReady(_)));
}

fn app_archive(entries: &[(&str, &str)]) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut archive = tar::Builder::new(encoder);
    for (path, text) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o755);
        archive
            .append_data(&mut header, path, text.as_bytes())
            .unwrap();
    }
    archive.into_inner().unwrap().finish().unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn plist(version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>CFBundleName</key>\n<string>Glyph</string>\n<key>CFBundleShortVersionString</key>\n<string>{version}</string>\n</dict></plist>\n"
    )
}

fn update_with(archive: Vec<u8>) -> ReadyUpdate {
    ReadyUpdate {
        update: AvailableUpdate {
            current_version: "1.0.0".into(),
            version: "1.1.0-alpha.2".into(),
            notes: None,
            published_at: None,
            url: String::new(),
            signature: String::new(),
        },
        archive,
    }
}

#[test]
fn replaces_the_app_and_leaves_nothing_behind() {
    let dir = std::env::temp_dir().join(format!("glyph-update-{}", uuid::Uuid::new_v4()));
    let app = dir.join("Glyph.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::create_dir_all(dir.join(".glyph-update-killed/new.app")).unwrap();
    std::fs::write(app.join("Contents/MacOS/glyph"), "old").unwrap();
    std::fs::write(app.join("Contents/stale"), "old").unwrap();
    let archive = |version| {
        app_archive(&[
            ("Glyph.app/Contents/MacOS/glyph", "new"),
            ("Glyph.app/Contents/Info.plist", &plist(version)),
        ])
    };
    let refused = [
        b"not an archive".to_vec(),
        app_archive(&[("Glyph.app/Contents/MacOS/glyph", "new")]),
        archive("0.9.0"),
        archive("1.0.0"),
        archive("1.2.0"),
    ];
    for archive in refused {
        assert!(install_into(&update_with(archive), &app).is_err());
        assert_eq!(read(&app.join("Contents/MacOS/glyph")), "old");
    }
    install_into(&update_with(archive("1.1.0-alpha.2")), &app).unwrap();
    assert_eq!(read(&app.join("Contents/MacOS/glyph")), "new");
    assert!(!app.join("Contents/stale").exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}
