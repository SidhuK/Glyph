use super::{
    super::{
        callouts::{self, tone},
        colors::Rgb,
        style::declaration,
        tree::{text_of, Element, Name, Tag},
    },
    flow::Flow,
    paragraph::{Align, Bar, Place},
};

const QUOTE_INDENT: i32 = 240;
const DETAIL_INDENT: i32 = 360;
const QUOTE_BAR: Rgb = Rgb(0xd7_d7_d7);
const RULE: &str = "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"D7D7D7\"/></w:pBdr><w:spacing w:before=\"120\" w:after=\"240\"/></w:pPr></w:p>";

impl Place {
    pub fn page(width: i32) -> Self {
        Self {
            style: None,
            left: 0,
            width,
            bar: None,
            align: None,
            list_depth: 0,
            is_loose: false,
            keeps_next: false,
        }
    }

    pub fn indented(&self, by: i32) -> Self {
        let by = by.min((self.width - 720).max(0));
        Self {
            left: self.left + by,
            width: self.width - by,
            ..self.clone()
        }
    }
}

fn heading(tag: Tag) -> Option<&'static str> {
    Some(match tag {
        Tag::H1 => "Heading1",
        Tag::H2 => "Heading2",
        Tag::H3 => "Heading3",
        Tag::H4 => "Heading4",
        Tag::H5 => "Heading5",
        Tag::H6 => "Heading6",
        _ => return None,
    })
}

pub(super) fn align_of(element: &Element) -> Option<Align> {
    let style = element.get(Name::Style).unwrap_or_default();
    declaration(style, "text-align")
        .or_else(|| element.get(Name::Align))
        .or_else(|| (element.tag == Tag::Center).then_some("center"))
        .and_then(Align::parse)
}

impl<'a> Flow<'_, 'a> {
    pub(super) fn block(&mut self, element: &'a Element) -> bool {
        let mut place = self.place.clone();
        if let Some(align) = align_of(element) {
            place.align = Some(align);
        }
        if let Some(style) = heading(element.tag) {
            place.style = Some(style);
            self.anchor_block(element);
            self.children(element, place);
            return true;
        }
        match element.tag {
            Tag::P
            | Tag::Div
            | Tag::Section
            | Tag::Article
            | Tag::Main
            | Tag::Header
            | Tag::Footer
            | Tag::Nav
            | Tag::Figure
            | Tag::Figcaption
            | Tag::Center
            | Tag::Details
            | Tag::Summary
            | Tag::Dl
            | Tag::Dt
            | Tag::Caption => {
                self.anchor_block(element);
                place.keeps_next |= element.has_class(callouts::TITLE);
                self.children(element, place);
            }
            Tag::Dd => self.children(element, place.indented(DETAIL_INDENT)),
            Tag::Blockquote => self.quote(element, place),
            Tag::Pre => self.code_block(&text_of(&element.children), place),
            Tag::Ul | Tag::Ol => self.list(element, place),
            Tag::Li => self.item(element, place, None),
            Tag::Table => self.table(element, place),
            Tag::Hr => {
                self.end_marker();
                self.story.xml.push_str(RULE);
            }
            Tag::Thead | Tag::Tbody | Tag::Tfoot | Tag::Tr | Tag::Td | Tag::Th => {
                self.children(element, place);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn children(&mut self, element: &'a Element, place: Place) {
        let mut marks = self.marks.inside(element);
        if element.has_class(callouts::TITLE) {
            marks.bold = true;
            marks.color = place.bar.map(|bar| bar.color);
        }
        self.within(place, marks, |flow| flow.nodes(&element.children));
    }

    fn quote(&mut self, element: &'a Element, mut place: Place) {
        self.begin_box();
        let tone = tone(element);
        let at = place.left;
        place = place.indented(QUOTE_INDENT);
        place.style = Some(if tone.is_some() { "Callout" } else { "Quote" });
        place.list_depth = 0;
        place.bar = Some(Bar {
            at: at + QUOTE_INDENT,
            color: tone.map_or(QUOTE_BAR, |tone| tone.accent),
            fill: tone.map(|tone| tone.fill),
        });
        self.children(element, place);
        self.end_box();
    }

    pub(super) fn code_block(&mut self, text: &str, mut place: Place) {
        self.begin_box();
        place.style = Some("CodeBlock");
        place.bar = None;
        place.list_depth = 0;
        let mut marks = self.marks.clone();
        marks.pre = true;
        marks.code = true;
        let text = text.strip_prefix('\n').unwrap_or(text);
        self.within(place, marks, |flow| flow.text(text.trim_end_matches('\n')));
        self.end_box();
    }
}
