use super::outcome::Message;

const ESCAPE_WAIT: u64 = 200;
const TEXT_WIDTH: usize = 80;

pub struct Options {
    pub is_pcre: bool,
    pub escape_wait: u64,
    langmap: Vec<(char, char)>,
    langmap_text: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            is_pcre: true,
            escape_wait: ESCAPE_WAIT,
            langmap: Vec::new(),
            langmap_text: String::new(),
        }
    }
}

fn letters(list: &str) -> Vec<char> {
    let mut letters = Vec::new();
    let mut rest = list.chars();
    while let Some(letter) = rest.next() {
        letters.extend(match letter {
            '\\' => rest.next(),
            letter => Some(letter),
        });
    }
    letters
}

fn parts(text: &str, delimiter: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut escaped) = (0, false);
    for (at, letter) in text.char_indices() {
        if letter == delimiter && !escaped {
            parts.push(&text[start..at]);
            start = at + letter.len_utf8();
        }
        escaped = letter == '\\' && !escaped;
    }
    parts.push(&text[start..]);
    parts
}

fn read_langmap(text: &str) -> Vec<(char, char)> {
    let mut pairs = Vec::new();
    for part in parts(text, ',') {
        match parts(part, ';')[..] {
            [from, to] => {
                let (from, to) = (letters(from), letters(to));
                if from.len() == to.len() {
                    pairs.extend(from.into_iter().zip(to));
                }
            }
            _ => {
                let both = letters(part);
                if let (halves, []) = both.as_chunks::<2>() {
                    pairs.extend(halves.iter().map(|[from, to]| (*from, *to)));
                }
            }
        }
    }
    pairs
}

enum Ask<'a> {
    Show,
    Turn,
    On,
    Off,
    To(&'a str),
}

impl Options {
    pub fn letter(&self, typed: char) -> char {
        let pair = self.langmap.iter().rev().find(|(from, _)| *from == typed);
        pair.map_or(typed, |(_, to)| *to)
    }

    pub fn set(
        &mut self,
        argument: &str,
        text_width: &mut Option<usize>,
    ) -> Result<Option<String>, Message> {
        let Some(first) = argument.split_whitespace().next() else {
            return Err(Message::InvalidMapping("set".to_owned()));
        };
        let (name, ask) = match first.split_once('=') {
            Some((name, value)) => (name, Ask::To(value)),
            None if first.ends_with('?') => (&first[..first.len() - 1], Ask::Show),
            None if first.ends_with('!') => (&first[..first.len() - 1], Ask::Turn),
            None => match first.strip_prefix("no") {
                Some(name) => (name, Ask::Off),
                None => (first, Ask::On),
            },
        };
        let shown = |value: &str| Ok(Some(format!("{name}={value}")));
        let invalid = || Err(Message::InvalidOption(first.to_owned()));
        match (name, ask) {
            ("pcre", Ask::Show) => {
                let sign = if self.is_pcre { "" } else { "no" };
                return Ok(Some(format!("{sign}pcre")));
            }
            ("pcre", Ask::To(_)) => return invalid(),
            ("pcre", ask) => {
                self.is_pcre = match ask {
                    Ask::Turn => !self.is_pcre,
                    ask => matches!(ask, Ask::On),
                }
            }
            ("textwidth" | "tw", Ask::To(value)) => match value.parse() {
                Ok(width) if width > 1 => *text_width = Some(width),
                _ => return invalid(),
            },
            ("textwidth" | "tw", _) => {
                return shown(&text_width.unwrap_or(TEXT_WIDTH).to_string());
            }
            ("insertModeEscKeysTimeout", Ask::To(value)) => match value.parse() {
                Ok(wait) => self.escape_wait = wait,
                Err(_) => return invalid(),
            },
            ("insertModeEscKeysTimeout", _) => return shown(&self.escape_wait.to_string()),
            ("langmap" | "lmap", Ask::To(value)) => {
                self.langmap = read_langmap(value);
                self.langmap_text = value.to_owned();
            }
            ("langmap" | "lmap", _) => return shown(&self.langmap_text),
            _ => return Err(Message::UnknownOption(name.to_owned())),
        }
        Ok(None)
    }
}

pub fn width_or_default(width: Option<usize>) -> usize {
    width.unwrap_or(TEXT_WIDTH)
}

const MAGIC: &str = "|(){+?";

pub fn pattern_of(text: &str) -> String {
    let mut specials = MAGIC;
    let mut out = String::new();
    let mut rest = text.chars();
    while let Some(letter) = rest.next() {
        if letter != '\\' {
            if specials.contains(letter) {
                out.push_str(match letter {
                    '<' => r"\b{start}",
                    '>' => r"\b{end}",
                    _ => "\\",
                });
            }
            if !matches!(letter, '<' | '>') || !specials.contains(letter) {
                out.push(letter);
            }
            continue;
        }
        match rest.next() {
            Some(next) if next == '}' || specials.contains(next) => out.push(next),
            Some('V') => specials = "|(){+?*.[$^",
            Some('M') => specials = "|(){+?*.[",
            Some('m') => specials = MAGIC,
            Some('v') => specials = "<>",
            Some('<') => out.push_str(r"\b{start}"),
            Some('>') => out.push_str(r"\b{end}"),
            next => {
                out.push('\\');
                out.extend(next);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_langmap_has_pairs_and_lists() {
        assert_eq!(
            read_langmap("aA,bc;BC"),
            [('a', 'A'), ('b', 'B'), ('c', 'C')]
        );
        assert_eq!(read_langmap(r"\,x,a"), [(',', 'x')]);
    }

    #[test]
    fn vim_patterns_become_regular_expressions() {
        for (vim, wanted) in [
            (r"a\+b+", r"a+b\+"),
            (r"\<foo\>", r"\b{start}foo\b{end}"),
            (r"\(a\|b\)\{2}", r"(a|b){2}"),
            (r"\v<a+>", r"\b{start}a+\b{end}"),
            (r"\Va.b*", r"a\.b\*"),
            (r"\d\s", r"\d\s"),
        ] {
            assert_eq!(pattern_of(vim), wanted, "{vim}");
        }
    }
}
