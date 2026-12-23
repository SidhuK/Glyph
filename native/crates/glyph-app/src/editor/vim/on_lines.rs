use markraft_vim::ex::substitute;

use super::{
    address::Lines,
    engine::{Desk, Engine},
    ex::go,
    outcome::{Effect, Message},
    search::Search,
    sheet::Spot,
    substitute::replace,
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
        let wanted = substitute(&text_with_name).ok_or_else(invalid)?;
        let changed = replace(&wanted, lines.first..lines.last + 1, desk.sheet)
            .ok_or_else(|| Message::Invalid(wanted.pattern.clone()))?;
        self.last_substitute = Some(text);
        match changed {
            Some(line) => go(line, desk.sheet),
            None => return Err(Message::NotFound(wanted.pattern)),
        }
        self.search = Search::typed(&wanted.pattern, true);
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
            (pattern, _) => Search::typed(pattern, true).ok_or_else(invalid)?,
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
        self.on_each(&hits, desk, |engine, desk| {
            let read = engine.read_lines(line, desk.sheet);
            let read = read.ok_or_else(|| Message::Invalid(line.to_owned()))?;
            match engine.run_named(read, desk) {
                Err(Message::NotFound(_)) => Ok(()),
                other => other,
            }
        })
    }
}
