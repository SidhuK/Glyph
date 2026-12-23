use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use futures::{StreamExt as _, channel::mpsc::UnboundedReceiver};
use glyph_core::deeplink::is_glyph_deeplink;
use gpui::App;

use super::{links, note_window::open_note_file};
use crate::{app::quit, harness::Arguments, platform::SystemRequest, shell};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Opened {
    Link(String),
    File(PathBuf),
}

impl Opened {
    fn from_address(address: &str) -> Option<Self> {
        if is_glyph_deeplink(address) {
            return Some(Self::Link(address.to_owned()));
        }
        let file = url::Url::parse(address)
            .ok()
            .filter(|url| url.scheme() == "file")
            .and_then(|url| url.to_file_path().ok());
        if file.is_none() {
            tracing::warn!("ignored an address that Glyph cannot open");
        }
        file.map(Self::File)
    }

    fn from_argument(argument: &OsString, folder: &Path) -> Self {
        match argument.to_str() {
            Some(link) if is_glyph_deeplink(link) => Self::Link(link.to_owned()),
            _ => Self::File(folder.join(argument)),
        }
    }

    fn open(self, cx: &mut App) {
        match self {
            Self::Link(link) => links::follow(link, cx),
            Self::File(path) => open_note_file(path, cx),
        }
    }
}

fn from_system(request: SystemRequest, cx: &mut App) -> Vec<Opened> {
    match request {
        SystemRequest::Open(addresses) => addresses
            .iter()
            .filter_map(|address| Opened::from_address(address))
            .collect(),
        SystemRequest::Quit => {
            quit(cx);
            Vec::new()
        }
    }
}

pub fn follow_request(request: SystemRequest, cx: &mut App) {
    for opened in from_system(request, cx) {
        opened.open(cx);
    }
}

fn needs_main_window(opened: &[Opened]) -> bool {
    let is_link = |opened: &Opened| matches!(opened, Opened::Link(_));
    opened.is_empty() || opened.iter().any(is_link)
}

pub fn start(arguments: Arguments, mut requests: UnboundedReceiver<SystemRequest>, cx: &mut App) {
    let folder = std::env::current_dir().unwrap_or_else(|error| {
        tracing::warn!(%error, "relative paths start at the root folder");
        PathBuf::from("/")
    });
    let mut opened: Vec<Opened> = arguments
        .open
        .iter()
        .map(|argument| Opened::from_argument(argument, &folder))
        .collect();
    while let Ok(request) = requests.try_recv() {
        opened.extend(from_system(request, cx));
    }
    if arguments.space.is_some() || needs_main_window(&opened) {
        drop(shell::open_main_window(arguments.space, cx));
    }
    for opened in opened {
        opened.open(cx);
    }
    cx.spawn(async move |cx| {
        while let Some(request) = requests.next().await {
            cx.update(|cx| follow_request(request, cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_links_are_told_apart() {
        let file = |path: &str| Opened::File(path.into());
        let link = || Opened::Link("glyph://open/space?space=/a".into());
        let read = |address| Opened::from_address(address);
        assert_eq!(read("file:///a/b%20c.md"), Some(file("/a/b c.md")));
        assert_eq!(read("glyph://open/space?space=/a"), Some(link()));
        for refused in [
            "https://example.com/a.md",
            "javascript:alert(1)",
            "a.md",
            "",
        ] {
            assert_eq!(read(refused), None, "{refused}");
        }
        let argument = |text: &str| Opened::from_argument(&text.into(), Path::new("/notes"));
        assert_eq!(argument("a.md"), file("/notes/a.md"));
        assert_eq!(argument("/b/a.md"), file("/b/a.md"));
        assert_eq!(argument("glyph://open/space?space=/a"), link());
    }

    #[test]
    fn a_file_opens_without_the_main_window() {
        let file = Opened::File("/a.md".into());
        let link = Opened::Link("glyph://x".into());
        assert!(needs_main_window(&[]));
        assert!(!needs_main_window(std::slice::from_ref(&file)));
        assert!(needs_main_window(&[file, link]));
    }
}
