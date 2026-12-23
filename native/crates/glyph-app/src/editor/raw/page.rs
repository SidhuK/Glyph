use std::{ops::Range, sync::Arc};

use markraft_core::{
    Change, EditorState, Fragment, Selection, Slice, TransactionSpec, commands::changes_spec,
    projection::Projection,
};

use crate::editor::text::raw_lines::line_node;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub line: usize,
    pub column: usize,
}

impl Spot {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

pub struct Page {
    projection: Arc<Projection>,
    pub anchor: Spot,
    pub head: Spot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageEdit {
    pub lines: Range<usize>,
    pub text: Vec<String>,
    pub anchor: Spot,
    pub head: Spot,
}

pub fn spot_at(projection: &Projection, position: usize) -> Spot {
    let line = projection.line_at(position).unwrap_or(0);
    let held = projection.line(line);
    Spot::new(
        line,
        held.map_or(0, |held| position.saturating_sub(held.from())),
    )
}

pub fn split_at(text: &str, column: usize) -> (&str, &str) {
    let at = text.char_indices().nth(column).map(|(at, _)| at);
    text.split_at(at.unwrap_or(text.len()))
}

impl Page {
    pub fn of(state: &EditorState, projection: Arc<Projection>) -> Self {
        let (doc, selection) = (state.doc(), state.selection());
        Self {
            anchor: spot_at(&projection, selection.anchor(doc)),
            head: spot_at(&projection, selection.head(doc)),
            projection,
        }
    }

    pub fn len(&self) -> usize {
        self.projection.lines().len()
    }

    pub fn line(&self, index: usize) -> &str {
        self.projection.line_text(index).unwrap_or_default()
    }

    pub fn is_caret(&self) -> bool {
        self.anchor == self.head
    }

    pub fn selected(&self) -> (Spot, Spot) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub fn move_to(&self, spot: Spot) -> PageEdit {
        PageEdit {
            lines: 0..0,
            text: Vec::new(),
            anchor: spot,
            head: spot,
        }
    }

    pub fn rewrite(&self, line: usize, text: Vec<String>, caret: Spot) -> PageEdit {
        PageEdit {
            lines: line..line + 1,
            text,
            anchor: caret,
            head: caret,
        }
    }

    pub fn replace_top(&self, count: usize, block: &str) -> PageEdit {
        let mut text: Vec<_> = block.lines().map(str::to_owned).collect();
        let added = text.len();
        text.push(self.line(count).to_owned());
        let moved = |spot: Spot| match spot.line.checked_sub(count) {
            Some(below) => Spot::new(added + below, spot.column),
            None => Spot::default(),
        };
        PageEdit {
            lines: 0..count + 1,
            text,
            anchor: moved(self.anchor),
            head: moved(self.head),
        }
    }

    pub fn position(&self, spot: Spot) -> usize {
        let line = self.projection.line(spot.line);
        line.map_or(0, |line| line.from() + spot.column)
    }
}

impl PageEdit {
    pub fn spec(self, state: &EditorState, page: &Page) -> Option<TransactionSpec> {
        if self.lines.is_empty() {
            let (anchor, head) = (page.position(self.anchor), page.position(self.head));
            let selection = Selection::text(anchor, head);
            return Some(
                TransactionSpec::new()
                    .selection(selection)
                    .scroll_into_view(),
            );
        }
        let first = page.projection.line(self.lines.start)?;
        let last = page.projection.line(self.lines.end - 1)?;
        let (from, to) = (first.from() - 1, last.to() + 1);
        let start = self.lines.start;
        let size =
            |lines: &[String]| -> usize { lines.iter().map(|line| line.chars().count() + 2).sum() };
        let place = |spot: Spot| match spot.line.checked_sub(start) {
            None => page.position(spot),
            Some(line) if line < self.text.len() => {
                from + 1 + size(&self.text[..line]) + spot.column
            }
            Some(line) => {
                let was = Spot::new(line - self.text.len() + self.lines.end, spot.column);
                page.position(was) + size(&self.text) - (to - from)
            }
        };
        let selection = Selection::text(place(self.anchor), place(self.head));
        let nodes: Vec<_> = self.text.iter().map(|line| line_node(line)).collect();
        let slice = Slice::from_fragment(Fragment::from_nodes(nodes));
        let change = Change::replace(from, to, slice);
        changes_spec(state, vec![change], "input")
            .map(|spec| spec.selection(selection).scroll_into_view())
    }
}
