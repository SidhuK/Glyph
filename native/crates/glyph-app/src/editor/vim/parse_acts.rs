use super::{
    command::{Act, InsertAt, Mode, Operator, Place, Prompt, Target, View, What},
    key::Key,
    motion::Motion,
    object::Object,
    parse::{Read, Reader, Stop},
};

impl Reader<'_> {
    pub(super) fn view(&mut self, key: Key) -> Read<What> {
        let view = match key {
            Key::Ctrl('d') => View::HalfPage { down: true },
            Key::Ctrl('u') => View::HalfPage { down: false },
            Key::Ctrl('f') => View::Page { down: true },
            Key::Ctrl('b') => View::Page { down: false },
            Key::Ctrl('e') => View::Scroll { down: true },
            Key::Ctrl('y') => View::Scroll { down: false },
            Key::Char('H') => View::Go(Place::Top),
            Key::Char('M') => View::Go(Place::Middle),
            Key::Char('L') => View::Go(Place::Bottom),
            Key::Char('z') => {
                let (place, first_text) = match self.letter()? {
                    'z' => (Place::Middle, false),
                    '.' => (Place::Middle, true),
                    't' => (Place::Top, false),
                    '\n' => (Place::Top, true),
                    'b' => (Place::Bottom, false),
                    '-' => (Place::Bottom, true),
                    _ => return Err(Stop::Unknown),
                };
                View::Bring { place, first_text }
            }
            _ => return Err(Stop::Unknown),
        };
        Ok(What::Act(Act::View(view)))
    }

    pub(super) fn shared(&mut self, key: Key) -> Read<What> {
        let act = match key {
            Key::Escape => Act::Stop,
            Key::Tab => Act::Jump { older: false },
            Key::Ctrl('i') => Act::Jump { older: false },
            Key::Ctrl('o') => Act::Jump { older: true },
            Key::Ctrl('w') => Act::Nothing,
            Key::Ctrl('v' | 'q') => Act::Visual(Mode::VisualBlock),
            Key::Ctrl('a') => Act::Add { up: true },
            Key::Ctrl('x') => Act::Add { up: false },
            Key::Char('v') => Act::Visual(Mode::Visual),
            Key::Char('V') => Act::Visual(Mode::VisualLine),
            Key::Char(':') => Act::Ask(Prompt::Command),
            Key::Char('/') => Act::Ask(Prompt::Search),
            Key::Char('?') => Act::Ask(Prompt::SearchBack),
            Key::Char('m') => Act::Mark(self.letter()?),
            Key::Char('r') => Act::Letter(self.letter()?),
            Key::Char('J') => Act::Join { spaces: true },
            Key::Char('@') => Act::Play(self.letter()?),
            Key::Char('q') if self.recording => Act::StopRecording,
            Key::Char('q') => Act::Record(self.letter()?),
            Key::Char(side @ (']' | '[')) => match self.letter()? {
                'p' | 'P' => Act::Paste {
                    after: side == ']',
                    follow: false,
                    indent: true,
                },
                _ => return Err(Stop::Unknown),
            },
            Key::Char('g') => match self.after_g()? {
                'v' => Act::Reselect,
                'J' => Act::Join { spaces: false },
                'n' => Act::SelectFound { same_way: true },
                'N' => Act::SelectFound { same_way: false },
                'j' => Act::View(View::Rows(1)),
                'k' => Act::View(View::Rows(-1)),
                '0' | '^' => Act::View(View::RowEdge { end: false }),
                '$' => Act::View(View::RowEdge { end: true }),
                'i' => Act::Insert(InsertAt::LastPlace),
                'I' => Act::Insert(InsertAt::LineStart),
                letter @ ('p' | 'P') => Act::Paste {
                    after: letter == 'p',
                    follow: true,
                    indent: false,
                },
                _ => return Err(Stop::Unknown),
            },
            _ => return self.view(key),
        };
        Ok(What::Act(act))
    }

    pub(super) fn act(&mut self, key: Key) -> Read<What> {
        let on = |operator, motion| What::Operate(operator, Target::Motion(motion));
        let Key::Char(letter) = key else {
            return match key {
                Key::Delete => Ok(on(Operator::Delete, Motion::Right)),
                Key::Ctrl('r') => Ok(What::Act(Act::Redo)),
                _ => self.shared(key),
            };
        };
        Ok(match letter {
            'x' => on(Operator::Delete, Motion::Right),
            'X' => on(Operator::Delete, Motion::Left),
            'D' => on(Operator::Delete, Motion::LineEnd),
            'C' => on(Operator::Change, Motion::LineEnd),
            's' => on(Operator::Change, Motion::Right),
            '~' => on(Operator::Swap, Motion::Right),
            'S' => What::Operate(Operator::Change, Target::Lines),
            'Y' => What::Operate(Operator::Yank, Target::Lines),
            'i' => What::Act(Act::Insert(InsertAt::Cursor)),
            'a' => What::Act(Act::Insert(InsertAt::After)),
            'I' => What::Act(Act::Insert(InsertAt::FirstText)),
            'A' => What::Act(Act::Insert(InsertAt::LineEnd)),
            'o' => What::Act(Act::Insert(InsertAt::LineBelow)),
            'O' => What::Act(Act::Insert(InsertAt::LineAbove)),
            'R' => What::Act(Act::Replacing),
            'u' => What::Act(Act::Undo),
            '.' => What::Act(Act::Repeat),
            'p' | 'P' => What::Act(Act::Paste {
                after: letter == 'p',
                follow: false,
                indent: false,
            }),
            _ => return self.shared(key),
        })
    }

    pub(super) fn visual_act(&mut self, key: Key) -> Read<What> {
        let on = |operator, target| What::Operate(operator, target);
        let letter = match key {
            Key::Char(letter) => letter,
            Key::Delete => 'x',
            _ => return self.shared(key),
        };
        Ok(match letter {
            'x' => on(Operator::Delete, Target::Selection),
            's' => on(Operator::Change, Target::Selection),
            'X' | 'D' => on(Operator::Delete, Target::SelectedLines),
            'S' | 'R' | 'C' => on(Operator::Change, Target::SelectedLines),
            'Y' => on(Operator::Yank, Target::SelectedLines),
            'u' => on(Operator::Lower, Target::Selection),
            'U' => on(Operator::Upper, Target::Selection),
            '~' => on(Operator::Swap, Target::Selection),
            'o' | 'O' => What::Act(Act::OtherEnd),
            'I' => What::Act(Act::Insert(InsertAt::SelectionStart)),
            'A' => What::Act(Act::Insert(InsertAt::SelectionEnd)),
            'p' | 'P' => What::Act(Act::Paste {
                after: letter == 'p',
                follow: false,
                indent: false,
            }),
            'i' | 'a' => What::Act(Act::Select {
                object: Object::named(self.letter()?).ok_or(Stop::Unknown)?,
                around: letter == 'a',
            }),
            _ => return self.shared(key),
        })
    }
}
