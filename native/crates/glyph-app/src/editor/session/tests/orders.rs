use std::collections::BTreeSet;

use gpui::{Subscription, TestAppContext};
use markraft_core::{
    EditorState, EditorStateConfig, Node, Selection, TransactionSpec,
    commands::{self, Command},
};

use super::{Conflicts, Fixture, conflicts_of, finish, wait};
use crate::editor::{
    EditorMode,
    host::memory::MemoryHost,
    session::{
        AUTOSAVE_DELAY, AUTOSAVE_LIMIT, EXTERNAL_RELOAD_DELAY, SaveState, closing::Unwritten,
    },
    text::{markdown, raw_lines},
};

const NOTE: &str = "one\n\ntwo\n\nsix";
const PLACES: [&str; 3] = ["one", "two", "six"];
const STEPS: usize = 40;

struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 40).unwrap_or(0) % sides
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.below(choices.len())]
    }
}

fn written(line: &Node) -> String {
    line.children().filter_map(Node::text).collect()
}

struct Pane {
    note: Fixture,
    conflicts: Conflicts,
    typed: Vec<String>,
    _subscription: Subscription,
}

impl Pane {
    fn open(host: MemoryHost, cx: &mut TestAppContext) -> Self {
        let note = Fixture::on(host, cx);
        let (conflicts, _subscription) = conflicts_of(&note.session, cx);
        Self {
            note,
            conflicts,
            typed: Vec::new(),
            _subscription,
        }
    }

    fn text(&self, cx: &TestAppContext) -> String {
        let text = self.note.session.read_with(cx, |session, _| session.text());
        text.expect("the note can be written")
    }

    fn catch_up(&mut self, cx: &TestAppContext) {
        let (doc, mode) = self.note.session.read_with(cx, |session, _| {
            let doc = session.document().cloned().expect("the note is open");
            (doc, session.mode())
        });
        if doc.ptr_eq(self.note.state.doc()) {
            return;
        }
        let config = match mode.is_raw() {
            true => EditorStateConfig::new(raw_lines::schema().clone()),
            false => EditorStateConfig::new(markdown::schema().clone())
                .extensions(markdown::extensions()),
        };
        self.note.state = EditorState::create(config.doc(doc)).expect("a valid state");
    }

    fn find(&self, wanted: &str) -> Option<usize> {
        let mut before = 0;
        for line in self.note.state.doc().children() {
            if let Some(at) = written(line).find(wanted) {
                return Some(before + 1 + at);
            }
            before += line.node_size();
        }
        None
    }

    fn run(&mut self, at: usize, command: &Command, cx: &mut TestAppContext) {
        let state = &self.note.state;
        let caret = TransactionSpec::new().selection(Selection::cursor(at));
        let state = state.apply(&state.update([caret]).expect("a caret"));
        let transaction = state
            .update([command(&state).expect("a text edit")])
            .expect("an edit");
        let next = state.apply(&transaction);
        self.note.session.update(cx, |session, cx| {
            session.accept(&[transaction]).expect("a writable edit");
            session.edited(next.doc().clone(), cx);
        });
        self.note.state = next;
    }
}

struct Story {
    host: MemoryHost,
    panes: Vec<Pane>,
    dice: Dice,
    words: usize,
    owed: BTreeSet<String>,
    taken_back: BTreeSet<String>,
    log: Vec<String>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace().filter(|word| {
        let digits = word.strip_prefix(['w', 'd']).unwrap_or_default();
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

impl Story {
    fn next_word(&mut self, prefix: char) -> String {
        self.words += 1;
        format!("{prefix}{}", self.words)
    }

    fn forgive(&mut self, text: &str) {
        for word in words(text) {
            self.owed.remove(word);
            self.taken_back.remove(word);
        }
    }

    fn choose(&mut self, kept: &str, dropped: &str) {
        let owed = self.owed.clone();
        self.forgive(dropped);
        for word in words(kept) {
            self.taken_back.remove(word);
        }
        let kept = words(kept).filter(|word| owed.contains(*word));
        self.owed.extend(kept.map(str::to_owned));
    }

    fn type_a_word(&mut self, pane: usize, cx: &mut TestAppContext) {
        let place = self.dice.pick(&PLACES);
        let word = self.next_word('w');
        self.panes[pane].catch_up(cx);
        let Some(at) = self.panes[pane].find(place) else {
            return;
        };
        self.log.push(format!("{pane} types {word} at {place}"));
        let insert = commands::insert_text(&format!(" {word}"));
        self.panes[pane].run(at + place.len(), &insert, cx);
        self.panes[pane].typed.push(word.clone());
        self.owed.insert(word);
    }

    fn take_a_word_back(&mut self, pane: usize, cx: &mut TestAppContext) {
        let Some(word) = self.panes[pane].typed.pop() else {
            return;
        };
        self.panes[pane].catch_up(cx);
        let Some(at) = self.panes[pane].find(&format!(" {word}")) else {
            return;
        };
        self.log.push(format!("{pane} takes {word} back"));
        let delete = commands::delete_range(at, at + word.len() + 1);
        self.panes[pane].run(at, &delete, cx);
        self.owed.remove(&word);
        if self.panes.len() == 1 {
            self.taken_back.insert(word);
        }
    }

    fn change_the_file(&mut self) {
        let place = self.dice.pick(&PLACES);
        let word = self.next_word('d');
        self.log.push(format!("the file gets {word} at {place}"));
        let text = self
            .host
            .text()
            .replacen(place, &format!("{place} {word}"), 1);
        match self.dice.below(4) {
            0 => self.host.change_unseen(&text),
            _ => self.host.change_outside(&text),
        }
        self.owed.insert(word);
    }

    fn remove_the_file(&mut self) {
        self.log.push("the file is removed".into());
        self.forgive(&self.host.text());
        self.host.remove();
    }

    fn settle_conflict(&mut self, pane: usize, cx: &mut TestAppContext) {
        let shown = &self.panes[pane];
        let Some(found) = shown.conflicts.borrow_mut().pop() else {
            return;
        };
        if shown.note.save_state(cx) != SaveState::Conflict {
            return;
        }
        let ours = shown.text(cx);
        let session = shown.note.session.clone();
        if self.dice.below(2) == 0 {
            self.log.push(format!("{pane} keeps its text"));
            self.choose(&ours, &found.text);
            session.update(cx, |session, cx| session.overwrite(found, cx));
        } else {
            self.log.push(format!("{pane} takes the file"));
            self.choose(&found.text, &ours);
            session.update(cx, |session, cx| session.give_way_to(found, cx));
        }
    }

    fn discard(&mut self, pane: usize, cx: &mut TestAppContext) {
        self.log.push(format!("{pane} discards its edits"));
        let ours = self.panes[pane].text(cx);
        self.choose(&self.host.text(), &ours);
        self.taken_back.clear();
        let session = self.panes[pane].note.session.clone();
        session.update(cx, |session, cx| session.give_up(cx));
    }

    fn reopen(&mut self, pane: usize, cx: &mut TestAppContext) {
        self.log.push(format!("{pane} closes and opens"));
        if self.host.is_missing() {
            self.host.change_outside(&self.host.text());
        }
        drop(self.panes.remove(pane));
        cx.update(|_| {});
        if self.dice.below(2) == 0 {
            self.host.fail_with(None);
        }
        self.panes.insert(pane, Pane::open(self.host.clone(), cx));
    }

    fn step(&mut self, cx: &mut TestAppContext) {
        let pane = self.dice.below(self.panes.len());
        let session = self.panes[pane].note.session.clone();
        match self.dice.below(21) {
            0..=5 => self.type_a_word(pane, cx),
            6 => self.take_a_word_back(pane, cx),
            7..=8 => self.change_the_file(),
            9 => {
                self.log.push(format!("{pane} saves"));
                session.update(cx, |session, cx| session.save(cx));
            }
            10 => {
                let mode = self.dice.pick(&[EditorMode::Raw, EditorMode::Edit]);
                self.log.push(format!("{pane} shows {mode:?}"));
                session
                    .update(cx, |session, cx| session.switch_mode(mode, cx))
                    .detach();
            }
            11 => {
                drop(session);
                self.reopen(pane, cx);
            }
            12 => {
                let failure = self.dice.pick(&[None, None, Some("disk full")]);
                self.log.push(format!("writing: {failure:?}"));
                self.host.fail_with(failure);
                self.host.refuse_copies(self.dice.below(2) == 0);
            }
            13 if self.dice.below(3) == 0 => self.remove_the_file(),
            14 => self.settle_conflict(pane, cx),
            20 => {
                self.log.push("something panics".into());
                cx.update(|cx| Unwritten::of(cx).rescue());
            }
            17 if self.dice.below(3) == 0 => self.discard(pane, cx),
            15 | 16 => {
                let ticks = self.dice.below(4);
                self.log.push(format!("{ticks} ticks"));
                for _ in 0..ticks {
                    cx.executor().tick();
                }
            }
            _ => {
                let delay = self.dice.pick(&[
                    EXTERNAL_RELOAD_DELAY / 3,
                    EXTERNAL_RELOAD_DELAY,
                    AUTOSAVE_DELAY,
                    AUTOSAVE_LIMIT,
                ]);
                self.log.push(format!("{delay:?} pass"));
                wait(delay, cx);
            }
        }
    }

    fn check_that_no_word_is_lost(&self) {
        let (text, copies) = (self.host.text(), self.host.copies().join("\n"));
        let story = self.log.join("\n");
        for word in &self.owed {
            let kept = words(&text).chain(words(&copies)).any(|kept| kept == word);
            assert!(kept, "{word} is lost from {text:?} and {copies:?}\n{story}");
        }
    }

    fn crash(mut self, cx: &mut TestAppContext) {
        self.log.push("the app crashes".into());
        self.host.fail_with(None);
        self.host.refuse_copies(false);
        cx.update(|cx| Unwritten::of(cx).rescue());
        self.check_that_no_word_is_lost();
        self.panes.clear();
        cx.update(|_| {});
        finish(cx);
    }

    fn finish(mut self, cx: &mut TestAppContext) {
        self.host.fail_with(None);
        self.host.refuse_copies(false);
        for _ in 0..12 {
            for pane in 0..self.panes.len() {
                self.settle_conflict(pane, cx);
                let session = self.panes[pane].note.session.clone();
                session.update(cx, |session, cx| {
                    session.save(cx);
                    session.look_at_disk(cx);
                });
            }
            wait(AUTOSAVE_LIMIT, cx);
        }
        let text = self.host.text();
        let story = self.log.join("\n");
        if !self.host.is_missing() {
            for pane in &self.panes {
                assert_eq!(pane.text(cx), text, "the note shows the file\n{story}");
            }
        }
        self.panes.clear();
        cx.update(|_| {});
        finish(cx);
        self.check_that_no_word_is_lost();
        let text = self.host.text();
        let copies = self.host.copies().join("\n");
        let mut seen = BTreeSet::new();
        for word in words(&text) {
            assert!(seen.insert(word), "{word} is doubled in {text:?}\n{story}");
            let is_back = copies.is_empty() && self.taken_back.contains(word);
            assert!(!is_back, "{word} came back in {text:?}\n{story}");
        }
    }
}

fn story(seed: u64, panes: usize, steps: usize, cx: &mut TestAppContext) -> Story {
    let host = MemoryHost::new(NOTE);
    let mut story = Story {
        panes: (0..panes).map(|_| Pane::open(host.clone(), cx)).collect(),
        host,
        dice: Dice(seed),
        words: 0,
        owed: BTreeSet::new(),
        taken_back: BTreeSet::new(),
        log: vec![format!("seed {seed}")],
    };
    for _ in 0..steps {
        story.step(cx);
    }
    story
}

fn play(seed: u64, panes: usize, cx: &mut TestAppContext) {
    story(seed, panes, STEPS, cx).finish(cx);
}

fn seeds() -> std::ops::Range<u64> {
    let wanted = std::env::var("STORIES").ok();
    0..wanted.and_then(|wanted| wanted.parse().ok()).unwrap_or(60)
}

#[gpui::test]
fn no_order_of_events_loses_a_word(cx: &mut TestAppContext) {
    for seed in seeds() {
        play(seed, 1, cx);
    }
}

#[gpui::test]
fn two_panes_on_one_note_lose_no_word(cx: &mut TestAppContext) {
    for seed in seeds() {
        play(seed, 2, cx);
    }
}

#[gpui::test]
fn a_crash_at_any_moment_loses_no_word(cx: &mut TestAppContext) {
    for seed in seeds() {
        let steps = usize::try_from(seed).unwrap_or(0) % STEPS;
        for panes in 1..=2 {
            story(seed, panes, steps + 1, cx).crash(cx);
        }
    }
}
