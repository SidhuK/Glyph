use futures::executor::block_on;
use glyph_core::api::PdfLock;

use super::{Opened, open};

const HIGHLIGHTED: &[u8] =
    include_bytes!("../../../../glyph-core/src/pdf_notes/fixtures/highlighted-by-pdfjs.pdf");

fn opened(bytes: &[u8]) -> Opened {
    block_on(open(bytes.to_vec())).unwrap()
}

#[test]
fn a_page_is_drawn_with_its_highlight_at_the_wanted_size() {
    let pdf = opened(HIGHLIGHTED);
    assert_eq!((pdf.pages.len(), pdf.notes.len(), pdf.lock), (12, 1, None));
    let picture = block_on(pdf.engine.draw(0, 2.)).unwrap();
    let size = picture.size(0);
    assert_eq!((size.width.0, size.height.0), (1191, 1684));
    let [left, _, _, top] = pdf.pages[0].rect_on_page(pdf.notes[0].rect);
    let at = |x: f32, y: f32| {
        let start = ((y * 2.) as usize * 1191 + (x * 2.) as usize) * 4;
        picture.as_bytes(0).unwrap()[start..start + 3].to_vec()
    };
    assert_eq!(at(5., 5.), [255, 255, 255]);
    assert!(at(left + 1.5, top - 1.5)[0] < 200);
}

#[test]
fn text_is_read_in_order_with_its_place() {
    let pdf = opened(HIGHLIGHTED);
    let page = block_on(pdf.engine.read(0)).unwrap();
    let words = "Chapter 1\nSee the tide tables or another chapter.\nTides follow the moon";
    assert!(page.text.starts_with(words), "{}", &page.text[..90]);
    let first = &page.letters[0];
    assert!((first.rect[0] - 78.).abs() < 2.);
    assert_eq!(page.letters.last().unwrap().line, 33);
}

#[test]
fn a_place_on_a_turned_page_maps_back_to_paper() {
    let pdf = opened(HIGHLIGHTED);
    let shape = pdf.pages[0];
    let [x, y] = shape.to_page(shape.to_paper([40., 90.]));
    assert!((x - 40.).abs() < 0.01 && (y - 90.).abs() < 0.01);
    assert!((shape.to_paper([0., 0.])[1] - 841.89).abs() < 0.01);
}

#[test]
fn broken_files_say_why_they_do_not_open() {
    for bytes in [&b""[..], b"%PDF-1.7\nnothing\n%%EOF"] {
        assert_eq!(
            block_on(open(bytes.to_vec())).err().unwrap(),
            "the file is not a valid PDF"
        );
    }
}

#[test]
fn a_cut_file_shows_what_is_left_but_cannot_be_changed() {
    if let Ok(pdf) = block_on(open(HIGHLIGHTED[..9000].to_vec())) {
        assert_eq!(pdf.lock, Some(PdfLock::Damaged));
        assert!(block_on(pdf.engine.change(Vec::new())).is_err());
    }
}
