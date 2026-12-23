use markraft_vim::ex::substitute;

use super::{
    address::Lines,
    confirm::Confirm,
    engine::{Desk, Engine},
    ex::go,
    options::pattern_of,
    outcome::{Effect, Message},
    search::Search,
    sheet::Spot,
    substitute::{prepared, replace, without_asking},
};

impl Engine {
    pub(super) fn substitute(
        &mut self,
        text: &str,
        lines: Lines,
        desk: &mut Desk,
    ) -> Result<(), Message> {
        let text = match text.trim() {
            "" => self.last_substitute.clone().unwrap_or_default(),
            text => text.to_owned(),
        };
        let invalid = || Message::Invalid(text.clone());
        let mut text_with_name = format!("s{text}");
        let delimiter = text.chars().next().ok_or_else(invalid)?;
        if text[delimiter.len_utf8()..].starts_with(delimiter)
            && let Some(search) = &self.search
        {
            let pattern = search.pattern.replace(delimiter, &format!("\\{delimiter}"));
            text_with_name.insert_str(1 + delimiter.len_utf8(), &pattern);
        }
        let (text_with_name, asks) = without_asking(&text_with_name);
        let text_with_name = match self.options.is_pcre {
            true => text_with_name,
            false => text_with_name.replace('$', "$$"),
        };
        let mut wanted = substitute(&text_with_name).ok_or_else(invalid)?;
        if !self.options.is_pcre {
            wanted.pattern = pattern_of(&wanted.pattern.replace("$$", "$"));
        }
        let (regex, with) =
            prepared(&wanted).ok_or_else(|| Message::Invalid(wanted.pattern.clone()))?;
        self.last_substitute = Some(text);
        self.search = Search::typed(&wanted.pattern, true);
        let lines = lines.first..lines.last + 1;
        if asks {
            let new = || Confirm::new(regex, with, wanted.pattern, wanted.every);
            self.confirm.get_or_insert_with(new).add(lines);
            return Ok(());
        }
        let (line, count) = replace(&regex, &with, wanted.every, lines, desk.sheet)
            .ok_or_else(|| Message::NotFound(wanted.pattern.clone()))?;
        go(line, desk.sheet);
        let found = Message::Replaced(count, wanted.pattern);
        desk.out.effects.push(Effect::Say(found));
        Ok(())
    }

    pub(super) fn on_lines(
        &mut self,
        lines: Lines,
        given: bool,
        desk: &mut Desk,
        mut each: impl FnMut(&mut Self, &mut Desk) -> Result<(), Message>,
    ) -> Result<(), Message> {
        if !given {
            return each(self, desk);
        }
        let all: Vec<_> = (lines.first..=lines.last).collect();
        self.on_each(&all, desk, each)
    }

    pub(super) fn on_each(
        &mut self,
        lines: &[usize],
        desk: &mut Desk,
        mut each: impl FnMut(&mut Self, &mut Desk) -> Result<(), Message>,
    ) -> Result<(), Message> {
        let before = desk.sheet.len();
        for line in lines {
            let line = (line + desk.sheet.len()).saturating_sub(before);
            if line < desk.sheet.len() {
                desk.sheet.cursor = Spot::new(line, 0);
                each(self, desk)?;
            }
        }
        Ok(())
    }

    pub(super) fn global(
        &mut self,
        text: &str,
        lines: Lines,
        wanted: bool,
        desk: &mut Desk,
    ) -> Result<(), Message> {
        let invalid = || Message::Invalid(text.to_owned());
        let delimiter = text.chars().next().ok_or_else(invalid)?;
        let body = &text[delimiter.len_utf8()..];
        let (pattern, line) = body.split_once(delimiter).unwrap_or((body, "p"));
        let search = match (pattern, &self.search) {
            ("", Some(last)) => last.clone(),
            (pattern, _) => self.searched(pattern, true).ok_or_else(invalid)?,
        };
        let hits: Vec<_> = (lines.first..=lines.last)
            .filter(|line| search.matches(desk.sheet.line(*line)) == wanted)
            .collect();
        if hits.is_empty() {
            return Err(Message::NotFound(pattern.to_owned()));
        }
        if matches!(line.trim(), "p" | "print" | "") {
            let shown = hits.iter().map(|line| desk.sheet.line(*line));
            let listing = shown.collect::<Vec<_>>().join("  ·  ");
            desk.out
                .effects
                .push(Effect::Say(Message::Listing(listing)));
            return Ok(());
        }
        let said = desk.out.effects.len();
        self.on_each(&hits, desk, |engine, desk| {
            let read = engine.read_lines(line, desk.sheet);
            let read = read.ok_or_else(|| Message::Invalid(line.to_owned()))?;
            match engine.run_named(read, desk) {
                Err(Message::NotFound(_)) => Ok(()),
                other => other,
            }
        })?;
        let mut at = 0;
        desk.out.effects.retain(|effect| {
            at += 1;
            at <= said || !matches!(effect, Effect::Say(Message::Replaced(..)))
        });
        Ok(())
    }
}
