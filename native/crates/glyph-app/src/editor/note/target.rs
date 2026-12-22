use std::ops::Range;

use gpui::{Pixels, Point};
use markraft_core::{Node, kind::footnotes};
use markraft_gpui::EditorView;

use crate::editor::{
    popups::{Formula, formulas_on},
    present::{Facts, TokenKind, tokens_in},
    text::markdown,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Token(String),
    Footnote(usize),
    RawTask(usize),
    WikiLink(String),
    Formula(Formula),
    Link { href: String, address: Range<usize> },
}

fn attr(node: &Node, name: &str) -> String {
    let value = node.attrs().get(name).and_then(|value| value.as_str());
    value.unwrap_or_default().to_owned()
}

pub fn address_in(source: &str, href: &str) -> Option<Range<usize>> {
    let opened = source.rfind("](").filter(|_| source.starts_with('['))? + 2;
    let bracket = usize::from(source[opened..].starts_with('<'));
    let start = opened + bracket;
    let rest = &source[start..];
    let length = if !href.is_empty() && rest.starts_with(href) {
        href.len()
    } else {
        rest.find([')', '>', ' ']).unwrap_or(rest.len())
    };
    let chars = |bytes: usize| source[..bytes].chars().count();
    Some(chars(start)..chars(start + length))
}

fn token(facts: &Facts, view: &EditorView, line: usize, point: Point<Pixels>) -> Option<Target> {
    let text = facts.line_text(line);
    let people = facts.metrics.settings.people_mentions;
    let placed = facts.line(line)?;
    if facts.flow(line)?.own().kind.is_verbatim() {
        return None;
    }
    let found = tokens_in(text, people).into_iter().find_map(|token| {
        let from = text[..token.bytes.start].chars().count();
        let to = from + text[token.bytes.clone()].chars().count();
        let covers = placed.runs().iter().any(|run| {
            let types = markdown::types();
            let marked = [types.code, types.math, types.link, types.footnote_reference];
            let verbatim = marked.into_iter().flatten();
            run.char_from < to
                && from < run.char_to
                && verbatim.into_iter().any(|ty| run.marks.contains_type(ty))
        });
        let bounds = view.bounds_of(placed.from() + from..placed.from() + to)?;
        (!covers && bounds.contains(&point)).then(|| (token.kind, text[token.bytes].to_owned()))
    })?;
    let (kind, name) = found;
    Some(Target::Token(match kind {
        TokenKind::Tag => format!("#{}", name.trim_start_matches('#')),
        TokenKind::Person => format!("@{}", name.trim_start_matches('@')),
    }))
}

fn footnote(view: &EditorView, at: usize, point: Point<Pixels>) -> Option<Target> {
    let types = markdown::types();
    let doc = view.doc();
    let (range, _) = footnotes::marked_range_at(doc, types.footnote_reference?, at)?;
    if !view.bounds_of(range)?.contains(&point) {
        return None;
    }
    let label = footnotes::reference_at(doc, types, at)?;
    footnotes::definition(view.state().schema(), doc, types, &label).map(Target::Footnote)
}

fn definition(
    facts: &Facts,
    view: &EditorView,
    line: usize,
    point: Point<Pixels>,
) -> Option<Target> {
    let types = markdown::types();
    let from = facts.line(line)?.from();
    let label = footnotes::definition_label_at(view.doc(), types, from)?;
    let text = view.bounds_of(from..from)?;
    let on_label = point.x < text.left() && point.y >= text.top() && point.y < text.bottom();
    if !on_label {
        return None;
    }
    footnotes::first_reference(view.doc(), types, &label).map(Target::Footnote)
}

fn formula(view: &EditorView, line: usize, point: Point<Pixels>) -> Option<Target> {
    let projection = view.projection();
    let on_line = formulas_on(&projection, line);
    let only = on_line.len() == 1;
    let found = on_line.into_iter().find(|formula| {
        let selection = view.state().selection();
        let doc = view.state().doc();
        let open =
            formula.source.start <= selection.to(doc) && selection.from(doc) <= formula.source.end;
        let bounds = view.bounds_of(formula.source.clone());
        !open && (only && formula.display || bounds.is_some_and(|bounds| bounds.contains(&point)))
    });
    found.map(Target::Formula)
}

fn link(view: &EditorView, at: usize, point: Point<Pixels>) -> Option<Target> {
    let types = markdown::types();
    let doc = view.doc();
    let (range, mark) = footnotes::marked_range_at(doc, types.link?, at)?;
    if !view.bounds_of(range.clone())?.contains(&point) {
        return None;
    }
    let href = mark.attrs.get("href").and_then(|href| href.as_str())?;
    let source = doc.text_between(view.state().schema(), range.start, range.end, None, None);
    let address = address_in(&source, href).unwrap_or(0..range.len());
    Some(Target::Link {
        href: href.to_owned(),
        address: range.start + address.start..range.start + address.end,
    })
}

pub fn target_at(facts: &Facts, view: &EditorView, point: Point<Pixels>) -> Option<Target> {
    if let Some(at) = view.wiki_link_under(point)
        && let Some(node) = view.wiki_link_at(at)
    {
        return Some(Target::WikiLink(attr(&node, "target")));
    }
    let at = view.position_at(point);
    let line = view.projection().line_at(at)?;
    footnote(view, at, point)
        .or_else(|| definition(facts, view, line, point))
        .or_else(|| formula(view, line, point))
        .or_else(|| link(view, at, point))
        .or_else(|| token(facts, view, line, point))
}

#[cfg(test)]
mod tests {
    use super::address_in;

    #[test]
    fn a_link_address_is_found_inside_its_source() {
        assert_eq!(address_in("[a](https://b.c)", "https://b.c"), Some(4..15));
        assert_eq!(address_in("[é](<x y> \"t\")", "x y"), Some(5..8));
        assert_eq!(address_in("[a]()", ""), Some(4..4));
        assert_eq!(address_in("https://b.c", "https://b.c"), None);
    }
}
