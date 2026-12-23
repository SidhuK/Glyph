use std::collections::HashMap;

use super::key::Key;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Letters,
    Lines,
    Block,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub text: String,
    pub shape: Shape,
}

pub trait Clipboard {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str);
}

const UNNAMED: char = '"';
const SMALL: char = '-';

#[derive(Default)]
pub struct Registers {
    held: HashMap<char, Held>,
    macros: HashMap<char, Vec<Key>>,
}

impl Registers {
    pub fn store(
        &mut self,
        name: Option<char>,
        held: Held,
        yanked: bool,
        clipboard: &mut dyn Clipboard,
    ) {
        match name {
            Some('_') => return,
            Some(name @ ('+' | '*')) => {
                clipboard.write(&held.text);
                self.held.insert(name, held.clone());
            }
            Some(name) if name.is_uppercase() => {
                let name = name.to_ascii_lowercase();
                let old = self.held.entry(name).or_default();
                let lines = Shape::Lines;
                if held.shape == lines && old.shape != lines && !old.text.is_empty() {
                    old.text.push('\n');
                }
                if old.shape == lines && held.shape != lines {
                    old.text.push_str(&held.text);
                    old.text.push('\n');
                } else {
                    old.text.push_str(&held.text);
                }
                if held.shape == lines {
                    old.shape = lines;
                }
                let whole = old.clone();
                self.held.insert(UNNAMED, whole);
                return;
            }
            Some(name) if name != UNNAMED => {
                self.held.insert(name, held.clone());
            }
            _ if yanked => {
                self.held.insert('0', held.clone());
            }
            _ if held.text.contains('\n') => {
                for place in ('1'..'9').rev() {
                    if let Some(older) = self.held.remove(&place) {
                        self.held.insert(char::from(place as u8 + 1), older);
                    }
                }
                self.held.insert('1', held.clone());
            }
            _ => {
                self.held.insert(SMALL, held.clone());
            }
        }
        self.held.insert(UNNAMED, held);
    }

    pub fn note(&mut self, name: char, text: &str) {
        let held = Held {
            text: text.to_owned(),
            shape: Shape::Letters,
        };
        self.held.insert(name, held);
    }

    pub fn get(&self, name: Option<char>, clipboard: &mut dyn Clipboard) -> Option<Held> {
        let name = name.unwrap_or(UNNAMED).to_ascii_lowercase();
        if !matches!(name, '+' | '*') {
            return self.held.get(&name).cloned();
        }
        let text = clipboard.read()?.replace("\r\n", "\n");
        if let Some(held) = self.held.get(&name)
            && held.text == text
        {
            return Some(held.clone());
        }
        let shape = match text.ends_with('\n') {
            true => Shape::Lines,
            false => Shape::Letters,
        };
        Some(Held { text, shape })
    }

    pub fn record(&mut self, name: char, keys: Vec<Key>) {
        if name.is_uppercase() {
            let old = self.macros.entry(name.to_ascii_lowercase()).or_default();
            old.extend(keys);
        } else {
            self.macros.insert(name, keys);
        }
    }

    pub fn recorded(&self, name: char) -> Option<&Vec<Key>> {
        self.macros.get(&name.to_ascii_lowercase())
    }

    pub fn listed(&self) -> Vec<(char, String)> {
        let mut all: Vec<_> = self
            .held
            .iter()
            .map(|(name, held)| (*name, held.text.clone()))
            .collect();
        all.sort();
        all
    }
}
