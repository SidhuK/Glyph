use std::collections::HashMap;

use comrak::{
    format_html,
    nodes::{AstNode, Node, NodeValue},
    parse_document, Arena, Options,
};

use super::{embeds::replace_raw_embeds, marks::Marks};
use crate::note_text::wiki_link::{wiki_link_spans, WikiLink};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Insert {
    Wiki(WikiLink),
    Embed(String),
    Mermaid(String),
    Formula { source: String, is_display: bool },
    Footnote(usize),
}

pub(super) struct Rendered {
    pub html: String,
    pub footnotes: Vec<String>,
    pub inserts: Vec<Insert>,
    pub marks: Marks,
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.highlight = true;
    options.extension.superscript = true;
    options.extension.subscript = true;
    options.extension.footnotes = true;
    options.extension.math_dollars = true;
    options.extension.math_code = true;
    options.extension.cjk_friendly_emphasis = true;
    options.parse.leave_footnote_definitions = true;
    options.render.r#unsafe = true;
    options
}

fn mark_wiki_links(text: &str, marks: Marks, inserts: &mut Vec<Insert>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (range, raw) in wiki_link_spans(text) {
        let Some(link) = WikiLink::parse(raw) else {
            continue;
        };
        out.push_str(&text[cursor..range.start]);
        out.push_str(&marks.write(inserts.len()));
        inserts.push(Insert::Wiki(link));
        cursor = range.end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn is_language(info: &str, wanted: &str) -> bool {
    let language = info.split_whitespace().next().unwrap_or_default();
    language.eq_ignore_ascii_case(wanted)
}

struct Reader {
    marks: Marks,
    inserts: Vec<Insert>,
    numbers: HashMap<String, usize>,
}

impl Reader {
    fn add(&mut self, insert: Insert) -> NodeValue {
        self.inserts.push(insert);
        NodeValue::Raw(self.marks.write(self.inserts.len() - 1))
    }

    fn restore(&self, text: &mut String) {
        if let Some(written) = self.marks.as_written(text, &self.inserts) {
            *text = written;
        }
    }

    fn block(&mut self, info: &str, literal: &str) -> Option<NodeValue> {
        let source = literal.trim_end_matches('\n').to_owned();
        if is_language(info, "mermaid") {
            return Some(self.add(Insert::Mermaid(source)));
        }
        if is_language(info, "math") {
            let is_display = true;
            return Some(self.add(Insert::Formula { source, is_display }));
        }
        let is_page = is_language(info, "html") || is_language(info, "svg");
        is_page.then(|| self.add(Insert::Embed(source)))
    }

    fn read(&mut self, value: &mut NodeValue) {
        let replaced = match value {
            NodeValue::Code(code) => {
                self.restore(&mut code.literal);
                None
            }
            NodeValue::HtmlBlock(html) => {
                self.restore(&mut html.literal);
                None
            }
            NodeValue::HtmlInline(html) => {
                self.restore(html);
                None
            }
            NodeValue::Link(link) | NodeValue::Image(link) => {
                self.restore(&mut link.url);
                self.restore(&mut link.title);
                None
            }
            NodeValue::CodeBlock(code) => {
                self.restore(&mut code.literal);
                self.block(&code.info, &code.literal)
            }
            NodeValue::Math(math) => {
                self.restore(&mut math.literal);
                Some(self.add(Insert::Formula {
                    source: math.literal.trim().to_owned(),
                    is_display: math.display_math,
                }))
            }
            NodeValue::FootnoteReference(reference) => {
                let next = self.numbers.len() + 1;
                let name = reference.name.to_lowercase();
                let number = *self.numbers.entry(name).or_insert(next);
                Some(self.add(Insert::Footnote(number)))
            }
            _ => None,
        };
        if let Some(replaced) = replaced {
            *value = replaced;
        }
    }
}

fn html_of(node: Node<'_>, options: &Options<'_>) -> String {
    let mut html = String::new();
    format_html(node, options, &mut html).expect("text accepts writes");
    html
}

fn take_definitions<'a>(root: Node<'a>) -> Vec<(String, Node<'a>)> {
    let is_definition =
        |node: &&'a AstNode<'a>| matches!(node.data().value, NodeValue::FootnoteDefinition(_));
    let definitions: Vec<Node<'a>> = root.descendants().filter(is_definition).collect();
    let mut found = Vec::new();
    for node in definitions {
        let mut data = node.data_mut();
        if let NodeValue::FootnoteDefinition(definition) = &data.value {
            let name = definition.name.to_lowercase();
            data.value = NodeValue::Document;
            drop(data);
            found.push((name, node));
        }
    }
    found
}

fn keep_in_place<'a>(definition: Node<'a>, name: &str, arena: &'a Arena<'a>) {
    let label = NodeValue::Text(format!("[^{name}]: ").into());
    let label = arena.alloc(AstNode::from(label));
    match definition.first_child() {
        Some(first) if matches!(first.data().value, NodeValue::Paragraph) => first.prepend(label),
        _ => {
            let paragraph = arena.alloc(AstNode::from(NodeValue::Paragraph));
            paragraph.append(label);
            definition.prepend(paragraph);
        }
    }
    while let Some(child) = definition.first_child() {
        definition.insert_before(child);
    }
    definition.detach();
}

pub(super) fn render(markdown: &str) -> Result<Rendered, String> {
    let marks = Marks::unused_in(markdown).ok_or("The note uses every private character.")?;
    let mut inserts = Vec::new();
    let text = replace_raw_embeds(markdown, |html| {
        inserts.push(Insert::Embed(html));
        marks.write(inserts.len() - 1)
    });
    let text = mark_wiki_links(&text, marks, &mut inserts);
    let options = options();
    let arena = Arena::new();
    let root = parse_document(&arena, &text, &options);
    let mut reader = Reader {
        marks,
        inserts,
        numbers: HashMap::new(),
    };
    let definitions = take_definitions(root);
    for node in root.descendants() {
        reader.read(&mut node.data_mut().value);
    }
    let mut footnotes = vec![String::new(); reader.numbers.len()];
    for (name, node) in definitions {
        match reader.numbers.get(&name) {
            Some(number) if footnotes[number - 1].is_empty() => {
                node.detach();
                footnotes[number - 1] = html_of(node, &options);
            }
            _ => keep_in_place(node, &name, &arena),
        }
    }
    Ok(Rendered {
        html: html_of(root, &options),
        footnotes,
        inserts: reader.inserts,
        marks,
    })
}
