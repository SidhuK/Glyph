use std::rc::Rc;

use glyph_core::api::{NoteChange, PdfNote};

pub type NoteId = u64;

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: NoteId,
    pub note: PdfNote,
}

type List = Rc<Vec<Held>>;

pub struct Notes {
    stored: List,
    shown: List,
    undone: Vec<List>,
    done: Vec<List>,
    next: NoteId,
}

impl Notes {
    pub fn new(notes: Vec<PdfNote>) -> Self {
        let shown: Vec<Held> = notes
            .into_iter()
            .zip(0..)
            .map(|(note, id)| Held { id, note })
            .collect();
        let next = shown.len() as NoteId;
        let stored = List::new(shown);
        Self {
            shown: stored.clone(),
            stored,
            undone: Vec::new(),
            done: Vec::new(),
            next,
        }
    }

    pub fn on_page(&self, page: usize) -> impl DoubleEndedIterator<Item = &Held> {
        self.shown.iter().filter(move |held| held.note.page == page)
    }

    pub fn get(&self, id: NoteId) -> Option<&PdfNote> {
        self.shown
            .iter()
            .find(|held| held.id == id)
            .map(|held| &held.note)
    }

    fn step(&mut self, shown: Vec<Held>) {
        let before = std::mem::replace(&mut self.shown, List::new(shown));
        self.done.push(before);
        self.undone.clear();
    }

    pub fn add(&mut self, note: PdfNote) -> NoteId {
        let id = self.next;
        self.next += 1;
        let mut shown = self.shown.to_vec();
        shown.push(Held { id, note });
        self.step(shown);
        id
    }

    pub fn put(&mut self, id: NoteId, note: PdfNote) -> bool {
        if self.get(id).is_none_or(|held| *held == note) {
            return false;
        }
        let mut shown = self.shown.to_vec();
        for held in shown.iter_mut().filter(|held| held.id == id) {
            held.note = note.clone();
        }
        self.step(shown);
        true
    }

    pub fn remove(&mut self, id: NoteId) -> bool {
        if self.get(id).is_none() {
            return false;
        }
        let kept = self.shown.iter().filter(|held| held.id != id);
        self.step(kept.cloned().collect());
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.done.pop() else {
            return false;
        };
        self.undone.push(std::mem::replace(&mut self.shown, before));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.undone.pop() else {
            return false;
        };
        self.done.push(std::mem::replace(&mut self.shown, after));
        true
    }

    pub fn shown(&self) -> List {
        self.shown.clone()
    }

    pub fn is_changed(&self, held: &Held) -> bool {
        !self.stored.contains(held)
    }

    pub fn changes(&self, hidden: Option<NoteId>) -> Vec<NoteChange> {
        let is_hidden = |held: &Held| hidden == Some(held.id);
        let puts = self
            .shown
            .iter()
            .filter(|held| self.is_changed(held) && !is_hidden(held));
        let puts = puts.map(|held| NoteChange::Put(held.note.clone()));
        let gone = self
            .stored
            .iter()
            .filter(|stored| is_hidden(stored) || self.get(stored.id).is_none());
        let removals = gone.filter_map(|stored| {
            Some(NoteChange::Remove {
                page: stored.note.page,
                source: stored.note.source?,
            })
        });
        puts.chain(removals).collect()
    }
}

pub fn changed_pages(before: &[Held], after: &[Held]) -> Vec<usize> {
    let missing = |from: &[Held], other: &[Held]| {
        let changed = from.iter().filter(|held| !other.contains(held));
        changed.map(|held| held.note.page).collect::<Vec<_>>()
    };
    let mut pages = missing(before, after);
    pages.extend(missing(after, before));
    pages.sort_unstable();
    pages.dedup();
    pages
}
