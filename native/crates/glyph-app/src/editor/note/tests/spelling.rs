use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui::TestAppContext;

use super::Opened;
use crate::platform::SpellChecker;

#[derive(Default)]
struct Typos(RefCell<Vec<String>>);

impl SpellChecker for Typos {
    fn misspelled(&self, text: &str) -> Vec<Range<usize>> {
        let known = self.0.borrow();
        text.match_indices("teh")
            .filter(|_| !known.iter().any(|word| word == "teh"))
            .map(|(at, word)| {
                let from = text[..at].chars().count();
                from..from + word.len()
            })
            .collect()
    }

    fn guesses(&self, _: &str, _: Range<usize>) -> Vec<String> {
        vec!["the".into()]
    }

    fn ignore(&self, word: &str) {
        self.learn(word);
    }

    fn learn(&self, word: &str) {
        self.0.borrow_mut().push(word.into());
    }
}

#[gpui::test]
fn a_guess_replaces_the_misspelled_word_and_code_is_left_alone(cx: &mut TestAppContext) {
    let mut opened = Opened::new("é **teh** cat\n\n`teh` x\n", cx);
    opened.note.update(opened.cx, |note, cx| {
        note.use_spell_checker(Rc::new(Typos::default()), cx)
    });
    opened.wait(Duration::from_secs(1));
    let found = |opened: &mut Opened, word: &str| {
        opened.place(word);
        opened.note.update(opened.cx, |note, cx| {
            let position = note.view.as_ref()?.read(cx).head();
            note.misspelling_at(position, cx)
        })
    };
    assert!(found(&mut opened, "teh` x").is_none());
    let (typo, guesses) = found(&mut opened, "teh** cat").expect("the word is misspelled");
    assert_eq!((typo.written().as_str(), guesses.len()), ("teh", 1));
    opened.note.update_in(opened.cx, |note, window, cx| {
        note.correct(&typo, &guesses[0], window, cx)
    });
    assert_eq!(opened.saved(), "é **the** cat\n\n`teh` x\n");
}

#[gpui::test]
fn a_learned_word_is_no_longer_marked(cx: &mut TestAppContext) {
    let mut opened = Opened::new("teh cat\n", cx);
    opened.note.update(opened.cx, |note, cx| {
        note.use_spell_checker(Rc::new(Typos::default()), cx);
        note.accept_word("teh", true, cx);
        assert!(note.misspelling_at(1, cx).is_none());
    });
}
