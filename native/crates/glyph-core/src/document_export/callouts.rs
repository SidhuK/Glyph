use std::sync::LazyLock;

use regex::Regex;

use super::{
    colors::Rgb,
    tree::{Element, Name, Node, Tag},
};

static MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*\[!([A-Za-z_-]+)\][+-]?[ \t]*").expect("callout pattern is valid")
});

pub(super) const TITLE: &str = "glyph-print-callout-title";
const CALLOUT: &str = "glyph-print-callout";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tone {
    pub accent: Rgb,
    pub fill: Rgb,
}

fn kind_name(kind: &str) -> String {
    let kind = kind.to_ascii_lowercase();
    if kind == "warn" {
        "warning".to_owned()
    } else {
        kind
    }
}

fn default_title(kind: &str) -> String {
    let mut title = kind.to_owned();
    if let Some(first) = title.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    title
}

fn split_first_line(children: Vec<Node>) -> (Vec<Node>, Vec<Node>) {
    let (mut line, mut rest) = (Vec::new(), Vec::new());
    let mut children = children.into_iter();
    for child in children.by_ref() {
        match child {
            Node::Text(text) => match text.split_once('\n') {
                Some((before, after)) => {
                    line.push(Node::Text(before.to_owned()));
                    rest.push(Node::Text(after.to_owned()));
                    break;
                }
                None => line.push(Node::Text(text)),
            },
            Node::Element(element) if element.tag == Tag::Br => break,
            child => line.push(child),
        }
    }
    rest.extend(children);
    (line, rest)
}

fn is_blank(node: &Node) -> bool {
    matches!(node, Node::Text(text) if text.trim().is_empty())
}

pub(super) fn read_callout(quote: &mut Element) {
    let Some(at) = quote.children.iter().position(|node| !is_blank(node)) else {
        return;
    };
    let Node::Element(first) = &mut quote.children[at] else {
        return;
    };
    let Some(Node::Text(text)) = first.children.first().filter(|_| first.tag == Tag::P) else {
        return;
    };
    let Some(marker) = MARKER.captures(text) else {
        return;
    };
    let kind = kind_name(&marker[1]);
    let after = text[marker[0].len()..].to_owned();
    first.children[0] = Node::Text(after);
    let (mut title, rest) = split_first_line(std::mem::take(&mut first.children));
    if title.iter().all(is_blank) {
        title = vec![Node::Text(default_title(&kind))];
    }
    first.children = rest;
    if first.children.iter().all(is_blank) {
        quote.children.remove(at);
    }
    let title = Element::new(Tag::Div, title).with(Name::Class, TITLE);
    quote.children.insert(at, Node::Element(title));
    quote.set(Name::Class, format!("{CALLOUT} {CALLOUT}-{kind}"));
}

pub(super) fn tone(quote: &Element) -> Option<Tone> {
    if !quote.has_class(CALLOUT) {
        return None;
    }
    let is = |kind: &str| quote.has_class(&format!("{CALLOUT}-{kind}"));
    let (accent, fill) = if is("info") {
        (0x33_7e_a9, 0xf1_f6_f9)
    } else if is("tip") || is("success") {
        (0x44_83_61, 0xf2_f6_f4)
    } else if is("warning") {
        (0xb4_7c_09, 0xfa_f6_ee)
    } else if is("error") {
        (0xd4_4c_47, 0xfc_f2_f2)
    } else {
        (0x3a_55_c1, 0xf1_f4_fc)
    };
    let (accent, fill) = (Rgb(accent), Rgb(fill));
    Some(Tone { accent, fill })
}
