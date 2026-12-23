use super::{
    command::{Command, Prompt, Target, What},
    engine::{Desk, Engine},
    key::{Key, keys_of},
    motion::Motion,
    options::pattern_of,
    outcome::{Effect, Message, Outcome},
    registers::Clipboard,
    search::Search,
    sheet::Sheet,
};

impl Engine {
    pub fn answer(
        &mut self,
        prompt: Prompt,
        text: &str,
        sheet: &mut Sheet,
        clipboard: &mut dyn Clipboard,
    ) -> Outcome {
        let mut desk = Desk {
            sheet,
            clipboard,
            out: Outcome::default(),
        };
        if let Some((_, keys)) = &mut self.recording {
            keys.extend(keys_of(text));
            keys.push(Key::Enter);
        }
        self.reply(prompt, text, &mut desk);
        self.settle(&mut desk);
        desk.out
    }

    pub(super) fn searched(&self, pattern: &str, forward: bool) -> Option<Search> {
        match self.options.is_pcre {
            true => Search::typed(pattern, forward),
            false => Search::typed(&pattern_of(pattern), forward),
        }
    }

    pub(super) fn reply(&mut self, prompt: Prompt, text: &str, desk: &mut Desk) {
        if prompt == Prompt::Command {
            return self.run_line(text, desk);
        }
        let waiting = self.waiting.take();
        let forward = prompt == Prompt::Search;
        let search = match (text, self.search.take()) {
            ("", Some(last)) => Some(last.towards(forward)),
            (text, _) => self.searched(text, forward),
        };
        let Some(search) = search else {
            desk.out.fail();
            let message = Message::Invalid(text.to_owned());
            return desk.out.effects.push(Effect::Say(message));
        };
        self.registers.note('/', &search.pattern);
        self.search = Some(search);
        let found = Motion::Found { same_way: true };
        let command = match waiting {
            Some(Command {
                what: What::Operate(operator, _),
                register,
                count,
            }) => Command {
                register,
                count,
                what: What::Operate(operator, Target::Motion(found)),
            },
            _ => Command {
                register: None,
                count: None,
                what: What::Move(found),
            },
        };
        self.run(command, desk);
    }
}
