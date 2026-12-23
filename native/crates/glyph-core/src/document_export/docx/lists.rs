use super::{
    super::{
        document::TASK,
        tree::{Element, Name, Node, Tag},
    },
    flow::Flow,
    numbering::{BULLETS, LEVELS},
    paragraph::{Marker, Place},
};

const FIRST_INDENT: i32 = 720;
const NEXT_INDENT: i32 = 360;

fn is_done(item: &Element) -> bool {
    item.elements().any(|element| match element.tag {
        Tag::Input => element.get(Name::Checked).is_some(),
        Tag::P => is_done(element),
        _ => false,
    })
}

fn is_task_input(node: &Node) -> bool {
    matches!(node, Node::Element(element) if element.tag == Tag::Input)
}

impl<'a> Flow<'_, 'a> {
    pub(super) fn list(&mut self, list: &'a Element, place: Place) {
        self.end_marker();
        let is_first = place.list_depth == 0;
        let mut place = place.indented(if is_first { FIRST_INDENT } else { NEXT_INDENT });
        let level = place.list_depth.min(LEVELS - 1);
        place.list_depth += 1;
        place.style = place.style.or(Some("ListParagraph"));
        let is_loose = |item: &Element| item.elements().any(|child| child.tag == Tag::P);
        place.is_loose = list.elements().any(is_loose);
        let start = list
            .get(Name::Start)
            .and_then(|start| start.trim().parse().ok());
        let start: usize = start.unwrap_or(1);
        let numbers = (list.tag == Tag::Ol).then(|| self.shared.numbering.start(level, start));
        let mut number = start;
        for node in &list.children {
            let Node::Element(item) = node else { continue };
            if item.tag != Tag::Li {
                self.children(item, place.clone());
                continue;
            }
            let marker = if item.has_class(TASK) {
                let is_done = is_done(item);
                Marker::Task { is_done }
            } else {
                match numbers {
                    None => Marker::Number {
                        list: BULLETS,
                        level,
                    },
                    Some(Some(list)) => Marker::Number { list, level },
                    Some(None) => Marker::Words(format!("{number}.")),
                }
            };
            number = number.saturating_add(1);
            self.item(item, place.clone(), Some(marker));
        }
    }

    pub(super) fn item(&mut self, item: &'a Element, place: Place, marker: Option<Marker>) {
        let is_task = matches!(marker, Some(Marker::Task { .. }));
        self.end_marker();
        self.anchor_block(item);
        self.marker = marker;
        let marks = self.marks.inside(item);
        self.within(place, marks, |flow| {
            if is_task {
                flow.task_words(item);
            } else {
                flow.nodes(&item.children);
            }
            flow.end_marker();
        });
    }

    fn task_words(&mut self, item: &'a Element) {
        let is_own_box = |node: &Node| is_task_input(node);
        match item.children.iter().position(is_own_box) {
            Some(at) => self.nodes(&item.children[at + 1..]),
            None => {
                let mut children = item.children.iter();
                let is_paragraph =
                    |node: &&Node| matches!(node, Node::Element(first) if first.tag == Tag::P);
                let at = children.position(|node| is_paragraph(&node)).unwrap_or(0);
                if let Some(Node::Element(first)) = item.children.get(at) {
                    let place = self.place.clone();
                    let marks = self.marks.inside(first);
                    self.within(place, marks, |flow| {
                        let words = first.children.iter().position(is_task_input);
                        flow.nodes(&first.children[words.map_or(0, |at| at + 1)..]);
                    });
                }
                self.nodes(item.children.get(at + 1..).unwrap_or_default());
            }
        }
    }
}
