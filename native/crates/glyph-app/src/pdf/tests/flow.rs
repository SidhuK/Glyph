use std::time::Duration;

use glyph_core::api::{NoteShape, PdfDocument, PdfNote, etag_for, space_write_pdf};
use gpui::{Entity, Modifiers, MouseButton, Point, SharedString, TestAppContext, point, px};

use super::REPORT;
use crate::{
    pdf::reader::{Reader, Tool, testing::OpenReader},
    shell::testing::OpenedSpace,
};

const PATH: &str = "Report.pdf";
const PAUSE: Duration = Duration::from_millis(10);
const LONGER_THAN_THE_SAVE_DELAY: Duration = Duration::from_millis(900);

struct Reading<'a> {
    space: OpenedSpace<'a>,
    reader: Entity<Reader>,
}

fn until<T>(space: &mut OpenedSpace, mut found: impl FnMut(&mut OpenedSpace) -> Option<T>) -> T {
    for _ in 0..2_000 {
        space.cx.run_until_parked();
        if let Some(found) = found(space) {
            return found;
        }
        std::thread::sleep(PAUSE);
    }
    panic!("nothing happened");
}

fn open<'a>(bytes: &[u8], cx: &'a mut TestAppContext) -> Reading<'a> {
    let mut space = OpenedSpace::with(&[("Note.md", "")], cx);
    std::fs::write(space.context.absolute(PATH), bytes).unwrap();
    let context = space.context.clone();
    space.cx.update(|_, cx| context.open_file(PATH, cx));
    let reader = until(&mut space, |space| {
        let reader = space.cx.read(OpenReader::latest)?;
        let is_ready = space.cx.read(|cx| reader.read(cx).is_ready());
        is_ready.then_some(reader)
    });
    Reading { space, reader }
}

impl Reading<'_> {
    fn at(&mut self, x: f32, y: f32) -> Point<gpui::Pixels> {
        self.space
            .cx
            .read(|cx| self.reader.read(cx).position_of(0, [x, y]))
    }

    fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        let (from, to) = (self.at(from[0], from[1]), self.at(to[0], to[1]));
        let (left, none) = (MouseButton::Left, Modifiers::default());
        let cx = &mut self.space.cx;
        cx.simulate_mouse_down(from, left, none);
        cx.simulate_mouse_move(from + point(px(4.), px(0.)), Some(left), none);
        cx.simulate_mouse_move(to, Some(left), none);
        cx.simulate_mouse_up(to, left, none);
        cx.run_until_parked();
    }

    fn tool(&mut self, tool: Tool) {
        self.reader
            .update(self.space.cx, |reader, cx| reader.set_tool(tool, cx));
    }

    fn saved_notes(&mut self) -> Vec<PdfNote> {
        self.space
            .cx
            .executor()
            .advance_clock(LONGER_THAN_THE_SAVE_DELAY);
        let reader = self.reader.clone();
        until(&mut self.space, |space| {
            space
                .cx
                .read(|cx| reader.read(cx).is_settled())
                .then_some(())
        });
        self.notes_on_disk()
    }

    fn notes_on_disk(&self) -> Vec<PdfNote> {
        let bytes = std::fs::read(self.space.context.absolute(PATH)).unwrap();
        assert!(bytes.starts_with(REPORT));
        PdfDocument::open(&bytes).unwrap().notes()
    }

    fn is_dirty(&mut self) -> bool {
        let navigation = self.space.context.navigation.clone();
        self.space.cx.read(|cx| {
            navigation
                .read(cx)
                .tabs()
                .is_dirty(&SharedString::from(PATH))
        })
    }
}

#[gpui::test]
fn selected_text_becomes_a_saved_highlight_with_a_comment(cx: &mut TestAppContext) {
    let mut reading = open(REPORT, cx);
    reading.tool(Tool::Highlight);
    reading.drag([80., 110.], [140., 110.]);
    assert!(reading.is_dirty());
    let reader = reading.reader.clone();
    let input = reading
        .space
        .cx
        .read(|cx| reader.read(cx).comment_focus(cx));
    reading
        .space
        .cx
        .update(|window, cx| window.focus(&input.unwrap(), cx));
    reading.space.cx.simulate_input("worth a look");
    reading.space.cx.simulate_keystrokes("enter");
    let notes = reading.saved_notes();
    assert_eq!((notes.len(), reading.is_dirty()), (2, false));
    assert_eq!(notes[1].comment, "worth a look");
    assert!(matches!(&notes[1].shape, NoteShape::Highlight(quads) if quads.len() == 1));
}

#[gpui::test]
fn text_and_strokes_are_written_moved_and_undone(cx: &mut TestAppContext) {
    let mut reading = open(REPORT, cx);
    reading.tool(Tool::Text);
    reading.drag([300., 60.], [300., 60.]);
    reading.space.cx.simulate_input("Ask about this");
    assert!(reading.is_dirty());
    reading.space.cx.simulate_keystrokes("escape");
    let written = reading.saved_notes()[1].clone();
    assert!(matches!(&written.shape, NoteShape::Text { text, .. } if text == "Ask about this"));
    reading.drag([310., 60.], [330., 70.]);
    let moved = reading.saved_notes()[1].rect;
    assert!((moved[0] - written.rect[0] - 20.).abs() < 0.5);
    assert!((written.rect[1] - moved[1] - 10.).abs() < 0.5);
    reading.tool(Tool::Highlight);
    reading.drag([40., 30.], [400., 40.]);
    assert_eq!(reading.saved_notes().len(), 3);
    reading.space.cx.simulate_keystrokes("backspace");
    assert_eq!(reading.saved_notes().len(), 2);
    reading
        .space
        .cx
        .simulate_keystrokes("cmd-z cmd-z cmd-z cmd-z");
    assert_eq!(reading.saved_notes().len(), 1);
    let bytes = std::fs::read(reading.space.context.absolute(PATH)).unwrap();
    assert_eq!(bytes, REPORT);
}

#[gpui::test]
fn a_file_changed_elsewhere_is_never_overwritten(cx: &mut TestAppContext) {
    let mut reading = open(REPORT, cx);
    let path = reading.space.context.absolute(PATH);
    let mut other = REPORT.to_vec();
    other.extend(b"\n% changed by another app\n");
    std::fs::write(&path, &other).unwrap();
    reading.tool(Tool::Highlight);
    reading.drag([80., 110.], [140., 110.]);
    let saves = reading.space.context.saves.clone();
    let flushed = reading.space.cx.update(|_, cx| saves.flush(cx));
    until(&mut reading.space, |_| flushed.is_ready().then_some(()));
    let reader = reading.reader.clone();
    let error = reading
        .space
        .cx
        .read(|cx| reader.read(cx).save_error().map(ToString::to_string));
    assert!(error.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), other);
    assert!(reading.is_dirty());
}

#[gpui::test]
fn closing_right_after_an_edit_still_saves_it(cx: &mut TestAppContext) {
    let mut reading = open(REPORT, cx);
    reading.tool(Tool::Highlight);
    reading.drag([80., 110.], [140., 110.]);
    let context = reading.space.context.clone();
    let tab = reading.space.cx.read(|cx| {
        let navigation = context.navigation.read(cx);
        navigation.tabs().active_tab().unwrap().id
    });
    reading
        .space
        .cx
        .update(|window, cx| context.close_tab(tab, window, cx));
    let path = context.absolute(PATH);
    until(&mut reading.space, |_| {
        (std::fs::read(&path).unwrap().len() > REPORT.len()).then_some(())
    });
    assert_eq!(reading.notes_on_disk().len(), 2);
}

#[gpui::test]
fn a_damaged_file_opens_for_reading_only(cx: &mut TestAppContext) {
    let mut reading = open(&REPORT[..REPORT.len() - 40], cx);
    let reader = reading.reader.clone();
    let shown = |reading: &mut Reading| {
        let reader = reader.clone();
        reading
            .space
            .cx
            .read(|cx| (reader.read(cx).tool(), reader.read(cx).is_locked()))
    };
    assert_eq!(shown(&mut reading), (Tool::Select, true));
    reading.tool(Tool::Highlight);
    assert_eq!(shown(&mut reading), (Tool::Select, true));
}

#[gpui::test]
fn a_file_changed_by_another_app_is_shown_anew(cx: &mut TestAppContext) {
    let mut reading = open(REPORT, cx);
    let mut other = REPORT.to_vec();
    other.extend(b"\n% changed by another app\n");
    let core = reading.space.app.core.clone();
    let window = reading.space.context.window.clone();
    space_write_pdf(&core, &window, PATH.into(), &other, etag_for(REPORT)).unwrap();
    let first = reading.reader.entity_id();
    until(&mut reading.space, |space| {
        space.cx.executor().advance_clock(PAUSE);
        let reader = space.cx.read(OpenReader::latest)?;
        (reader.entity_id() != first).then_some(())
    });
}
