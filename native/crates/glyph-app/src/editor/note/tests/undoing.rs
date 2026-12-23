use gpui::TestAppContext;

use super::Opened;
use crate::commands::Command;

const NOTE: &str = "\
*  one
*  two

Setext
======

|a|b|
|-|-|
|1|2|

> quote
lazy

\ttabbed code

```js
let a = 1;
```

last words";

const PLACES: [&str; 7] = ["one", "two", "Setext", "quote", "let", "last", "words"];
const KEYS: [&str; 6] = [
    "enter",
    "backspace",
    "delete",
    "end",
    "shift-left",
    "shift-right",
];
const COMMANDS: [Command; 5] = [
    Command::Bold,
    Command::Heading2,
    Command::BulletList,
    Command::Quote,
    Command::TodoList,
];

struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 40).unwrap_or(0) % sides
    }
}

impl Opened<'_> {
    fn text_now(&mut self) -> String {
        self.note
            .read_with(self.cx, |note, cx| {
                note.view.as_ref().map(|view| view.read(cx).projection())
            })
            .map(|projection| projection.plain_text().to_string())
            .unwrap_or_default()
    }

    fn edit_at_random(&mut self, dice: &mut Dice) {
        match dice.below(6) {
            0 => {
                let place = PLACES[dice.below(PLACES.len())];
                if self.text_now().contains(place) {
                    self.place(place);
                }
            }
            1 => self.run(COMMANDS[dice.below(COMMANDS.len())]),
            2 | 3 => self.cx.simulate_keystrokes(KEYS[dice.below(KEYS.len())]),
            _ => self
                .cx
                .simulate_input(["x", "word ", "**b** ", "- ", "# "][dice.below(5)]),
        }
    }
}

#[gpui::test]
fn long_mixed_editing_is_undone_and_redone_exactly(cx: &mut TestAppContext) {
    for seed in [1, 2, 5] {
        let mut dice = Dice(seed);
        let mut opened = Opened::new(NOTE, cx);
        for _ in 0..100 {
            opened.edit_at_random(&mut dice);
        }
        let edited = opened.text_now();
        let written = opened.saved();
        opened.step_back(200);
        assert_eq!(opened.saved(), NOTE, "undoing, seed {seed}");
        opened.step_forward(200);
        assert_eq!(opened.text_now(), edited, "redoing, seed {seed}");
        assert_eq!(opened.saved(), written, "writing again, seed {seed}");
    }
}
