use std::ops::Range;

use crate::editor::present::CalloutKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Only,
    First,
    #[default]
    Middle,
    Last,
}

impl Edge {
    pub fn of(line: usize, lines: &Range<usize>) -> Self {
        match (line == lines.start, line + 1 == lines.end) {
            (true, true) => Self::Only,
            (true, false) => Self::First,
            (false, true) => Self::Last,
            (false, false) => Self::Middle,
        }
    }

    pub fn starts(self) -> bool {
        matches!(self, Self::First | Self::Only)
    }

    pub fn ends(self) -> bool {
        matches!(self, Self::Last | Self::Only)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPart {
    Header,
    Separator,
    Body,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RawLine {
    #[default]
    Text,
    Front(Edge),
    Heading(usize),
    Code {
        block: usize,
        edge: Edge,
    },
    Quote {
        callout: Option<CalloutKind>,
        edge: Edge,
    },
    Row {
        part: RowPart,
        edge: Edge,
        letters: usize,
    },
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawMark {
    Syntax,
    HeadingMark(usize),
    Task(bool),
    DoneText,
    Fence,
    Strong,
    Emphasis,
    Strike,
    Code,
    Math,
    Link,
    BareLink,
    Address,
    Wiki { embed: bool },
    Tag,
    Highlight,
    Comment,
    Footnote,
    BlockId,
    CalloutMark(CalloutKind),
    Pipe,
    Key,
    Value,
    KeyMark,
}

impl RawMark {
    pub fn is_verbatim(self) -> bool {
        matches!(
            self,
            Self::Code | Self::Math | Self::Address | Self::BareLink | Self::Fence
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    pub bytes: Range<usize>,
    pub mark: RawMark,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quiet {
    pub bytes: Range<usize>,
    pub owner: Range<usize>,
    pub bullet: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawCode {
    pub language: String,
    pub first_line: usize,
    pub bytes: Range<usize>,
}
