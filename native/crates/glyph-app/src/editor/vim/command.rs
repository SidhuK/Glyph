use super::{motion::Motion, object::Object};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Replace,
    Visual,
    VisualLine,
    VisualBlock,
}

impl Mode {
    pub fn context(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Insert | Self::Replace => "insert",
            Self::Visual | Self::VisualLine | Self::VisualBlock => "visual",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Insert => "INSERT",
            Self::Replace => "REPLACE",
            Self::Visual => "VISUAL",
            Self::VisualLine => "VISUAL LINE",
            Self::VisualBlock => "VISUAL BLOCK",
        }
    }

    pub fn is_visual(self) -> bool {
        matches!(self, Self::Visual | Self::VisualLine | Self::VisualBlock)
    }

    pub fn types(self) -> bool {
        matches!(self, Self::Insert | Self::Replace)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
    Reindent,
    Lower,
    Upper,
    Swap,
    Rotate,
    Wrap { stay: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Motion(Motion),
    Object { object: Object, around: bool },
    Lines,
    Selection,
    SelectedLines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertAt {
    Cursor,
    After,
    FirstText,
    LineStart,
    LineEnd,
    LastPlace,
    LineBelow,
    LineAbove,
    SelectionStart,
    SelectionEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    Command,
    Search,
    SearchBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Rows(isize),
    RowEdge { end: bool },
    HalfPage { down: bool },
    Page { down: bool },
    Scroll { down: bool },
    Bring { place: Place, first_text: bool },
    Go(Place),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Insert(InsertAt),
    Replacing,
    Visual(Mode),
    Reselect,
    OtherEnd,
    Select {
        object: Object,
        around: bool,
    },
    SelectFound {
        same_way: bool,
    },
    Paste {
        after: bool,
        follow: bool,
        indent: bool,
    },
    Letter(char),
    Join {
        spaces: bool,
    },
    Undo,
    Redo,
    Repeat,
    Add {
        up: bool,
    },
    Mark(char),
    Record(char),
    StopRecording,
    Play(char),
    Jump {
        older: bool,
    },
    Ask(Prompt),
    View(View),
    Stop,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Move(Motion),
    Operate(Operator, Target),
    Act(Act),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub register: Option<char>,
    pub count: Option<usize>,
    pub what: What,
}

impl Command {
    pub fn times(&self) -> usize {
        self.count.unwrap_or(1).max(1)
    }

    pub fn repeats(&self) -> bool {
        match self.what {
            What::Move(_) => false,
            What::Operate(operator, _) => operator != Operator::Yank,
            What::Act(act) => matches!(
                act,
                Act::Insert(_)
                    | Act::Replacing
                    | Act::Paste { .. }
                    | Act::Letter(_)
                    | Act::Join { .. }
                    | Act::Add { .. }
            ),
        }
    }
}
