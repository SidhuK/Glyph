use std::{borrow::Cow, io::Read as _};

use flate2::read::GzDecoder;

use crate::assets::embedded;

pub struct PageFile {
    pub kind: &'static str,
    pub bytes: Cow<'static, [u8]>,
}

fn kind_of(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1 {
        "html" => "text/html",
        "js" => "text/javascript",
        "css" => "text/css",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => return None,
    })
}

fn unpacked(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut unpacked = Vec::new();
    GzDecoder::new(bytes)
        .read_to_end(&mut unpacked)
        .inspect_err(|error| tracing::error!(%error, "a file of the canvas page is broken"))
        .ok()?;
    Some(unpacked)
}

pub fn page_file(path: &str) -> Option<PageFile> {
    let path = path.trim_start_matches('/');
    let kind = kind_of(path)?;
    let plain = match path.strip_prefix("fonts/Geist/") {
        Some(font) => embedded(&format!("fonts/{font}")),
        None => embedded(&format!("canvas/{path}")),
    };
    let bytes = match plain {
        Some(bytes) => Cow::Borrowed(bytes),
        None => Cow::Owned(unpacked(embedded(&format!("canvas/{path}.gz"))?)?),
    };
    Some(PageFile { kind, bytes })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use regex::Regex;

    use super::*;

    fn names(text: &str, folder: &str) -> Vec<String> {
        text.split(['"', '`', '\''])
            .filter_map(|part| part.strip_prefix(folder))
            .filter(|name| name.ends_with(".js") || name.ends_with(".css"))
            .map(str::to_owned)
            .collect()
    }

    fn text(path: &str) -> String {
        let file = page_file(path).unwrap_or_else(|| panic!("{path} is missing"));
        String::from_utf8(file.bytes.into_owned()).unwrap()
    }

    #[test]
    fn the_page_ships_whole_and_without_network_access() {
        let page = text("/index.html").replace("&#39;", "'");
        assert!(page.contains("default-src 'none'"));
        assert!(!page.contains("http://") && !page.contains("https://"));
        let other_language = Regex::new("^([a-z]{2,3}-[A-Z]{2,3}|kaa)-[A-Z0-9]{8}-").unwrap();
        let mut waiting = names(&page, "./assets/");
        let mut seen = BTreeSet::new();
        while let Some(name) = waiting.pop() {
            let path = format!("/assets/{name}");
            let is_left_out = other_language.is_match(&name) && page_file(&path).is_none();
            if !is_left_out && seen.insert(name) {
                waiting.extend(names(&text(&path), "./"));
            }
        }
        assert!(seen.len() > 50, "{}", seen.len());
    }

    #[test]
    fn only_page_files_are_served() {
        assert_eq!(page_file("/index.html").unwrap().kind, "text/html");
        assert!(page_file("/fonts/Geist/Geist-Regular.ttf").is_some());
        for path in ["/", "/missing.js", "/../icons/x.svg", "/index.html.gz"] {
            assert!(page_file(path).is_none(), "{path}");
        }
    }
}
