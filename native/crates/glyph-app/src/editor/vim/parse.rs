use super::{
    command::{Command, Operator, Target, What},
    key::Key,
    motion::{Motion, Sought},
    object::Object,
};

const MOST: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    More,
    Unknown,
}

pub(super) type Read<T> = Result<T, Stop>;

pub(super) struct Reader<'a> {
    pub(super) keys: &'a [Key],
    pub(super) visual: bool,
    pub(super) recording: bool,
}

pub fn parse(keys: &[Key], visual: bool, recording: bool) -> Read<Command> {
    let mut reader = Reader {
        keys,
        visual,
        recording,
    };
    reader.command()
}

impl Reader<'_> {
    pub(super) fn next(&mut self) -> Read<Key> {
        let (first, rest) = self.keys.split_first().ok_or(Stop::More)?;
        self.keys = rest;
        Ok(*first)
    }

    pub(super) fn letter(&mut self) -> Read<char> {
        match self.next()? {
            Key::Char(letter) => Ok(letter),
            Key::Enter => Ok('\n'),
            Key::Tab => Ok('\t'),
            _ => Err(Stop::Unknown),
        }
    }

    pub(super) fn count(&mut self) -> Option<usize> {
        let mut count = None;
        while let Some((Key::Char(letter), rest)) = self.keys.split_first() {
            let Some(digit) = letter.to_digit(10) else {
                break;
            };
            if digit == 0 && count.is_none() {
                break;
            }
            let before: usize = count.unwrap_or(0);
            count = Some((before * 10 + digit as usize).min(MOST));
            self.keys = rest;
        }
        count
    }

    pub(super) fn command(&mut self) -> Read<Command> {
        let mut register = None;
        let mut count = self.count();
        while let Some((Key::Char('"'), rest)) = self.keys.split_first() {
            self.keys = rest;
            register = Some(self.letter()?);
            count = self.count().or(count);
        }
        let key = self.next()?;
        let what = if let Some(motion) = self.motion(key)? {
            What::Move(motion)
        } else if let Some(operator) = self.operator(key)? {
            if self.visual {
                What::Operate(operator, Target::Selection)
            } else {
                let more = self.count();
                count = match (count, more) {
                    (Some(first), Some(second)) => Some((first * second).min(MOST)),
                    (first, second) => first.or(second),
                };
                What::Operate(operator, self.target(operator)?)
            }
        } else if self.visual {
            self.visual_act(key)?
        } else {
            self.act(key)?
        };
        Ok(Command {
            register,
            count,
            what,
        })
    }

    pub(super) fn after_g(&mut self) -> Read<char> {
        self.letter()
    }

    pub(super) fn motion(&mut self, key: Key) -> Read<Option<Motion>> {
        let held = self.keys;
        let motion = match key {
            Key::Char(letter) => self.letter_motion(letter)?,
            Key::Backspace => Some(Motion::Left),
            Key::Enter => Some(Motion::NextLine),
            Key::Ctrl('n' | 'j') => Some(Motion::Down),
            Key::Ctrl('p') => Some(Motion::Up),
            Key::Ctrl('h') => Some(Motion::Left),
            _ => None,
        };
        if motion.is_none() {
            self.keys = held;
        }
        Ok(motion)
    }

    pub(super) fn seek(&mut self, forward: bool, till: bool) -> Read<Option<Motion>> {
        let letter = self.letter()?;
        Ok(Some(Motion::Seek(Sought {
            letter,
            forward,
            till,
        })))
    }

    pub(super) fn letter_motion(&mut self, letter: char) -> Read<Option<Motion>> {
        Ok(Some(match letter {
            'h' => Motion::Left,
            'l' | ' ' => Motion::Right,
            'j' => Motion::Down,
            'k' => Motion::Up,
            '0' => Motion::LineStart,
            '^' => Motion::FirstText,
            '$' => Motion::LineEnd,
            '|' => Motion::Column,
            'w' | 'W' => Motion::Word { big: letter == 'W' },
            'b' | 'B' => Motion::WordBack { big: letter == 'B' },
            'e' | 'E' => Motion::WordEnd { big: letter == 'E' },
            'f' | 'F' => return self.seek(letter == 'f', false),
            't' | 'T' => return self.seek(letter == 't', true),
            ';' | ',' => Motion::SeekAgain {
                same_way: letter == ';',
            },
            '{' | '}' => Motion::Paragraph {
                forward: letter == '}',
            },
            '(' | ')' => Motion::Sentence {
                forward: letter == ')',
            },
            '%' => Motion::Pair,
            'G' => Motion::Bottom,
            '+' => Motion::NextLine,
            '-' => Motion::LineAbove,
            '_' => Motion::ThisLine,
            '\'' | '`' => Motion::Mark {
                name: self.letter()?,
                line: letter == '\'',
            },
            'n' | 'N' => Motion::Found {
                same_way: letter == 'n',
            },
            '*' | '#' => Motion::Under {
                forward: letter == '*',
                whole: true,
            },
            ']' | '[' => match self.letter()? {
                'p' | 'P' => return Ok(None),
                symbol => Motion::Symbol {
                    letter: symbol,
                    forward: letter == ']',
                },
            },
            'g' => match self.after_g()? {
                'g' => Motion::Top,
                '_' => Motion::LastText,
                end @ ('e' | 'E') => Motion::WordEndBack { big: end == 'E' },
                sign @ ('*' | '#') => Motion::Under {
                    forward: sign == '*',
                    whole: false,
                },
                _ => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }

    pub(super) fn operator(&mut self, key: Key) -> Read<Option<Operator>> {
        let held = self.keys;
        let Key::Char(letter) = key else {
            return Ok(None);
        };
        let operator = match letter {
            'd' => Operator::Delete,
            'c' => Operator::Change,
            'y' => Operator::Yank,
            '>' => Operator::Indent,
            '<' => Operator::Outdent,
            '=' => Operator::Reindent,
            'g' => match self.after_g()? {
                'u' => Operator::Lower,
                'U' => Operator::Upper,
                '~' => Operator::Swap,
                '?' => Operator::Rotate,
                'q' => Operator::Wrap { stay: false },
                'w' => Operator::Wrap { stay: true },
                _ => {
                    self.keys = held;
                    return Ok(None);
                }
            },
            _ => return Ok(None),
        };
        Ok(Some(operator))
    }

    pub(super) fn target(&mut self, operator: Operator) -> Read<Target> {
        let key = self.next()?;
        let same = match operator {
            Operator::Delete => 'd',
            Operator::Change => 'c',
            Operator::Yank => 'y',
            Operator::Indent => '>',
            Operator::Outdent => '<',
            Operator::Reindent => '=',
            Operator::Lower => 'u',
            Operator::Upper => 'U',
            Operator::Swap => '~',
            Operator::Rotate => '?',
            Operator::Wrap { stay: false } => 'q',
            Operator::Wrap { stay: true } => 'w',
        };
        match key {
            Key::Char(letter) if letter == same => return Ok(Target::Lines),
            Key::Char(letter @ ('i' | 'a')) => {
                let object = Object::named(self.letter()?).ok_or(Stop::Unknown)?;
                return Ok(Target::Object {
                    object,
                    around: letter == 'a',
                });
            }
            Key::Char(sign @ ('/' | '?')) if operator != Operator::Rotate => {
                return Ok(Target::Motion(Motion::Asked {
                    forward: sign == '/',
                }));
            }
            _ => {}
        }
        if let Some(motion) = self.motion(key)? {
            return Ok(Target::Motion(motion));
        }
        let doubled = key == Key::Char('g') && self.letter()? == same;
        doubled.then_some(Target::Lines).ok_or(Stop::Unknown)
    }
}
