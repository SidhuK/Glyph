use std::collections::BTreeMap;

use super::key::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapMode {
    Normal,
    Visual,
    Waiting,
    Insert,
}

#[derive(Clone, Debug)]
pub struct Mapping {
    pub id: usize,
    pub from: Vec<Key>,
    pub to: Vec<Key>,
    pub mode: Option<MapMode>,
    pub is_final: bool,
}

#[derive(Clone, Debug)]
pub enum NamedMap {
    Line(String),
    Keys(Vec<Key>),
}

pub enum Found {
    Whole(Mapping),
    Start,
    Nothing,
}

#[derive(Default)]
pub struct Maps {
    made: usize,
    keys: Vec<Mapping>,
    names: BTreeMap<String, NamedMap>,
}

impl Mapping {
    fn listens(&self, mode: MapMode) -> bool {
        match self.mode {
            None => mode != MapMode::Insert,
            Some(own) => own == mode,
        }
    }
}

impl Maps {
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn add(&mut self, from: Vec<Key>, to: Vec<Key>, mode: Option<MapMode>, is_final: bool) {
        self.made += 1;
        self.keys.push(Mapping {
            id: self.made,
            from,
            to,
            mode,
            is_final,
        });
    }

    pub fn add_name(&mut self, name: &str, to: NamedMap) {
        self.names.insert(name.to_owned(), to);
    }

    pub fn named(&self, name: &str) -> Option<&NamedMap> {
        self.names.get(name)
    }

    pub fn remove(&mut self, from: &[Key]) -> bool {
        let is_it = |map: &Mapping| map.from == from && map.mode.is_none();
        let at = self.keys.iter().rposition(is_it);
        at.map(|at| self.keys.remove(at)).is_some()
    }

    pub fn remove_name(&mut self, name: &str) -> bool {
        self.names.remove(name).is_some()
    }

    pub fn clear(&mut self, mode: Option<MapMode>) {
        let Some(mode) = mode else {
            return self.keys.clear();
        };
        for map in std::mem::take(&mut self.keys) {
            match map.mode {
                Some(own) if own == mode => {}
                Some(_) => self.keys.push(map),
                None => {
                    let modes = [MapMode::Normal, MapMode::Visual, MapMode::Insert];
                    for other in modes.into_iter().filter(|other| *other != mode) {
                        self.add(map.from.clone(), map.to.clone(), Some(other), map.is_final);
                    }
                }
            }
        }
    }

    pub fn find(&self, pressed: &[Key], mode: MapMode) -> Found {
        let mut starts = false;
        for map in self.keys.iter().rev().filter(|map| map.listens(mode)) {
            if map.from == pressed {
                return Found::Whole(map.clone());
            }
            starts |= map.from.starts_with(pressed);
        }
        match starts {
            true => Found::Start,
            false => Found::Nothing,
        }
    }
}
