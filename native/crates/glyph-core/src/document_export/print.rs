use std::collections::HashSet;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

use super::{
    direction::direction_of,
    document::ExportDocument,
    picture::{picture_words, PictureSource, Pictures},
    tree::{Element, Name, Node, Picture, Tag},
    xml::{escape_xml, xml},
};

pub(super) const EMBED: &str = "glyph-print-html-embed";
const STYLE: &str = include_str!("print.css");
const POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'";
const WIDE_TABLE_COLUMNS: usize = 8;
const VOID: [Tag; 5] = [Tag::Br, Tag::Col, Tag::Hr, Tag::Input, Tag::Wbr];

struct Page<'a> {
    pictures: &'a Pictures,
    html: String,
    met_footnotes: HashSet<usize>,
}

fn text_direction(element: &Element) -> Option<&'static str> {
    match element.tag {
        Tag::P | Tag::Li | Tag::Td | Tag::Th | Tag::Summary => Some("auto"),
        Tag::H1 | Tag::H2 | Tag::H3 | Tag::H4 | Tag::H5 | Tag::H6 => Some("auto"),
        Tag::Ul | Tag::Ol | Tag::Blockquote | Tag::Table => {
            let is_rtl = direction_of(&element.children) == Some(true);
            is_rtl.then_some("rtl")
        }
        _ => None,
    }
}

fn rows<'a>(part: &'a Element) -> impl Iterator<Item = &'a Element> {
    part.elements().flat_map(|child| match child.tag {
        Tag::Tr => vec![child],
        _ => child.elements().filter(|row| row.tag == Tag::Tr).collect(),
    })
}

fn is_wide(table: &Element) -> bool {
    rows(table)
        .next()
        .is_some_and(|row| row.elements().count() > WIDE_TABLE_COLUMNS)
}

impl Page<'_> {
    fn attribute(&mut self, name: &str, value: &str) {
        xml!(self.html, " {name}=\"");
        escape_xml(value, &mut self.html);
        self.html.push('"');
    }

    fn open(&mut self, element: &Element) {
        let tag = element.tag;
        self.html.push('<');
        self.html.push_str(tag.as_str());
        let is_wide = tag == Tag::Table && is_wide(element);
        for (name, value) in &element.attributes {
            if !(is_wide && *name == Name::Class) {
                self.attribute(name.as_str(), value);
            }
        }
        if let (None, Some(direction)) = (element.get(Name::Dir), text_direction(element)) {
            self.attribute(Name::Dir.as_str(), direction);
        }
        match tag {
            Tag::Details => self.attribute("open", ""),
            Tag::Table if is_wide => {
                self.attribute(Name::Class.as_str(), "glyph-print-wide");
            }
            _ => {}
        }
        self.html.push('>');
    }

    fn nodes(&mut self, nodes: &[Node]) {
        for node in nodes {
            self.node(node);
        }
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Text(text) => escape_xml(text, &mut self.html),
            Node::Picture(picture) => self.picture(picture),
            Node::Footnote(number) => self.footnote_mark(*number),
            Node::Element(element) => {
                self.open(element);
                if VOID.contains(&element.tag) {
                    return;
                }
                match (element.tag, &element.children[..]) {
                    (Tag::Style, [Node::Text(css)]) => self.html.push_str(css),
                    (_, children) => self.nodes(children),
                }
                xml!(self.html, "</{}>", element.tag.as_str());
            }
        }
    }

    fn footnote_mark(&mut self, number: usize) {
        self.html.push_str("<sup><a");
        if self.met_footnotes.insert(number) {
            self.attribute("id", &format!("glyph-footnote-mark-{number}"));
        }
        xml!(
            self.html,
            " href=\"#glyph-footnote-{number}\">{number}</a></sup>"
        );
    }

    fn picture(&mut self, picture: &Picture) {
        let Some(found) = self.pictures.get(&picture.source) else {
            if let Some(words) = picture_words(picture) {
                self.node(&words);
            }
            return;
        };
        let source = format!(
            "data:{};base64,{}",
            found.format,
            BASE64.encode(&found.bytes)
        );
        self.html.push_str("<img src=\"");
        self.html.push_str(&source);
        self.html.push('"');
        self.attribute("alt", &picture.alt);
        let is_drawn = !matches!(
            picture.source,
            PictureSource::File { .. } | PictureSource::Inline(_)
        );
        let mut style = String::new();
        if let Some(width) = picture.width.or(is_drawn.then_some(found.width)) {
            xml!(style, "width: {width}px;");
        }
        match &picture.source {
            PictureSource::Formula {
                is_display: true, ..
            } => {
                self.attribute("class", "glyph-print-formula");
            }
            PictureSource::Formula { .. } => {
                xml!(style, "vertical-align: -{}px;", found.below_baseline);
            }
            PictureSource::Mermaid(_) => self.attribute("class", "glyph-print-diagram"),
            _ => {}
        }
        self.attribute("style", &style);
        self.html.push('>');
    }

    fn footnotes(&mut self, footnotes: &[Vec<Node>]) {
        if footnotes.is_empty() {
            return;
        }
        self.html
            .push_str("\n<section class=\"glyph-print-footnotes\"><ol>");
        for (index, note) in footnotes.iter().enumerate() {
            let number = index + 1;
            xml!(
                self.html,
                "\n<li id=\"glyph-footnote-{number}\" dir=\"auto\">"
            );
            self.nodes(note);
            self.html.push_str("</li>");
        }
        self.html.push_str("\n</ol></section>");
    }
}

pub fn print_html(document: &ExportDocument, pictures: &Pictures) -> String {
    let mut page = Page {
        pictures,
        html: String::new(),
        met_footnotes: HashSet::new(),
    };
    page.html
        .push_str("<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n");
    page.html
        .push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"");
    page.html.push_str(POLICY);
    page.html.push_str(
        "\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>",
    );
    escape_xml(&document.title, &mut page.html);
    page.html.push_str("</title>\n<style>");
    page.html.push_str(STYLE);
    page.html
        .push_str("</style>\n</head>\n<body>\n<main class=\"glyph-print\">\n");
    page.nodes(&document.body);
    page.footnotes(&document.footnotes);
    page.html.push_str("\n</main>\n</body>\n</html>\n");
    page.html
}
