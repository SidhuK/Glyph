use std::collections::HashMap;

use super::{
    super::{
        picture::Pictures,
        tree::{Element, Name, Node, Tag},
    },
    numbering::Numbering,
    paragraph::{task_box, Marker, Paragraph, Place},
    parts::{Media, Relations, Story},
    run::{Link, Marks},
};

pub(super) const FULL_WIDTH: i32 = 8640;
const GAP: &str =
    "<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"160\" w:lineRule=\"exact\"/></w:pPr></w:p>";

pub(super) struct Shared<'a> {
    pub pictures: &'a Pictures,
    pub media: Media<'a>,
    pub numbering: Numbering,
    pub ids: u32,
    pub targets: HashMap<String, String>,
    pub notes: &'a [Vec<Node>],
    pub cited: Vec<usize>,
}

impl Shared<'_> {
    pub fn next_id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }
}

pub(super) struct Flow<'f, 'a> {
    pub shared: &'f mut Shared<'a>,
    pub story: Story,
    pub place: Place,
    pub marks: Marks,
    pub marker: Option<Marker>,
    pub is_note: bool,
    anchor: String,
    paragraph: Option<Paragraph>,
    box_end: usize,
}

impl<'f, 'a> Flow<'f, 'a> {
    pub fn new(shared: &'f mut Shared<'a>, place: Place, is_note: bool) -> Self {
        let story = Story {
            xml: String::new(),
            relations: Relations::default(),
        };
        Self {
            shared,
            story,
            place,
            marks: Marks::default(),
            marker: None,
            is_note,
            anchor: String::new(),
            paragraph: None,
            box_end: 0,
        }
    }

    pub fn paragraph(&mut self) -> &mut Paragraph {
        let (place, marker, anchor) = (&self.place, &mut self.marker, &mut self.anchor);
        self.paragraph.get_or_insert_with(|| {
            let mut paragraph = Paragraph::new(place.clone(), marker.take());
            paragraph.anchor(&std::mem::take(anchor));
            paragraph
        })
    }

    pub fn end_paragraph(&mut self) {
        if let Some(paragraph) = self.paragraph.take().filter(|kept| !kept.is_empty()) {
            paragraph.write(&mut self.story.xml);
        }
    }

    pub fn end_marker(&mut self) {
        if self.marker.is_some() {
            self.paragraph();
        }
        self.end_paragraph();
    }

    pub fn lead_in(&mut self, xml: &str) {
        self.anchor.push_str(xml);
    }

    pub fn end_lead_in(&mut self) {
        if !self.anchor.is_empty() {
            self.paragraph();
        }
        self.end_paragraph();
    }

    pub fn finish(mut self) -> Story {
        self.end_lead_in();
        self.story
    }

    pub fn within(&mut self, place: Place, marks: Marks, work: impl FnOnce(&mut Self)) {
        self.end_paragraph();
        self.inline(marks, |flow| {
            let outer = std::mem::replace(&mut flow.place, place);
            work(flow);
            flow.end_paragraph();
            flow.place = outer;
        });
    }

    pub fn inline(&mut self, marks: Marks, work: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.marks, marks);
        work(self);
        self.marks = outer;
    }

    pub fn nodes(&mut self, nodes: &'a [Node]) {
        for node in nodes {
            match node {
                Node::Text(text) => self.text(text),
                Node::Element(element) => self.element(element),
                Node::Picture(picture) => self.picture(picture),
                Node::Footnote(number) => self.footnote_mark(*number),
            }
        }
    }

    pub fn text(&mut self, text: &str) {
        let is_blank = text.chars().all(|letter| letter.is_ascii_whitespace());
        if is_blank && self.paragraph.is_none() && !self.marks.pre {
            return;
        }
        let marks = self.marks.clone();
        self.paragraph().text(text, &marks);
    }

    fn remember_anchor(&mut self, element: &Element) {
        let name = element
            .get(Name::Id)
            .and_then(|id| self.shared.targets.get(id));
        let Some(name) = name.cloned() else { return };
        let id = self.shared.next_id();
        let anchor = format!(
            "<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/><w:bookmarkEnd w:id=\"{id}\"/>"
        );
        match &mut self.paragraph {
            Some(paragraph) => paragraph.anchor(&anchor),
            None => self.anchor.push_str(&anchor),
        }
    }

    fn link(&mut self, element: &Element) -> Option<Link> {
        let href = element.get(Name::Href)?;
        match href.strip_prefix('#') {
            Some(id) => self.shared.targets.get(id).cloned().map(Link::Bookmark),
            None => Some(Link::Relation(self.story.relations.link(href))),
        }
    }

    fn element(&mut self, element: &'a Element) {
        if self.block(element) {
            return;
        }
        self.remember_anchor(element);
        let mut marks = self.marks.inside(element);
        if element.tag == Tag::A {
            marks.link = self.link(element);
        }
        match element.tag {
            Tag::Style | Tag::Col | Tag::Colgroup | Tag::Wbr => {}
            Tag::Br => self.paragraph().break_line(),
            Tag::Input => {
                let checkbox = task_box(element.get(Name::Checked).is_some());
                self.paragraph().push(&checkbox);
            }
            Tag::Q => self.inline(marks, |flow| {
                flow.text("\u{201c}");
                flow.nodes(&element.children);
                flow.text("\u{201d}");
            }),
            _ => self.inline(marks, |flow| flow.nodes(&element.children)),
        }
    }

    pub fn anchor_block(&mut self, element: &Element) {
        self.end_paragraph();
        self.remember_anchor(element);
    }

    pub fn add_gap(&mut self) {
        self.story.xml.push_str(GAP);
    }

    pub fn begin_box(&mut self) {
        self.end_marker();
        if self.box_end > 0 && self.box_end == self.story.xml.len() {
            self.add_gap();
        }
    }

    pub fn end_box(&mut self) {
        self.end_paragraph();
        self.box_end = self.story.xml.len();
    }
}
