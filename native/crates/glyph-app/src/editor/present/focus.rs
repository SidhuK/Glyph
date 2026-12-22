use std::ops::Range;

use markraft_core::{Node, ResolvedPos, kind::DocTypes, projection::Projection};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::editor::FocusMode;

pub const FADED: f32 = 0.45;

pub struct Writing<'a> {
    pub doc: &'a Node,
    pub projection: &'a Projection,
    pub types: &'a DocTypes,
    pub mode: FocusMode,
}

fn meets(first: &Range<usize>, second: &Range<usize>) -> bool {
    first.start < second.end && second.start < first.end
}

fn pieces(text: &str, from: usize, mode: FocusMode, verbatim: bool) -> Vec<Range<usize>> {
    let parts: Vec<&str> = match (mode, verbatim) {
        (FocusMode::Sentence, true) => text.split_inclusive('\n').collect(),
        (FocusMode::Sentence, false) => text.split_sentence_bounds().collect(),
        _ => vec![text],
    };
    let mut at = from;
    let ranges = parts.into_iter().map(|part| {
        let start = at;
        at += part.chars().count();
        start..at
    });
    ranges.collect()
}

impl Writing<'_> {
    fn is_item(&self, node: &Node) -> bool {
        let ty = Some(node.type_id());
        ty == self.types.list_item || ty == self.types.task_item
    }

    fn is_list(&self, node: &Node) -> bool {
        node.first_child().is_some_and(|child| self.is_item(child))
    }

    fn item(&self, at: &ResolvedPos, depth: usize) -> Vec<Range<usize>> {
        let mut before = at.start(depth);
        let mut ranges = Vec::new();
        for child in at.node(depth).children() {
            let after = before + child.node_size();
            if !self.is_list(child) {
                ranges.push(before + 1..after);
            }
            before = after;
        }
        ranges
    }

    fn units(&self, index: usize) -> Vec<Vec<Range<usize>>> {
        let Some(line) = self.projection.line(index) else {
            return Vec::new();
        };
        let Ok(at) = self.doc.resolve(line.from()) else {
            return Vec::new();
        };
        let items = (1..=at.depth()).filter(|depth| self.is_item(at.node(*depth)));
        let (first_item, last_item) = items.fold((None, None), |(first, _), depth| {
            (first.or(Some(depth)), Some(depth))
        });
        let mut quotes = (1..=at.depth())
            .filter(|depth| Some(at.node(*depth).type_id()) == self.types.blockquote);
        let quote = quotes.next();
        if self.mode == FocusMode::Paragraph
            && let Some(quote) = quote
            && first_item.is_none_or(|item| quote < item)
        {
            return vec![vec![at.start(quote)..at.end(quote)]];
        }
        if let Some(item) = last_item {
            return vec![self.item(&at, item)];
        }
        let own = at.parent();
        let ty = Some(own.type_id());
        let verbatim = ty == self.types.code_block;
        let whole = !verbatim && (quote.is_some() || ty != self.types.paragraph);
        let mode = if whole {
            FocusMode::Paragraph
        } else {
            self.mode
        };
        let text = self.projection.line_text(index).unwrap_or_default();
        let ranges = pieces(text, line.from(), mode, verbatim);
        ranges.into_iter().map(|range| vec![range]).collect()
    }

    pub fn active(&self, selection: &Range<usize>) -> Vec<Range<usize>> {
        if self.mode == FocusMode::Off {
            return Vec::new();
        }
        let first = self.projection.line_at(selection.start);
        let last = self.projection.line_at(selection.end);
        let (Some(first), Some(last)) = (first, last) else {
            return Vec::new();
        };
        let mut found: Vec<Range<usize>> = Vec::new();
        if selection.is_empty() {
            let units = self.units(first);
            let caret = selection.start;
            let holds = |unit: &&Vec<Range<usize>>| unit.iter().any(|range| range.contains(&caret));
            let ends = |unit: &&Vec<Range<usize>>| {
                unit.iter()
                    .any(|range| range.start < caret && caret <= range.end)
            };
            let unit = units.iter().find(holds);
            found.extend(
                unit.or_else(|| units.iter().rfind(ends))
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            return found;
        }
        for unit in (first..=last).flat_map(|index| self.units(index)) {
            let touched = unit.iter().any(|range| meets(range, selection));
            if touched && !unit.iter().all(|range| found.contains(range)) {
                found.extend(unit);
            }
        }
        found.sort_by_key(|range| range.start);
        found
    }
}

pub fn faded(active: &[Range<usize>], from: usize, length: usize) -> Vec<Range<usize>> {
    if active.is_empty() {
        return Vec::new();
    }
    let mut outside = Vec::new();
    let mut at = 0;
    for range in active {
        let start = range.start.saturating_sub(from).min(length);
        let end = range.end.saturating_sub(from).min(length);
        if at < start {
            outside.push(at..start);
        }
        at = at.max(end);
    }
    if at < length {
        outside.push(at..length);
    }
    outside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::state;

    fn lit(text: &str, mode: FocusMode) -> Vec<String> {
        let state = state(text);
        let projection = Projection::of(state.doc(), state.schema());
        let writing = Writing {
            doc: state.doc(),
            projection: &projection,
            types: crate::editor::text::markdown::types(),
            mode,
        };
        let caret = state.selection().head(state.doc());
        let active = writing.active(&(caret..caret));
        let lines = projection.lines().iter().enumerate();
        lines
            .filter_map(|(index, line)| {
                let letters: Vec<char> = projection.line_text(index)?.chars().collect();
                let dim = faded(&active, line.from(), letters.len());
                let shown = letters.iter().enumerate();
                let shown = shown.filter(|(at, _)| !dim.iter().any(|range| range.contains(at)));
                let shown: String = shown.map(|(_, letter)| *letter).collect();
                (!shown.is_empty()).then_some(shown)
            })
            .collect()
    }

    #[test]
    fn a_sentence_is_lit_alone() {
        let text = "One here. Two i@s it! Three.\n\nNext.\n";
        assert_eq!(lit(text, FocusMode::Sentence), ["Two is it! "]);
        assert_eq!(
            lit(text, FocusMode::Paragraph),
            ["One here. Two is it! Three."]
        );
        assert_eq!(lit("One. Two.@\n", FocusMode::Sentence), ["Two."]);
    }

    #[test]
    fn sentences_are_found_around_links_and_marks() {
        let text = "This is **bold**, `code` a@nd a [link](https://e.com). See [[Projects/Roadmap]] and [[Missing]]. #tag\n";
        assert_eq!(
            lit(text, FocusMode::Sentence),
            ["This is **bold**, `code` and a [link](https://e.com). "]
        );
        let text = "One. See [[Projects/Roadmap]] and [[Missing]]. T@wo #tag\n";
        assert_eq!(lit(text, FocusMode::Sentence), ["Two #tag"]);
    }

    #[test]
    fn an_item_is_lit_without_the_list_below_it() {
        let text = "- fi@rst\n\n  more\n  - under\n- second\n";
        assert_eq!(lit(text, FocusMode::Paragraph), ["first", "more"]);
        let text = "- first\n  - un@der\n- second\n";
        assert_eq!(lit(text, FocusMode::Sentence), ["under"]);
    }

    #[test]
    fn a_quote_is_lit_whole_and_code_by_line() {
        let quote = "> a. b@.\n>\n> c\n\nd\n";
        assert_eq!(lit(quote, FocusMode::Paragraph), ["a. b.", "c"]);
        assert_eq!(lit(quote, FocusMode::Sentence), ["a. b."]);
    }

    #[test]
    fn nothing_fades_when_the_caret_has_no_text() {
        assert!(faded(&[], 3, 9).is_empty());
        let around = |lit: Range<usize>| faded(std::slice::from_ref(&lit), 3, 9);
        assert_eq!(around(5..7), [0..2, 4..9]);
        assert!(around(50..70).into_iter().eq(std::iter::once(0..9)));
        assert!(around(0..70).is_empty());
    }
}
