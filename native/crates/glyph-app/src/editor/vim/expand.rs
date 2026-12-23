use std::time::Instant;

use super::{
    engine::{Desk, Engine},
    key::{Key, keys_of},
    maps::{Found, MapMode, Mapping, NamedMap},
    outcome::Message,
    parse::Reader,
    sheet::Spot,
};

const MAKERS: [(&str, &str, Option<MapMode>, bool); 10] = [
    ("map", "map", None, false),
    ("nmap", "nm", Some(MapMode::Normal), false),
    ("vmap", "vm", Some(MapMode::Visual), false),
    ("omap", "om", Some(MapMode::Waiting), false),
    ("imap", "im", Some(MapMode::Insert), false),
    ("noremap", "no", None, true),
    ("nnoremap", "nn", Some(MapMode::Normal), true),
    ("vnoremap", "vn", Some(MapMode::Visual), true),
    ("onoremap", "ono", Some(MapMode::Waiting), true),
    ("inoremap", "ino", Some(MapMode::Insert), true),
];
const CLEARERS: [(&str, &str, Option<MapMode>); 5] = [
    ("mapclear", "mapc", None),
    ("nmapclear", "nmapc", Some(MapMode::Normal)),
    ("vmapclear", "vmapc", Some(MapMode::Visual)),
    ("omapclear", "omapc", Some(MapMode::Waiting)),
    ("imapclear", "imapc", Some(MapMode::Insert)),
];

#[derive(Default)]
pub struct Heard {
    keys: Vec<Key>,
    at: Option<Instant>,
    whole: Option<Mapping>,
}

#[derive(Default)]
pub struct Expanding {
    running: Vec<usize>,
    is_final: bool,
}

pub(super) enum Mapped {
    Whole { start: usize, mapping: Mapping },
    Start,
    Nothing,
}

fn is_literal(waiting: &[Key]) -> bool {
    matches!(
        waiting,
        [Key::Char('f' | 'F' | 't' | 'T' | 'r' | 'm' | '\'' | '`')]
    )
}

impl Engine {
    fn unmapped_part(&self) -> (usize, MapMode) {
        let visual = self.mode.is_visual();
        let mut reader = Reader {
            keys: &self.keys,
            visual,
            recording: false,
        };
        let mut mode = if visual {
            MapMode::Visual
        } else {
            MapMode::Normal
        };
        reader.count();
        while let [Key::Char('"'), _, rest @ ..] = reader.keys {
            reader.keys = rest;
            reader.count();
        }
        let held = reader.keys;
        let operator = match (visual, held.split_first()) {
            (false, Some((key, rest))) => {
                reader.keys = rest;
                reader.operator(*key).ok().flatten()
            }
            _ => None,
        };
        if operator.is_some() {
            mode = MapMode::Waiting;
            reader.count();
        } else {
            reader.keys = held;
        }
        (self.keys.len() - reader.keys.len(), mode)
    }

    pub(super) fn langmapped(&self, key: Key) -> Key {
        let Key::Char(letter) = key else {
            return key;
        };
        let (start, _) = self.unmapped_part();
        match self.depth > 0 || is_literal(&self.keys[start..]) {
            true => key,
            false => Key::Char(self.options.letter(letter)),
        }
    }

    pub(super) fn mapped(&self) -> Mapped {
        if self.maps.is_empty() || self.expanding.is_final {
            return Mapped::Nothing;
        }
        let (start, mode) = self.unmapped_part();
        let pressed = &self.keys[start..];
        if (pressed.is_empty(), mode) == (true, MapMode::Waiting)
            && let Some((operator, _)) = self.keys.split_last()
            && !matches!(operator, Key::Char('0'..='9'))
            && let Found::Whole(mapping) = self.maps.find(&[*operator], MapMode::Normal)
        {
            let start = start - 1;
            return Mapped::Whole { start, mapping };
        }
        if pressed.is_empty() || (mode == MapMode::Visual && pressed[0] == Key::Escape) {
            return Mapped::Nothing;
        }
        match self.maps.find(pressed, mode) {
            Found::Whole(mapping) => Mapped::Whole { start, mapping },
            Found::Start => Mapped::Start,
            Found::Nothing => Mapped::Nothing,
        }
    }

    pub(super) fn expand(&mut self, mapping: &Mapping, desk: &mut Desk) {
        if self.expanding.running.contains(&mapping.id) {
            return;
        }
        let was_final = std::mem::replace(&mut self.expanding.is_final, mapping.is_final);
        self.expanding.running.push(mapping.id);
        self.play(&mapping.to, 1, desk);
        self.expanding.running.pop();
        self.expanding.is_final = was_final;
    }

    pub fn completes(&mut self, key: Key) -> bool {
        let heard = &mut self.heard;
        let now = Instant::now();
        let waited = heard.at.map(|at| now.duration_since(at).as_millis());
        if waited.is_some_and(|waited| waited > u128::from(self.options.escape_wait)) {
            heard.keys.clear();
        }
        heard.at = Some(now);
        heard.keys.push(key);
        heard.whole = None;
        match self.maps.find(&heard.keys, MapMode::Insert) {
            Found::Whole(mapping) => {
                heard.keys.clear();
                heard.whole = Some(mapping);
            }
            Found::Start => {}
            Found::Nothing => heard.keys.clear(),
        }
        heard.whole.is_some()
    }

    pub(super) fn finish_heard(&mut self, key: Key, desk: &mut Desk) -> bool {
        if self.depth > 0 || self.waits_for_register {
            return false;
        }
        if self.heard.whole.is_none() {
            self.completes(key);
        }
        let Some(mapping) = self.heard.whole.take() else {
            return false;
        };
        let before = &mapping.from[..mapping.from.len() - 1];
        let typed: Option<String> = before
            .iter()
            .map(|key| match key {
                Key::Char(letter) => Some(*letter),
                _ => None,
            })
            .collect();
        let cursor = desk.sheet.cursor;
        let column = cursor.column.saturating_sub(before.len());
        let start = Spot::new(cursor.line, column);
        if typed != Some(desk.sheet.text(start, cursor)) {
            return false;
        }
        self.erase(start, desk);
        self.expand(&mapping, desk);
        true
    }

    pub(super) fn forget_heard(&mut self) {
        self.heard = Heard::default();
    }

    pub(super) fn change_maps(
        &mut self,
        name: &str,
        argument: &str,
    ) -> Option<Result<(), Message>> {
        let is = |full: &str, short: &str| full.starts_with(name) && name.starts_with(short);
        if let Some((.., mode, is_final)) = MAKERS.iter().find(|maker| is(maker.0, maker.1)) {
            let made = self.map(argument, *mode, *is_final);
            let refused = || Message::InvalidMapping(format!("{name} {argument}"));
            return Some(made.ok_or_else(refused));
        }
        if let Some((.., mode)) = CLEARERS.iter().find(|clearer| is(clearer.0, clearer.1)) {
            self.maps.clear(*mode);
            return Some(Ok(()));
        }
        if name != "unmap" {
            return None;
        }
        let from = argument.split_whitespace().next().unwrap_or_default();
        let removed = match from.strip_prefix(':') {
            Some(command) if !command.is_empty() => self.maps.remove_name(command),
            _ => self.maps.remove(&keys_of(from)),
        };
        let missing = || Message::NoMapping(from.to_owned());
        Some(removed.then_some(()).ok_or_else(missing))
    }

    fn map(&mut self, argument: &str, mode: Option<MapMode>, is_final: bool) -> Option<()> {
        let mut words = argument.split_whitespace();
        let (from, to) = (words.next()?, words.next()?);
        match from.strip_prefix(':') {
            Some(command) if !command.is_empty() => {
                if mode.is_some() {
                    return None;
                }
                let to = match to.strip_prefix(':') {
                    Some(line) if !line.is_empty() => NamedMap::Line(line.to_owned()),
                    _ => NamedMap::Keys(keys_of(to)),
                };
                self.maps.add_name(command, to);
            }
            _ => self.maps.add(keys_of(from), keys_of(to), mode, is_final),
        }
        Some(())
    }

    pub(super) fn run_named_map(&mut self, name: &str, desk: &mut Desk) -> bool {
        let Some(to) = self.maps.named(name).cloned() else {
            return false;
        };
        match to {
            NamedMap::Keys(keys) => self.play(&keys, 1, desk),
            NamedMap::Line(line) => {
                let keys: Vec<_> = [Key::Char(':')]
                    .into_iter()
                    .chain(line.chars().map(Key::Char))
                    .chain([Key::Enter])
                    .collect();
                let was_final = std::mem::replace(&mut self.expanding.is_final, true);
                self.play(&keys, 1, desk);
                self.expanding.is_final = was_final;
            }
        }
        true
    }
}
