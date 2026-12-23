use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(750);

#[derive(Default)]
pub(super) struct Typed {
    text: String,
    last: Option<Instant>,
}

impl Typed {
    pub fn is_going_on(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.saturating_duration_since(last) < PAUSE)
    }

    pub fn push(&mut self, letter: &str, now: Instant) {
        if !self.is_going_on(now) {
            self.text.clear();
        }
        self.text.push_str(&letter.to_lowercase());
        self.last = Some(now);
    }

    pub fn find<'a>(
        &self,
        labels: impl Iterator<Item = (usize, &'a str)>,
        from: Option<usize>,
    ) -> Option<usize> {
        let mut letters = self.text.chars();
        let first = letters.next()?;
        let repeats = letters.all(|letter| letter == first);
        let prefix = if repeats {
            first.to_string()
        } else {
            self.text.clone()
        };
        let found: Vec<usize> = labels
            .filter(|(_, label)| label.to_lowercase().starts_with(&prefix))
            .map(|(index, _)| index)
            .collect();
        let next = found
            .iter()
            .find(|index| from.is_some_and(|from| **index > from || !repeats && **index == from));
        next.or(found.first()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGES: [&str; 5] = ["English", "Español", "Deutsch", "Dansk", "Name A–Z"];

    fn find(typed: &Typed, from: Option<usize>) -> Option<usize> {
        typed.find(LANGUAGES.into_iter().enumerate(), from)
    }

    #[test]
    fn letters_typed_together_form_one_word() {
        let start = Instant::now();
        let mut typed = Typed::default();
        for letter in ["D", "a", "n"] {
            typed.push(letter, start);
        }
        assert_eq!(find(&typed, Some(0)), Some(3));
        typed.push("e", start + PAUSE);
        assert_eq!(find(&typed, Some(3)), Some(0));
        typed.push("s", start + PAUSE);
        assert_eq!(find(&typed, Some(0)), Some(1));
        typed.push("x", start + PAUSE);
        assert_eq!(find(&typed, Some(1)), None);
    }

    #[test]
    fn one_letter_steps_through_its_matches() {
        let start = Instant::now();
        let mut typed = Typed::default();
        typed.push("d", start);
        assert_eq!(find(&typed, None), Some(2));
        typed.push("d", start);
        assert_eq!(find(&typed, Some(2)), Some(3));
        typed.push("d", start);
        assert_eq!(find(&typed, Some(3)), Some(2));
    }
}
