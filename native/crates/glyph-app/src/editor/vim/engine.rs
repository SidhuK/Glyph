use std::collections::BTreeMap;

use super::{
    command::{Act, Command, Mode, Prompt, Target, What},
    confirm::Confirm,
    expand::{Expanding, Heard, Mapped},
    key::Key,
    maps::Maps,
    motion::{Motion, Sought},
    options::Options,
    outcome::{Effect, Outcome},
    parse::{Stop, parse},
    registers::{Clipboard, Registers},
    search::Search,
    sheet::{Sheet, Spot},
    typing::Typing,
};

const DEEPEST: usize = 50;

#[derive(Clone, Copy, Debug)]
pub struct Extent {
    pub mode: Mode,
    pub lines: usize,
    pub columns: usize,
    pub to_line_end: bool,
}

#[derive(Clone, Debug)]
pub struct Done {
    pub command: Command,
    pub typed: String,
    pub extent: Option<Extent>,
}

#[derive(Default)]
pub struct Engine {
    pub mode: Mode,
    pub anchor: Spot,
    pub registers: Registers,
    pub search: Option<Search>,
    pub maps: Maps,
    pub options: Options,
    pub(super) text_width: Option<usize>,
    pub(super) confirm: Option<Confirm>,
    pub(super) heard: Heard,
    pub(super) expanding: Expanding,
    pub(super) keys: Vec<Key>,
    pub(super) column: Option<usize>,
    pub(super) marks: BTreeMap<char, Spot>,
    pub(super) placed: Vec<(char, Spot)>,
    pub(super) jumps: Vec<Spot>,
    pub(super) jump_at: usize,
    pub(super) typing: Option<Typing>,
    pub(super) done: Option<Done>,
    pub(super) replay: Option<String>,
    pub(super) recording: Option<(char, Vec<Key>)>,
    pub(super) last_visual: Mode,
    pub(super) last_line: Option<String>,
    pub(super) last_substitute: Option<String>,
    pub(super) waits_for_register: bool,
    pub(super) once: bool,
    pub(super) sought: Option<Sought>,
    pub(super) waiting: Option<Command>,
    pub(super) last_played: Option<char>,
    pub(super) depth: usize,
}

pub struct Desk<'a, 'b> {
    pub sheet: &'a mut Sheet<'b>,
    pub clipboard: &'a mut dyn Clipboard,
    pub out: Outcome,
}

impl Engine {
    pub fn is_idle(&self) -> bool {
        self.keys.is_empty() && self.mode == Mode::Normal && !self.once
    }

    pub fn takes_typing(&self) -> bool {
        self.mode.types() && !self.waits_for_register
    }

    pub fn recording(&self) -> Option<char> {
        self.recording.as_ref().map(|(name, _)| *name)
    }

    pub fn forget_keys(&mut self) {
        self.keys.clear();
        self.waiting = None;
        self.confirm = None;
    }

    pub fn to_line_end(&self) -> bool {
        self.column == Some(usize::MAX)
    }

    pub fn spots_mut(&mut self) -> impl Iterator<Item = &mut Spot> {
        self.marks
            .values_mut()
            .chain(&mut self.jumps)
            .chain([&mut self.anchor])
    }

    pub fn typing_from(&mut self) -> Option<&mut Spot> {
        self.typing.as_mut().map(|typing| &mut typing.from)
    }

    pub fn press(&mut self, key: Key, sheet: &mut Sheet, clipboard: &mut dyn Clipboard) -> Outcome {
        let mut desk = Desk {
            sheet,
            clipboard,
            out: Outcome::default(),
        };
        self.take(key, &mut desk);
        self.settle(&mut desk);
        desk.out
    }

    pub(super) fn settle(&mut self, desk: &mut Desk) {
        if let Some(change) = desk.sheet.change() {
            let (old, new) = (change.lines.len(), change.text.len());
            for spot in self.marks.values_mut().chain(&mut self.jumps) {
                if spot.line >= change.lines.end {
                    spot.line = spot.line - old + new;
                } else if spot.line >= change.lines.start {
                    spot.line = spot.line.min(change.lines.start + new.max(1) - 1);
                }
            }
        }
        self.marks.extend(self.placed.drain(..));
        desk.sheet.cursor = match self.mode {
            Mode::Normal => desk.sheet.resting(desk.sheet.cursor),
            _ => desk.sheet.inside(desk.sheet.cursor),
        };
    }

    pub(super) fn take(&mut self, key: Key, desk: &mut Desk) {
        if self.mode.types() {
            return self.type_key(key, desk);
        }
        if self.depth == 0
            && let Some((_, keys)) = &mut self.recording
        {
            keys.push(key);
        }
        if let Some(confirm) = self.confirm.take() {
            return self.confirm_key(confirm, key, desk);
        }
        if key == Key::Nothing {
            return;
        }
        if key == Key::Escape && !self.keys.is_empty() {
            self.keys.clear();
            return desk.out.fail();
        }
        let key = self.langmapped(key);
        self.keys.push(key);
        let waits = match self.mapped() {
            Mapped::Whole { start, mapping } => {
                self.keys.truncate(start);
                return self.expand(&mapping, desk);
            }
            Mapped::Start => true,
            Mapped::Nothing => false,
        };
        if let (false, Some(Key::Arrow(letter))) = (waits, self.keys.last().copied()) {
            self.keys.pop();
            self.keys.push(Key::Char(letter));
        }
        let read = parse(&self.keys, self.mode.is_visual(), self.recording.is_some());
        match read {
            Err(Stop::More) => {}
            Err(Stop::Unknown) if waits => {}
            Err(Stop::Unknown) => {
                self.keys.clear();
                desk.out.fail();
            }
            Ok(command) => {
                self.keys.clear();
                self.run(command, desk);
                if self.once && !self.mode.types() && self.keys.is_empty() && !self.mode.is_visual()
                {
                    self.once = false;
                    self.type_on(desk);
                }
            }
        }
    }

    pub(super) fn run(&mut self, command: Command, desk: &mut Desk) {
        let vertical = matches!(command.what, What::Move(Motion::Down | Motion::Up));
        let keeps_column = matches!(
            command.what,
            What::Act(Act::OtherEnd | Act::Visual(_) | Act::Ask(_))
        );
        let extent = self.extent(desk.sheet);
        if command.repeats() && self.replay.is_none() {
            self.done = Some(Done {
                command,
                typed: String::new(),
                extent,
            });
        }
        match command.what {
            What::Move(motion) => match self.reach(motion, command.count, desk, false) {
                Some(spot) => desk.sheet.cursor = spot,
                None => desk.out.fail(),
            },
            What::Operate(_, Target::Motion(Motion::Asked { forward })) => {
                self.waiting = Some(command);
                let prompt = match forward {
                    true => Prompt::Search,
                    false => Prompt::SearchBack,
                };
                desk.out.effects.push(Effect::Ask(prompt, String::new()));
            }
            What::Operate(operator, target) => self.operate(command, operator, target, desk),
            What::Act(act) => self.act(command, act, desk),
        }
        if !vertical && !keeps_column {
            let ends = matches!(command.what, What::Move(Motion::LineEnd));
            self.column = ends.then_some(usize::MAX);
        }
    }

    pub(super) fn play(&mut self, keys: &[Key], times: usize, desk: &mut Desk) {
        if self.depth >= DEEPEST {
            return desk.out.fail();
        }
        self.depth += 1;
        for _ in 0..times {
            let mut keys = keys.iter().copied();
            while let Some(key) = keys.next() {
                self.take(key, desk);
                if desk.out.failed {
                    break;
                }
                if let Some(Effect::Ask(prompt, lead)) = desk.out.effects.last().cloned() {
                    desk.out.effects.pop();
                    let mut text = lead;
                    let mut is_sent = false;
                    for key in keys.by_ref() {
                        match key {
                            Key::Char(letter) => text.push(letter),
                            Key::Enter => {
                                is_sent = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    match is_sent {
                        true => self.reply(prompt, &text, desk),
                        false => desk.out.effects.push(Effect::Ask(prompt, text)),
                    }
                }
                desk.sheet.cursor = match self.mode {
                    Mode::Normal => desk.sheet.resting(desk.sheet.cursor),
                    _ => desk.sheet.inside(desk.sheet.cursor),
                };
            }
            if desk.out.failed {
                break;
            }
        }
        self.depth -= 1;
    }

    pub(super) fn play_register(&mut self, name: char, times: usize, desk: &mut Desk) {
        let name = match name {
            '@' => self.last_played,
            name => Some(name),
        };
        let keys = name.and_then(|name| {
            if name == ':' {
                let line = self.last_line.clone()?;
                let mut keys = vec![Key::Char(':')];
                keys.extend(line.chars().map(Key::Char));
                keys.push(Key::Enter);
                return Some(keys);
            }
            self.registers.recorded(name).cloned()
        });
        let Some(keys) = keys else {
            return desk.out.fail();
        };
        self.last_played = name;
        self.play(&keys, times, desk);
        if self.depth == 0 {
            desk.out.failed = false;
        }
    }
}
