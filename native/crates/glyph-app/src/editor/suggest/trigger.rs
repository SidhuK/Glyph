#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    Slash,
    WikiLink { embed: bool },
    Tag,
    Person,
    Address,
    Latex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub kind: TriggerKind,
    pub start: usize,
    pub query: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub raw: bool,
    pub paragraph: bool,
    pub people: bool,
}

const BREAKS: [char; 2] = ['\n', '\u{fffc}'];
const LATEX: &str = "/latex";

fn trigger(kind: TriggerKind, before: &str, at: usize, query: &str) -> Trigger {
    Trigger {
        kind,
        start: before[..at].chars().count(),
        query: query.to_owned(),
    }
}

fn wiki_link(before: &str) -> Option<Trigger> {
    let open = before.rfind("[[")?;
    let query = &before[open + 2..];
    if query.contains(['[', ']']) {
        return None;
    }
    let ahead = &before[..open];
    let embed = ahead.ends_with('!') && !ahead.ends_with("!!");
    let at = open - usize::from(embed);
    Some(trigger(TriggerKind::WikiLink { embed }, before, at, query))
}

fn address(before: &str) -> Option<Trigger> {
    let open = before.rfind("](")?;
    let query = &before[open + 2..];
    (!query.contains(')')).then(|| trigger(TriggerKind::Address, before, open, query.trim()))
}

fn latex(before: &str) -> Option<Trigger> {
    let at = before.rfind('/')?;
    let typed = &before[at..];
    let matches = typed
        .get(..LATEX.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(LATEX))
        && typed[LATEX.len()..].chars().all(char::is_alphanumeric);
    matches.then(|| trigger(TriggerKind::Latex, before, at, &typed[LATEX.len()..]))
}

fn slash(before: &str) -> Option<Trigger> {
    let at = before
        .rmatch_indices('/')
        .map(|(at, _)| at)
        .find(|at| matches!(before[..*at].chars().next_back(), None | Some(' ')))?;
    let query = &before[at + 1..];
    (!query.starts_with(' ')).then(|| trigger(TriggerKind::Slash, before, at, query))
}

fn word(before: &str, sign: char, kind: TriggerKind, openers: &[char]) -> Option<Trigger> {
    let at = before.rfind(sign)?;
    let query = &before[at + 1..];
    let previous = before[..at].chars().next_back();
    let opens = previous.is_none_or(|ahead| ahead.is_whitespace() || openers.contains(&ahead));
    (opens && !query.contains(char::is_whitespace)).then(|| trigger(kind, before, at, query))
}

pub fn trigger_in(line: &str, place: Place) -> Option<Trigger> {
    let start = line
        .char_indices()
        .rfind(|(_, letter)| BREAKS.contains(letter))
        .map_or(0, |(at, letter)| at + letter.len_utf8());
    let before = &line[start..];
    let found = if place.raw {
        wiki_link(before)
            .or_else(|| address(before))
            .or_else(|| latex(before))
    } else {
        wiki_link(before)
            .or_else(|| word(before, '#', TriggerKind::Tag, &['(', '[', '{', '"', '\'']))
            .or_else(|| {
                let person = word(before, '@', TriggerKind::Person, &['(', '[', '{']);
                person.filter(|_| place.people)
            })
            .or_else(|| slash(before).filter(|_| place.paragraph))
    }?;
    Some(Trigger {
        start: found.start + line[..start].chars().count(),
        ..found
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(line: &str) -> Option<(TriggerKind, usize, String)> {
        let place = Place {
            raw: false,
            paragraph: true,
            people: true,
        };
        trigger_in(line, place).map(|found| (found.kind, found.start, found.query))
    }

    #[test]
    fn a_slash_opens_after_a_space_and_takes_a_phrase() {
        assert_eq!(found("/"), Some((TriggerKind::Slash, 0, String::new())));
        assert_eq!(
            found("é /bullet li"),
            Some((TriggerKind::Slash, 2, "bullet li".to_owned()))
        );
        assert_eq!(found("and/or"), None);
        assert_eq!(found("this / that"), None);
    }

    #[test]
    fn links_tags_and_people_open_their_own_lists() {
        let link = |embed| TriggerKind::WikiLink { embed };
        assert_eq!(found("a [[Pl"), Some((link(false), 2, "Pl".to_owned())));
        assert_eq!(found("![[Pl an"), Some((link(true), 0, "Pl an".to_owned())));
        assert_eq!(found("[[Plan]] x"), None);
        assert_eq!(found("(#wo"), Some((TriggerKind::Tag, 1, "wo".to_owned())));
        assert_eq!(found("a#wo"), None);
        assert_eq!(
            found("hi @sam"),
            Some((TriggerKind::Person, 3, "sam".to_owned()))
        );
        assert_eq!(found("me@sam"), None);
    }

    #[test]
    fn a_line_break_starts_again() {
        assert_eq!(
            found("[[a\n/q"),
            Some((TriggerKind::Slash, 4, "q".to_owned()))
        );
    }

    #[test]
    fn raw_text_offers_addresses_and_latex_only() {
        let place = Place {
            raw: true,
            ..Place::default()
        };
        let kind = |line| trigger_in(line, place).map(|found| found.kind);
        assert_eq!(kind("[a](no"), Some(TriggerKind::Address));
        assert_eq!(kind("[a](no)"), None);
        assert_eq!(kind("/latex"), Some(TriggerKind::Latex));
        assert_eq!(kind("/table"), None);
        assert_eq!(kind("#tag"), None);
    }
}
