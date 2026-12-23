use std::rc::Rc;

use futures::executor::block_on;
use glyph_core::api::{NoteChange, PdfNote};

use super::REPORT;
use crate::pdf::{
    engine::{Opened, open},
    layout::{Layout, fitting_scale, zoomed_in, zoomed_out},
    notes::{Notes, changed_pages},
    selection::{Mark, Selection},
};

fn report() -> Opened {
    block_on(open(REPORT.to_vec())).unwrap()
}

#[test]
fn zoom_steps_match_the_old_reader() {
    let steps = |mut scale: f32, step: fn(f32) -> f32| {
        [(); 4].map(|()| {
            scale = step(scale);
            scale
        })
    };
    assert_eq!(steps(1., zoomed_in), [1.1, 1.3, 1.5, 1.7]);
    assert_eq!(steps(1., zoomed_out), [0.9, 0.8, 0.7, 0.6]);
    assert_eq!((zoomed_in(24.9), zoomed_out(0.1)), (25., 0.1));
}

#[test]
fn only_the_pages_in_view_are_laid_out() {
    let shapes: Rc<[_]> = report().pages.into();
    let scale = fitting_scale(&shapes[0], 858.);
    assert!((scale - 1.03).abs() < 0.005);
    let layout = Layout::new(shapes, scale);
    assert_eq!(layout.visible(0., 700.), 0..1);
    let second = layout.page(1, 858.);
    assert_eq!(second.left, 20.);
    assert_eq!(layout.visible(second.top - 100., 700.), 0..2);
    assert_eq!(layout.current(second.top - 100., 700.), 1);
    assert_eq!(layout.current(second.top - 600., 700.), 0);
    let (page, [_, y]) = layout.on_page(100., second.top + layout.unit() * 30., 858.);
    assert!(page == 1 && (y - 30.).abs() < 0.01);
}

#[test]
fn a_selection_copies_text_and_marks_its_lines() {
    let text = block_on(report().engine.read(0)).unwrap();
    let start = text.mark_at([79., text.letters[0].rect[1] + 5.]);
    assert_eq!(start, 0);
    let (from, to) = text.word_at([100., text.letters[0].rect[1] + 5.]);
    assert_eq!(text.slice(from, to), "Chapter");
    let (from, to) = text.line_at([100., text.letters[0].rect[1] + 5.]);
    assert_eq!(text.slice(from, to), "Chapter 1");
    let boxes = text.boxes(2, 20);
    assert_eq!(boxes.len(), 2);
    assert!(boxes[0][3] <= boxes[1][1]);
    let mark = |page, letter| Mark { page, letter };
    let backwards = Selection {
        anchor: mark(2, 4),
        head: mark(0, 7),
    };
    assert_eq!(backwards.on(0), Some((7, usize::MAX)));
    assert_eq!(backwards.on(1), Some((0, usize::MAX)));
    assert_eq!(backwards.on(2), Some((0, 4)));
    assert_eq!(backwards.on(3), None);
}

#[test]
fn undoing_every_edit_leaves_nothing_to_write() {
    let stored = report().notes;
    let mut notes = Notes::new(stored.clone());
    let before = notes.shown();
    let note = PdfNote {
        source: None,
        page: 3,
        ..stored[0].clone()
    };
    let added = notes.add(note.clone());
    assert!(notes.remove(0));
    assert_eq!(changed_pages(&before, &notes.shown()), [0, 3]);
    let source = stored[0].source.unwrap();
    let expected = [
        NoteChange::Put(note.clone()),
        NoteChange::Remove { page: 0, source },
    ];
    assert_eq!(notes.changes(None), expected);
    assert_eq!(notes.changes(Some(added)), expected[1..]);
    assert!(!notes.put(added, note));
    assert!(notes.undo() && notes.undo() && !notes.undo());
    assert!(notes.changes(None).is_empty());
    assert!(notes.redo() && notes.changes(None).len() == 1);
}
