use std::collections::HashSet;

use ego_tree::{iter::Edge, NodeRef};
use scraper::{node::Element, Node};

use super::xml::{escape_xml, xml};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const REMOVED: [&str; 7] = [
    "script",
    "iframe",
    "object",
    "embed",
    "foreignObject",
    "audio",
    "video",
];

fn is_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic())
        && letters.all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.'))
}

fn is_local(value: &str) -> bool {
    let value = value.trim_start();
    value.starts_with('#') || value.starts_with("data:image/")
}

fn open_element(element: &Element, is_root: bool, out: &mut String) {
    out.push('<');
    out.push_str(element.name());
    if is_root {
        for (name, value) in [("xmlns", SVG_NAMESPACE), ("xmlns:xlink", XLINK_NAMESPACE)] {
            xml!(out, " {name}=\"{value}\"");
        }
    }
    let mut written = HashSet::new();
    for (name, value) in element.attrs() {
        let is_event = name.to_ascii_lowercase().starts_with("on");
        let is_remote = name == "href" && !is_local(value);
        if !is_name(name) || matches!(name, "xmlns" | "xlink") || is_event || is_remote {
            continue;
        }
        if !written.insert(name) {
            continue;
        }
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_xml(value, out);
        out.push('"');
    }
    out.push('>');
}

fn is_removed(node: NodeRef<'_, Node>) -> bool {
    let element = node.value().as_element();
    element.is_some_and(|element| !is_name(element.name()) || REMOVED.contains(&element.name()))
}

pub(super) fn svg_source(root: NodeRef<'_, Node>) -> String {
    let mut out = String::new();
    let mut skipped = None;
    for edge in root.traverse() {
        let (Edge::Open(node) | Edge::Close(node)) = edge;
        if let Some(removed) = skipped {
            if matches!(edge, Edge::Close(node) if node.id() == removed) {
                skipped = None;
            }
            continue;
        }
        if is_removed(node) {
            if matches!(edge, Edge::Open(_)) {
                skipped = Some(node.id());
            }
            continue;
        }
        match (node.value(), edge) {
            (Node::Element(element), Edge::Open(_)) => {
                open_element(element, node.id() == root.id(), &mut out);
            }
            (Node::Element(element), Edge::Close(_)) => {
                xml!(out, "</{}>", element.name());
            }
            (Node::Text(text), Edge::Open(_)) => escape_xml(text, &mut out),
            _ => {}
        }
    }
    out
}
