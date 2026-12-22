mod corpus;

use std::collections::BTreeSet;

use markraft_core::{
    EditorState, EditorStateConfig, Selection, TransactionSpec, commands, projection::Projection,
};

use super::{buffer::Buffer, front_matter::FrontMatter, markdown, raw_lines};
use crate::editor::EditorMode;
use corpus::NOTES;

const MODES: [EditorMode; 2] = [EditorMode::Edit, EditorMode::Raw];

struct Opened {
    front: FrontMatter,
    buffer: Buffer,
    state: EditorState,
}

fn open(text: &str, mode: EditorMode) -> Opened {
    let (front, body) = FrontMatter::split(text);
    let (buffer, doc) = Buffer::open(mode, body).expect("every note opens");
    let config = match mode {
        EditorMode::Raw => EditorStateConfig::new(raw_lines::schema().clone()),
        _ => EditorStateConfig::new(markdown::schema().clone()).extensions(markdown::extensions()),
    };
    let state = EditorState::create(config.doc(doc)).expect("a valid state");
    Opened {
        front,
        buffer,
        state,
    }
}

impl Opened {
    fn text(&self) -> String {
        let body = self
            .buffer
            .text(self.state.doc())
            .expect("the note is written");
        self.front.join(&body)
    }

    fn lines(&self) -> Vec<(usize, usize)> {
        let projection = Projection::of(self.state.doc(), self.state.schema());
        let lines = projection.lines().iter();
        lines.map(|line| (line.from(), line.to())).collect()
    }

    fn type_at(&mut self, position: usize, text: &str) -> bool {
        let caret = TransactionSpec::new().selection(Selection::cursor(position));
        let Ok(transaction) = self.state.update([caret]) else {
            return false;
        };
        let placed = transaction.state().clone();
        let Some(spec) = commands::insert_text(text)(&placed) else {
            return false;
        };
        let Ok(edit) = placed.update([spec]) else {
            return false;
        };
        let next = edit.state().clone();
        if self.buffer.accept(&[edit]).is_err() {
            return false;
        }
        self.state = next;
        true
    }
}

fn changed<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    let same = |(a, b): &(char, char)| a == b;
    let ahead = before.chars().zip(after.chars()).take_while(same);
    let head: usize = ahead.map(|(character, _)| character.len_utf8()).sum();
    let (old, new) = (&before[head..], &after[head..]);
    let behind = old.chars().rev().zip(new.chars().rev()).take_while(same);
    let tail: usize = behind.map(|(character, _)| character.len_utf8()).sum();
    (&old[..old.len() - tail], &new[..new.len() - tail])
}

#[test]
fn an_unedited_note_is_written_back_byte_for_byte() {
    for (name, text) in NOTES {
        for mode in MODES {
            assert_eq!(open(text, mode).text(), *text, "{name} in {mode:?}");
        }
    }
}

type Place = (&'static str, usize);

const REFUSED: &[Place] = &[("comments", 0), ("links", 1), ("html", 3)];
const DIVIDERS: &[Place] = &[("dividers", 1), ("dividers", 2), ("dividers", 3)];
const ROWS_WITHOUT_CELLS: &[Place] = &[("tables", 8), ("tables", 9)];

#[test]
fn typing_in_any_line_changes_only_that_line() {
    let mut refused = BTreeSet::new();
    let mut spread = BTreeSet::new();
    let mut replaced = BTreeSet::new();
    for (name, text) in NOTES {
        for mode in MODES {
            for (index, (from, to)) in open(text, mode).lines().into_iter().enumerate() {
                for (position, words) in [(from, false), (to, false), (to, true)] {
                    let mut note = open(text, mode);
                    if words && !(note.type_at(position, "Z") && note.type_at(position + 1, " ")) {
                        continue;
                    }
                    let position = if words { position + 2 } else { position };
                    if !note.type_at(position, "Q") {
                        assert!(!words, "{name} in {mode:?} at line {index}");
                        assert_eq!(note.text(), *text, "{name} in {mode:?}");
                        refused.insert((*name, index));
                        continue;
                    }
                    let after = note.text();
                    let (old, new) = changed(text, &after);
                    assert!(new.contains('Q'), "{name} in {mode:?} at line {index}");
                    if !old.is_empty() {
                        replaced.insert((*name, index));
                    }
                    if old.contains('\n') || new.contains('\n') {
                        spread.insert((*name, index));
                    }
                }
            }
        }
    }
    assert_eq!(refused, REFUSED.iter().copied().collect());
    assert_eq!(replaced, ROWS_WITHOUT_CELLS.iter().copied().collect());
    let expected = [DIVIDERS, ROWS_WITHOUT_CELLS].concat();
    assert_eq!(spread, expected.into_iter().collect());
}

#[test]
fn an_edit_that_is_undone_gives_the_same_bytes_back() {
    for (name, text) in NOTES {
        let lines = open(text, EditorMode::Edit).lines();
        for (_, to) in lines {
            let mut note = open(text, EditorMode::Edit);
            let before = note.state.doc().clone();
            if !note.type_at(to, "Q") {
                continue;
            }
            let written = note
                .buffer
                .text(&before)
                .expect("the first text is written");
            assert_eq!(note.front.join(&written), *text, "{name}");
        }
    }
}
