use super::command::{Prompt, View};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    NotFound(String),
    Unknown(String),
    Invalid(String),
    InvalidMapping(String),
    NoMapping(String),
    UnknownOption(String),
    InvalidOption(String),
    Replaced(usize, String),
    Listing(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Undo(usize),
    Redo(usize),
    View(View, Option<usize>),
    Ask(Prompt, String),
    Highlight(Option<(String, bool)>),
    Save,
    Close,
    Say(Message),
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub begins: bool,
    pub ends: bool,
    pub failed: bool,
    pub effects: Vec<Effect>,
}

impl Outcome {
    pub fn fail(&mut self) {
        self.failed = true;
    }

    pub fn begin(&mut self) {
        self.begins = true;
    }

    pub fn end(&mut self) {
        if self.begins {
            self.begins = false;
        } else {
            self.ends = true;
        }
    }
}
