use std::collections::{HashMap, HashSet};

use comrak::Anchorizer;
use percent_encoding::percent_decode_str;

use super::{
    callouts::read_callout,
    markdown::render,
    picture::PictureSource,
    reader::TreeReader,
    tree::{text_of, Element, Name, Node, Tag},
};
use crate::{note_text::preview::split_yaml_frontmatter, rel_path::display_name_from_path};

const UNNAMED: &str = "Glyph Print";
pub(super) const TASK: &str = "glyph-print-task";

#[derive(Clone, Debug)]
pub struct ExportDocument {
    pub title: String,
    pub(super) body: Vec<Node>,
    pub(super) footnotes: Vec<Vec<Node>>,
}

fn each_element(nodes: &mut [Node], visit: &mut impl FnMut(&mut Element)) {
    for node in nodes {
        if let Node::Element(element) = node {
            visit(element);
            each_element(&mut element.children, visit);
        }
    }
}

fn is_heading(tag: Tag) -> bool {
    matches!(
        tag,
        Tag::H1 | Tag::H2 | Tag::H3 | Tag::H4 | Tag::H5 | Tag::H6
    )
}

fn target_id(fragment: &str, ids: &HashSet<String>) -> Option<String> {
    let fragment = percent_decode_str(fragment).decode_utf8_lossy();
    let slug = Anchorizer::new().anchorize(&fragment);
    [fragment.into_owned(), slug]
        .into_iter()
        .find(|id| ids.contains(id))
}

#[derive(Default)]
struct HeadingNames {
    ids: HashSet<String>,
    repeats: HashMap<String, usize>,
}

impl HeadingNames {
    fn next(&mut self, words: &str) -> String {
        let slug = Anchorizer::new().anchorize(words);
        let repeats = self.repeats.entry(slug.clone()).or_default();
        let mut id = slug.clone();
        while self.ids.contains(&id) || id.is_empty() {
            *repeats += 1;
            id = format!("{slug}-{repeats}");
        }
        id
    }
}

fn connect_headings(nodes: &mut [Node]) {
    let mut names = HeadingNames::default();
    each_element(nodes, &mut |element| {
        if is_heading(element.tag) && element.get(Name::Id).is_none() {
            let id = names.next(text_of(&element.children).trim());
            element.set(Name::Id, id);
        }
        if let Some(id) = element.get(Name::Id).map(str::to_owned) {
            if id.is_empty() || !names.ids.insert(id) {
                element.remove(Name::Id);
            }
        }
    });
    each_element(nodes, &mut |element| {
        let fragment = element
            .get(Name::Href)
            .and_then(|href| href.strip_prefix('#'));
        let Some(fragment) = fragment else { return };
        match target_id(fragment, &names.ids) {
            Some(id) => element.set(Name::Href, format!("#{id}")),
            None => element.remove(Name::Href),
        }
    });
}

fn read_callouts(nodes: &mut [Node]) {
    each_element(nodes, &mut |element| {
        if element.tag == Tag::Blockquote {
            read_callout(element);
        }
    });
}

fn read_tasks(nodes: &mut [Node]) {
    each_element(nodes, &mut |item| {
        let first = item.children.iter().position(|node| !is_blank(node));
        let Some(first) = first.filter(|_| item.tag == Tag::Li) else {
            return;
        };
        if !matches!(&item.children[first], Node::Element(input) if input.tag == Tag::Input) {
            return;
        }
        item.set(Name::Class, TASK.to_owned());
        let words = item
            .children
            .iter()
            .skip(first + 1)
            .position(|node| !is_blank(node));
        let Some(words) = words.map(|words| first + 1 + words) else {
            return;
        };
        let input = item.children[first].clone();
        if let Node::Element(paragraph) = &mut item.children[words] {
            if paragraph.tag == Tag::P {
                paragraph
                    .children
                    .splice(0..0, [input, Node::Text(" ".to_owned())]);
                item.children.remove(first);
            }
        }
    });
}

fn collect_sources<'a>(nodes: &'a [Node], found: &mut Vec<&'a PictureSource>) {
    for node in nodes {
        match node {
            Node::Picture(picture) => found.push(&picture.source),
            Node::Element(element) => collect_sources(&element.children, found),
            Node::Text(_) | Node::Footnote(_) => {}
        }
    }
}

fn is_blank(node: &Node) -> bool {
    matches!(node, Node::Text(text) if text.trim().is_empty())
}

impl ExportDocument {
    pub fn read(markdown: &str, note_path: &str) -> Result<Self, String> {
        let (_, text) = split_yaml_frontmatter(markdown);
        let title = match display_name_from_path(note_path).trim() {
            "" => UNNAMED,
            title => title,
        };
        let rendered = render(&text)?;
        let reader = TreeReader {
            inserts: &rendered.inserts,
            marks: rendered.marks,
            title,
        };
        let mut body = reader.read(&rendered.html);
        if body.iter().all(is_blank) && !text.trim().is_empty() {
            body = vec![Node::Element(Element::new(
                Tag::Pre,
                vec![Node::Text(text)],
            ))];
        }
        read_callouts(&mut body);
        read_tasks(&mut body);
        connect_headings(&mut body);
        let notes = rendered.footnotes.iter().map(|html| {
            let mut note = reader.read(html);
            read_callouts(&mut note);
            read_tasks(&mut note);
            note
        });
        Ok(Self {
            title: title.to_owned(),
            body,
            footnotes: notes.collect(),
        })
    }

    pub fn picture_sources(&self) -> Vec<PictureSource> {
        let mut found = Vec::new();
        collect_sources(&self.body, &mut found);
        for note in &self.footnotes {
            collect_sources(note, &mut found);
        }
        let mut seen = HashSet::new();
        found.retain(|source| seen.insert(*source));
        found.into_iter().cloned().collect()
    }
}
