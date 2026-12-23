mod page;
mod safety;
mod word;

use std::io::Read as _;

use flate2::read::DeflateDecoder;

use super::{
    docx_bytes, print_html, ExportDocument, ExportPicture, PictureFormat, PictureSource, Pictures,
};

fn document(markdown: &str) -> ExportDocument {
    ExportDocument::read(markdown, "Notes/My note.md").unwrap()
}

fn picture(format: PictureFormat, width: f32, height: f32) -> ExportPicture {
    ExportPicture {
        format,
        bytes: b"picture".to_vec(),
        width,
        height,
        below_baseline: 0.,
    }
}

fn drawn(document: &ExportDocument) -> Pictures {
    let sources = document.picture_sources().into_iter();
    let known = |source: &PictureSource| !matches!(source, PictureSource::File { href, .. } if href.contains("missing"));
    let one = |source| (source, picture(PictureFormat::Png, 2000., 1000.));
    sources.filter(known).map(one).collect()
}

fn main_part(html: &str) -> &str {
    let (_, body) = html.split_once("<main class=\"glyph-print\">\n").unwrap();
    body.split_once("\n</main>").unwrap().0
}

fn printed(markdown: &str) -> String {
    let document = document(markdown);
    main_part(&print_html(&document, &drawn(&document))).to_owned()
}

fn unzipped(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let two = |at: usize| usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let mut files = Vec::new();
    let mut at = 0;
    while bytes[at..].starts_with(b"PK\x03\x04") {
        let packed = two(at + 18) | two(at + 20) << 16;
        let name = at + 30..at + 30 + two(at + 26);
        let start = name.end + two(at + 28);
        let mut content = Vec::new();
        let mut decoder = DeflateDecoder::new(&bytes[start..start + packed]);
        decoder.read_to_end(&mut content).unwrap();
        files.push((String::from_utf8(bytes[name].to_vec()).unwrap(), content));
        at = start + packed;
    }
    files
}

fn part(files: &[(String, Vec<u8>)], name: &str) -> String {
    let (_, content) = files.iter().find(|(known, _)| known == name).unwrap();
    String::from_utf8(content.clone()).unwrap()
}

fn word_files(markdown: &str) -> Vec<(String, Vec<u8>)> {
    let document = document(markdown);
    unzipped(&docx_bytes(&document, &drawn(&document)).unwrap())
}

fn word_body(markdown: &str) -> String {
    let xml = part(&word_files(markdown), "word/document.xml");
    let (_, body) = xml.split_once("<w:body>").unwrap();
    body.split_once("<w:sectPr>").unwrap().0.to_owned()
}
