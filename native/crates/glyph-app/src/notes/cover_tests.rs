use std::{
    io::{Cursor, Read as _, Write as _},
    net::TcpListener,
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use gpui::{AppContext as _, Entity, ImageSource, TestAppContext};
use image::{ImageFormat, RgbImage};

use super::{Cover, Covers};
use crate::{app::testing::TestApp, web_picture::fetch_picture};

const PAUSE: Duration = Duration::from_millis(5);
const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><rect width='9' height='9'/></svg>";

struct WebServer {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let picture = RgbImage::new(width, height);
    picture.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn answer(path: &str) -> (&'static str, &'static str, Vec<u8>) {
    match path {
        "/photo.png" => ("200 OK", "Content-Type: image/png", png(300, 200)),
        "/drawing" => ("200 OK", "Content-Type: image/svg+xml", SVG.into()),
        "/moved.png" => ("302 Found", "Location: /photo.png", Vec::new()),
        "/loop.png" => ("302 Found", "Location: /loop.png", Vec::new()),
        "/page.png" => ("200 OK", "Content-Type: text/html", b"<svg/>".to_vec()),
        "/broken.png" => ("200 OK", "Content-Type: image/png", b"nothing".to_vec()),
        _ => ("404 Not Found", "Content-Type: image/png", Vec::new()),
    }
}

impl WebServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                let (status, header, body) = answer(&path);
                heard.lock().unwrap().push(path);
                let length = body.len();
                let head = format!(
                    "HTTP/1.1 {status}\r\n{header}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        Self { address, asked }
    }

    fn cover(&self, path: &str) -> Cover {
        Cover::at(&format!("{}{path}", self.address)).unwrap()
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn size_of(covers: &Entity<Covers>, cover: &Cover, cx: &mut TestAppContext) -> Option<(i32, i32)> {
    cx.executor().allow_parking();
    loop {
        let shown = covers.update(cx, |covers, cx| covers.picture(cover, cx));
        if let Some(ImageSource::Render(image)) = shown {
            let size = image.size(0);
            return Some((size.width.into(), size.height.into()));
        }
        if covers.read_with(cx, |covers, _| covers.has_failed(cover)) {
            return None;
        }
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
    }
}

#[gpui::test]
fn covers_from_the_web_are_fetched_once_and_drawn(cx: &mut TestAppContext) {
    let _app = TestApp::start(cx);
    let server = WebServer::start();
    let covers = cx.new(|cx| Covers::new(50., 50., cx).reaching_anywhere());
    assert_eq!(
        size_of(&covers, &server.cover("/photo.png"), cx),
        Some((100, 100))
    );
    assert_eq!(
        size_of(&covers, &server.cover("/photo.png"), cx),
        Some((100, 100))
    );
    assert_eq!(server.asked(), ["/photo.png"]);
    assert_eq!(
        size_of(&covers, &server.cover("/moved.png"), cx),
        Some((100, 100))
    );
    assert_eq!(
        size_of(&covers, &server.cover("/drawing"), cx),
        Some((200, 100))
    );
    for path in ["/page.png", "/broken.png", "/missing.png", "/loop.png"] {
        assert_eq!(size_of(&covers, &server.cover(path), cx), None, "{path}");
    }
}

#[gpui::test]
fn covers_never_reach_this_computer_or_its_network(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let server = WebServer::start();
    let covers = cx.new(|cx| Covers::new(50., 50., cx));
    assert_eq!(size_of(&covers, &server.cover("/photo.png"), cx), None);
    for address in [
        "http://localhost/a.png",
        "http://[::1]/a.png",
        "http://169.254.169.254/a.png",
        "http://192.168.1.1/a.png",
    ] {
        assert_eq!(
            fetch_picture(&app.core, address),
            Err("forbidden host".into())
        );
    }
    assert!(server.asked().is_empty());
}

#[gpui::test]
fn inline_and_oversized_covers_are_told_apart(cx: &mut TestAppContext) {
    let _app = TestApp::start(cx);
    let covers = cx.new(|cx| Covers::new(50., 50., cx));
    let inline = |bytes: Vec<u8>| {
        let data = BASE64_STANDARD.encode(bytes);
        Cover::at(&format!("data:image/png;base64,{data}")).unwrap()
    };
    assert_eq!(size_of(&covers, &inline(png(40, 30)), cx), Some((40, 30)));
    let mut huge = png(1, 1);
    huge[16..24].copy_from_slice(&[0, 1, 0, 0, 0, 1, 0, 0]);
    assert_eq!(size_of(&covers, &inline(huge), cx), None);
    assert_eq!(Cover::at("blob:abc"), None);
    assert_eq!(Cover::at("file:///etc/passwd"), None);
}

#[gpui::test]
fn a_drawing_in_the_space_is_drawn_like_any_other_cover(cx: &mut TestAppContext) {
    let _app = TestApp::start(cx);
    let covers = cx.new(|cx| Covers::new(50., 50., cx));
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("cover.SVG");
    std::fs::write(&path, format!("\u{feff} {SVG}")).unwrap();
    let cover = Cover::File {
        path: path.into(),
        modified: None,
    };
    assert_eq!(size_of(&covers, &cover, cx), Some((200, 100)));
}
