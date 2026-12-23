use ego_tree::NodeRef;
use scraper::{Html, Node as HtmlNode};
use url::Url;

use super::{
    markdown::Insert,
    marks::Marks,
    picture::PictureSource,
    style::local_css,
    svg::svg_source,
    tree::{Element, Name, Node, Picture, Tag},
};
use crate::{
    note_text::wiki_link::{WikiLink, WikiLinkAnchor},
    rel_path::{basename, display_name_from_path, is_image_path},
};

const DEEPEST: usize = 96;
const LONGEST_ADDRESS: usize = 2000;
const SCHEMES: [&str; 5] = ["http", "https", "mailto", "tel", "glyph"];

const REMOVED: [&str; 16] = [
    "script", "noscript", "template", "iframe", "frame", "object", "embed", "applet", "title",
    "head", "select", "datalist", "audio", "video", "canvas", "meta",
];

fn is_remote(href: &str) -> bool {
    let href = href.trim_start().to_ascii_lowercase();
    ["http:", "https:", "//"]
        .iter()
        .any(|start| href.starts_with(start))
}

fn address(href: &str) -> Option<String> {
    let href = href.trim();
    if href.starts_with('#') {
        return Some(href.to_owned());
    }
    let url = Url::parse(href).ok()?;
    let is_known = SCHEMES.contains(&url.scheme()) && url.as_str().len() <= LONGEST_ADDRESS;
    is_known.then(|| url.to_string())
}

fn picture_or_name(href: &str, alt: &str, wiki_embed: bool) -> Node {
    let href = href.trim();
    if is_remote(href) {
        let name = if alt.is_empty() { basename(href) } else { alt };
        let link = Element::new(Tag::A, vec![Node::Text(format!("[{name}]"))]);
        return Node::Element(match address(href) {
            Some(address) => link.with(Name::Href, address),
            None => link,
        });
    }
    let source = match href.get(..5) {
        Some(scheme) if scheme.eq_ignore_ascii_case("data:") => {
            PictureSource::Inline(href.to_owned())
        }
        _ => PictureSource::File {
            href: href.to_owned(),
            wiki_embed,
        },
    };
    let (width, height) = (None, None);
    Node::Picture(Picture {
        source,
        alt: alt.to_owned(),
        width,
        height,
    })
}

pub(super) struct TreeReader<'a> {
    pub inserts: &'a [Insert],
    pub marks: Marks,
    pub title: &'a str,
}

impl TreeReader<'_> {
    pub fn read(&self, html: &str) -> Vec<Node> {
        let page = Html::parse_fragment(html);
        self.children(*page.root_element(), 0)
    }

    fn children(&self, parent: NodeRef<'_, HtmlNode>, depth: usize) -> Vec<Node> {
        let mut nodes = Vec::new();
        for child in parent.children() {
            self.node(child, depth, &mut nodes);
        }
        nodes
    }

    fn node(&self, node: NodeRef<'_, HtmlNode>, depth: usize, out: &mut Vec<Node>) {
        let element = match node.value() {
            HtmlNode::Text(text) => return self.text(text, depth, out),
            HtmlNode::Element(element) => element,
            _ => return,
        };
        if depth >= DEEPEST {
            for text in node.descendants().filter_map(|node| node.value().as_text()) {
                self.text(text, depth, out);
            }
            return;
        }
        let name = element.name();
        if name == "svg" {
            let source = PictureSource::Svg(svg_source(node));
            let (alt, width, height) = ("SVG".to_owned(), None, None);
            return out.push(Node::Picture(Picture {
                source,
                alt,
                width,
                height,
            }));
        }
        if name == "img" {
            return self.image(element, out);
        }
        if REMOVED.contains(&name) {
            return;
        }
        let Some(tag) = Tag::parse(name) else {
            return out.extend(self.children(node, depth + 1));
        };
        let is_checkbox = element.attr("type") == Some("checkbox");
        if tag == Tag::Input && !is_checkbox {
            return;
        }
        let children = match tag {
            Tag::Style => {
                let css = node.children().filter_map(|node| node.value().as_text());
                vec![Node::Text(css.map(|css| local_css(css)).collect())]
            }
            _ => self.children(node, depth + 1),
        };
        let mut read = Element::new(tag, children);
        for (name, value) in element.attrs() {
            if let (Some(name), Some(value)) = (Name::parse(name), self.value(name, value)) {
                read.set(name, value);
            }
        }
        out.push(Node::Element(read));
    }

    fn value(&self, name: &str, value: &str) -> Option<String> {
        match Name::parse(name)? {
            Name::Href => address(value),
            Name::Style => Some(local_css(value)),
            _ => Some(value.to_owned()),
        }
    }

    fn image(&self, element: &scraper::node::Element, out: &mut Vec<Node>) {
        let side = |name| {
            element
                .attr(name)?
                .trim()
                .trim_end_matches("px")
                .parse()
                .ok()
        };
        let alt = element.attr("alt").unwrap_or_default().trim();
        let Some(href) = element.attr("src").filter(|src| !src.trim().is_empty()) else {
            return;
        };
        let mut node = picture_or_name(href, alt, false);
        if let Node::Picture(picture) = &mut node {
            picture.width = side("width").filter(|side: &f32| *side >= 1.);
            picture.height = side("height").filter(|side: &f32| *side >= 1.);
        }
        out.push(node);
    }

    fn text(&self, text: &str, depth: usize, out: &mut Vec<Node>) {
        self.marks.split(text, |part| match part {
            Err(text) => out.push(Node::Text(text.to_owned())),
            Ok(index) => {
                if let Some(insert) = self.inserts.get(index) {
                    out.extend(self.insert(insert, depth));
                }
            }
        });
    }

    fn insert(&self, insert: &Insert, depth: usize) -> Option<Node> {
        let picture = |source, alt: &str| {
            let (alt, width, height) = (alt.to_owned(), None, None);
            Some(Node::Picture(Picture {
                source,
                alt,
                width,
                height,
            }))
        };
        match insert {
            Insert::Wiki(link) => Some(self.wiki_link(link)),
            Insert::Footnote(number) => Some(Node::Footnote(*number)),
            Insert::Mermaid(source) => picture(PictureSource::Mermaid(source.clone()), "Mermaid"),
            Insert::Formula { source, is_display } => {
                let (alt, is_display) = (source.clone(), *is_display);
                let source = source.clone();
                picture(PictureSource::Formula { source, is_display }, &alt)
            }
            Insert::Embed(html) => {
                let page = Html::parse_fragment(html);
                let children = self.children(*page.root_element(), depth + 1);
                let has_content = children.iter().any(|node| match node {
                    Node::Text(text) => !text.trim().is_empty(),
                    Node::Element(element) => element.tag != Tag::Style,
                    Node::Picture(_) | Node::Footnote(_) => true,
                });
                let frame = Element::new(Tag::Div, children);
                has_content.then(|| Node::Element(frame.with(Name::Class, super::print::EMBED)))
            }
        }
    }

    fn wiki_link(&self, link: &WikiLink) -> Node {
        let alias = link.alias.as_deref();
        if link.is_embed {
            let name = alias.unwrap_or_else(|| display_name_from_path(&link.target));
            if is_image_path(&link.target) {
                return picture_or_name(&link.target, name, true);
            }
            return Node::Text(format!("[{name}]"));
        }
        let name = match alias {
            Some(alias) => alias.to_owned(),
            None => link.display_name(),
        };
        let shown = Element::new(Tag::A, vec![Node::Text(name)]);
        let is_here = display_name_from_path(&link.target) == self.title;
        Node::Element(match &link.anchor {
            Some(WikiLinkAnchor::Heading(heading)) if is_here => {
                shown.with(Name::Href, format!("#{heading}"))
            }
            _ => shown,
        })
    }
}
