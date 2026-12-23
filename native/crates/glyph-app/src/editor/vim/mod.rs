mod act;
mod address;
mod answer;
mod apply;
mod area;
mod command;
mod confirm;
mod engine;
mod ex;
mod expand;
mod extension;
mod follow;
mod insert;
mod key;
mod keys;
mod maps;
mod motion;
mod object;
mod on_lines;
mod operate;
mod options;
mod outcome;
mod parse;
mod parse_acts;
mod paste;
mod prose;
mod reach;
mod registers;
mod reindent;
mod search;
mod sheet;
mod substitute;
mod tag;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_changed_keys;
mod typing;
mod words;

#[cfg(test)]
pub use command::Mode;
pub use command::{Place, Prompt, View};
pub use extension::{Painted, VIM, VimState};
pub use key::Key;
pub use keys::{VimKey, bind_keys};
pub use outcome::{Effect, Message};
