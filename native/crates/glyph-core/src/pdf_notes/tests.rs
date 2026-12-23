use lopdf::{dictionary, Dictionary, Document, Object, Stream};

use super::*;

const FROM_PDFJS: &[u8] = include_bytes!("fixtures/highlighted-by-pdfjs.pdf");
const LINE: Quad = [72., 712., 300., 712., 72., 700., 300., 700.];

fn blank(extra: impl FnOnce(&mut Document)) -> Vec<u8> {
    let mut document = Document::with_version("1.5");
    let pages = document.new_object_id();
    let kids: Vec<Object> = (0..2)
        .map(|_| {
            let content = document.add_object(Stream::new(dictionary! {}, b"q Q".to_vec()));
            let page = dictionary! { "Type" => "Page", "Parent" => pages, "Contents" => content };
            document.add_object(page).into()
        })
        .collect();
    let node = dictionary! {
        "Type" => "Pages",
        "Count" => 2,
        "Kids" => kids,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    };
    document.objects.insert(pages, node.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    document.trailer.set("Root", catalog);
    extra(&mut document);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

fn note(shape: NoteShape, comment: &str) -> PdfNote {
    PdfNote {
        source: None,
        page: 0,
        rect: [72., 700., 300., 713.5],
        shape,
        color: highlight_color(HIGHLIGHT_COLORS[0]),
        rotation: 0,
        comment: comment.into(),
        is_drawn: true,
    }
}

fn open(bytes: &[u8]) -> PdfDocument {
    PdfDocument::open(bytes).unwrap()
}

fn write(bytes: &[u8], changes: &[NoteChange]) -> Vec<u8> {
    let written = open(bytes).write(changes).unwrap();
    assert!(written.starts_with(bytes));
    written
}

fn annotations(bytes: &[u8], page: usize) -> Vec<Dictionary> {
    let pdf = open(bytes);
    let listed = pdf.annotations(page);
    let read = |entry: &Object| {
        pdf.read()
            .dereference(entry)
            .unwrap()
            .1
            .as_dict()
            .unwrap()
            .clone()
    };
    listed.iter().map(read).collect()
}

#[test]
fn a_highlight_is_written_the_way_pdfjs_writes_it() {
    let read = open(FROM_PDFJS).notes().remove(0);
    let theirs = annotations(FROM_PDFJS, 0).remove(2);
    assert_eq!(read.comment, "Check this against the tables");
    assert_eq!(read.color, highlight_color(HIGHLIGHT_COLORS[0]));
    let plain = &FROM_PDFJS[..15_800];
    let copy = PdfNote {
        source: None,
        ..read.clone()
    };
    let written = write(plain, &[NoteChange::Put(copy)]);
    let ours = annotations(&written, 0).remove(2);
    let keys = |annotation: &Dictionary| {
        let mut keys: Vec<Vec<u8>> = annotation.iter().map(|(key, _)| key.clone()).collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(&ours), keys(&theirs));
    let again = open(&written).notes().remove(0);
    assert_eq!((&again.shape, &again.comment), (&read.shape, &read.comment));
    for (ours, theirs) in again.rect.iter().zip(read.rect) {
        assert!(
            (ours - theirs).abs() < 0.1,
            "{:?} is not {:?}",
            again.rect,
            read.rect
        );
    }
    let popup = annotations(&written, 0).remove(3);
    let corner = popup.get(b"Rect").unwrap().as_array().unwrap()[0]
        .as_float()
        .unwrap();
    assert!((corner - 596.2756).abs() < 0.01);
}

#[test]
fn a_changed_note_keeps_its_place_and_what_other_apps_wrote() {
    let mut read = open(FROM_PDFJS).notes().remove(0);
    read.color = highlight_color(HIGHLIGHT_COLORS[2]);
    read.comment = "Zweite Meinung – später".into();
    let written = write(FROM_PDFJS, &[NoteChange::Put(read.clone())]);
    assert_eq!(annotations(&written, 0).len(), 4);
    let again = open(&written).notes();
    assert_eq!(again.len(), 1);
    assert_eq!(
        (again[0].source, &again[0].comment),
        (read.source, &read.comment)
    );
    assert_eq!(again[0].color, read.color);
    read.comment.clear();
    let written = write(FROM_PDFJS, &[NoteChange::Put(read)]);
    assert_eq!(annotations(&written, 0).len(), 3);
    assert_eq!(open(&written).notes()[0].comment, "");
}

#[test]
fn a_removed_note_takes_its_comment_with_it_and_leaves_the_links() {
    let source = open(FROM_PDFJS).notes()[0].source.unwrap();
    let written = write(FROM_PDFJS, &[NoteChange::Remove { page: 0, source }]);
    assert!(open(&written).notes().is_empty());
    assert_eq!(annotations(&written, 0).len(), 2);
    assert_eq!(open(&written).links().len(), open(FROM_PDFJS).links().len());
}

#[test]
fn text_and_strokes_come_back_as_written() {
    let bytes = blank(|_| {});
    let shapes = [
        NoteShape::Text {
            text: "Größe (klein)\n→ 日本".into(),
            size: 10.,
        },
        NoteShape::Text {
            text: "Two\nlines (here)".into(),
            size: 14.,
        },
        NoteShape::Stroke {
            points: vec![[80., 700.], [200., 710.]],
            thickness: 12.,
        },
    ];
    let changes = shapes.clone().map(|shape| NoteChange::Put(note(shape, "")));
    let read = open(&write(&bytes, &changes)).notes();
    let drawn: Vec<bool> = read.iter().map(|note| note.is_drawn).collect();
    assert_eq!(drawn, [false, true, true]);
    assert_eq!(
        read.into_iter().map(|note| note.shape).collect::<Vec<_>>(),
        shapes
    );
}

#[test]
fn notes_on_several_pages_and_the_same_page_all_stay() {
    let bytes = blank(|_| {});
    let highlight = |page| PdfNote {
        page,
        ..note(NoteShape::Highlight(vec![LINE]), "Hi")
    };
    let changes = [0, 1, 1].map(|page| NoteChange::Put(highlight(page)));
    let written = write(&bytes, &changes);
    let once = open(&written).notes();
    assert_eq!(
        once.iter().map(|note| note.page).collect::<Vec<_>>(),
        [0, 1, 1]
    );
    let twice = write(&written, &[NoteChange::Put(highlight(0))]);
    assert_eq!(open(&twice).notes().len(), 4);
}

#[test]
fn protected_signed_and_broken_files_are_left_alone() {
    let signed = blank(|document| {
        document.add_object(dictionary! {
            "Type" => "Sig",
            "Contents" => Object::string_literal("x"),
            "ByteRange" => vec![Object::Integer(0); 4],
        });
    });
    assert_eq!(PdfDocument::open(&signed).err(), Some(PdfLock::Signed));
    for broken in [&b""[..], b"%PDF-1.7\nnothing\n%%EOF", &FROM_PDFJS[..9000]] {
        assert_eq!(PdfDocument::open(broken).err(), Some(PdfLock::Damaged));
    }
}

#[test]
fn boxes_that_touch_share_one_outline() {
    let below = [72., 700.5, 200., 700.5, 72., 688., 200., 688.];
    let outline = outline::outline(&[LINE, below], [612., 792.]);
    assert_eq!(outline.paths.len(), 1);
    assert_eq!(outline.paths[0].len(), 8);
    let apart = [72., 600., 200., 600., 72., 588., 200., 588.];
    assert_eq!(
        outline::outline(&[LINE, apart], [612., 792.]).paths.len(),
        2
    );
}
