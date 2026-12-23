use std::collections::BTreeSet;

use markraft_core::{
    Selection, TransactionSpec,
    commands::{self, Direction},
    kind::chains::enter_with,
};
use serde::Deserialize;

use super::{Opened, corpus::NOTES, open};
use crate::editor::EditorMode;
use crate::editor::text::markdown::{MarkdownKind, types};

const COMMONMARK: &str = include_str!(
    "../../../../../../vendor/markraft/markraft-commonmark/tests/data/commonmark-spec-0.31.2.json"
);
const GFM: &str = include_str!(
    "../../../../../../vendor/markraft/markraft-commonmark/tests/data/gfm-tables-0.29.json"
);
const AROUND: (&str, &str) = (
    "*  before\n*  it\n\n",
    "\n\nAfter\n=====\n\n|a|b|\n|-|-|\n|1|2|",
);

#[derive(Deserialize)]
struct Example {
    example: usize,
    markdown: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Edit {
    Type,
    Delete,
    Enter,
}

fn notes() -> Vec<(String, String)> {
    let read = |name: &str, text: &str| {
        let examples: Vec<Example> = serde_json::from_str(text).expect("the examples are read");
        let named = examples.into_iter().map(|example| {
            let name = format!("{name} {}", example.example);
            (name, example.markdown)
        });
        named.collect::<Vec<_>>()
    };
    let own = NOTES
        .iter()
        .map(|(name, text)| (name.to_string(), text.to_string()));
    let mut notes = read("commonmark", COMMONMARK);
    notes.extend(read("gfm", GFM));
    notes.extend(own);
    notes
}

impl Opened {
    fn edit(&mut self, edit: Edit, (from, to): (usize, usize)) -> bool {
        let middle = from.midpoint(to);
        match edit {
            Edit::Type => self.type_at(to, "Q"),
            Edit::Delete => self.run_at(middle, &commands::delete_by_grapheme(Direction::Backward)),
            Edit::Enter => self.run_at(middle, &enter()),
        }
    }

    fn run_at(&mut self, position: usize, command: &commands::Command) -> bool {
        let caret = TransactionSpec::new().selection(Selection::cursor(position));
        let Ok(placed) = self.state.update([caret]) else {
            return false;
        };
        let Some(Ok(edit)) = commands::run_command(placed.state(), command) else {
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

fn enter() -> commands::Command {
    enter_with(types(), &MarkdownKind)
}

fn lines_changed(before: &str, after: &str) -> usize {
    let (old, new): (Vec<_>, Vec<_>) = (
        before.split_inclusive('\n').collect(),
        after.split_inclusive('\n').collect(),
    );
    let same = |(a, b): &(&&str, &&str)| a == b;
    let head = old.iter().zip(&new).take_while(same).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev());
    old.len() - head - tail.take_while(same).count()
}

const SPREADING: [(Edit, &[&str]); 3] = [
    (
        Edit::Type,
        &[
            "commonmark 240",
            "commonmark 273",
            "commonmark 274",
            "commonmark 280",
            "commonmark 284",
            "commonmark 48",
        ],
    ),
    (
        Edit::Delete,
        &[
            "commonmark 137",
            "commonmark 215",
            "commonmark 273",
            "commonmark 274",
        ],
    ),
    (
        Edit::Enter,
        &[
            "commonmark 136",
            "commonmark 137",
            "commonmark 147",
            "commonmark 215",
            "commonmark 230",
            "commonmark 240",
            "commonmark 254",
            "commonmark 263",
            "commonmark 271",
            "commonmark 273",
            "commonmark 274",
            "commonmark 278",
            "commonmark 283",
            "commonmark 284",
            "commonmark 286",
            "commonmark 287",
            "commonmark 288",
            "commonmark 290",
            "commonmark 311",
            "commonmark 312",
            "commonmark 313",
            "commonmark 319",
            "commonmark 320",
            "commonmark 321",
            "commonmark 326",
            "commonmark 48",
            "loose and odd lists",
            "tasks",
        ],
    ),
];

#[test]
fn an_edit_leaves_every_other_line_of_every_example_alone() {
    let mut spread = BTreeSet::new();
    let (ahead, behind) = AROUND;
    for (index, (name, example)) in notes().into_iter().enumerate() {
        let text = match index % 2 {
            0 => example,
            _ => format!("{ahead}{example}{behind}").replace('\n', "\r\n"),
        };
        for line in open(&text, EditorMode::Edit).lines() {
            for edit in [Edit::Type, Edit::Delete, Edit::Enter] {
                let mut note = open(&text, EditorMode::Edit);
                if !note.edit(edit, line) {
                    assert_eq!(note.text(), text, "{name}: {edit:?}");
                } else if lines_changed(&text, &note.text()) > 2 {
                    spread.insert((name.clone(), edit));
                }
            }
        }
    }
    let expected = SPREADING
        .iter()
        .flat_map(|(edit, names)| names.iter().map(|name| (name.to_string(), *edit)));
    assert_eq!(spread, expected.collect());
}
