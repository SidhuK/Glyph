use super::super::{
    colors::Rgb,
    direction::{direction, is_rtl},
    style::declaration,
    tree::{Element, Name, Tag},
    xml::{escape_xml, xml},
};
use crate::text_color::TextColor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Level {
    #[default]
    Base,
    Raised,
    Lowered,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Link {
    Relation(String),
    Bookmark(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub struck: bool,
    pub underlined: bool,
    pub code: bool,
    pub linked: bool,
    pub level: Level,
    pub color: Option<Rgb>,
    pub fill: Option<Rgb>,
    pub half_points: Option<u32>,
    pub link: Option<Link>,
    pub pre: bool,
}

const SMALL: u32 = 18;

impl Marks {
    pub fn inside(&self, element: &Element) -> Self {
        let mut marks = self.clone();
        match element.tag {
            Tag::Strong | Tag::B | Tag::Th | Tag::Dt | Tag::Summary => marks.bold = true,
            Tag::Em | Tag::I | Tag::Cite | Tag::Dfn | Tag::Var => marks.italic = true,
            Tag::Del | Tag::S | Tag::Strike => marks.struck = true,
            Tag::U | Tag::Ins => marks.underlined = true,
            Tag::Code | Tag::Kbd | Tag::Samp => marks.code = true,
            Tag::Sup => marks.level = Level::Raised,
            Tag::Sub => marks.level = Level::Lowered,
            Tag::Small | Tag::Rt => marks.half_points = Some(SMALL),
            Tag::A => marks.linked = true,
            Tag::Mark => marks.fill = Rgb::of_highlight("yellow"),
            _ => {}
        }
        marks.read_style(element.get(Name::Style).unwrap_or_default());
        if let Some(color) = element.get(Name::Color).and_then(TextColor::parse) {
            marks.color = Some(Rgb::of_text(color));
        }
        if let Some(fill) = element.get(Name::Highlight).and_then(Rgb::of_highlight) {
            marks.fill = Some(fill);
        }
        marks
    }

    fn read_style(&mut self, style: &str) {
        let read = |name| declaration(style, name);
        if let Some(color) = read("color").and_then(Rgb::parse) {
            self.color = Some(color);
        }
        let fill = read("background-color").or_else(|| read("background"));
        if let Some(fill) = fill.and_then(Rgb::parse) {
            self.fill = Some(fill);
        }
        match read("font-weight") {
            Some("bold" | "bolder" | "600" | "700" | "800" | "900") => self.bold = true,
            Some("normal" | "400") => self.bold = false,
            _ => {}
        }
        if read("font-style") == Some("italic") {
            self.italic = true;
        }
        let line = read("text-decoration").unwrap_or_default();
        self.underlined |= line.contains("underline");
        self.struck |= line.contains("line-through");
    }

    pub fn linking(&self, run: &str) -> String {
        match &self.link {
            None => run.to_owned(),
            Some(Link::Relation(id)) => {
                format!("<w:hyperlink r:id=\"{id}\" w:history=\"1\">{run}</w:hyperlink>")
            }
            Some(Link::Bookmark(name)) => {
                format!("<w:hyperlink w:anchor=\"{name}\" w:history=\"1\">{run}</w:hyperlink>")
            }
        }
    }

    pub fn properties(&self, is_rtl: bool, lowered: i32) -> String {
        let mut out = String::new();
        if self.linked {
            out.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        } else if self.code && !self.pre {
            out.push_str("<w:rStyle w:val=\"CodeText\"/>");
        }
        if self.linked && self.code {
            out.push_str(
                "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>",
            );
        }
        for (is_on, tags) in [
            (self.bold, "<w:b/><w:bCs/>"),
            (self.italic, "<w:i/><w:iCs/>"),
            (self.struck, "<w:strike/>"),
        ] {
            if is_on {
                out.push_str(tags);
            }
        }
        if let Some(color) = self.color {
            xml!(out, "<w:color w:val=\"{}\"/>", color.hex());
        }
        if lowered != 0 {
            xml!(out, "<w:position w:val=\"{}\"/>", -lowered);
        }
        if let Some(size) = self.half_points {
            xml!(out, "<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>");
        }
        if self.underlined {
            out.push_str("<w:u w:val=\"single\"/>");
        }
        if let Some(fill) = self.fill {
            let fill = fill.hex();
            xml!(
                out,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
            );
        }
        match self.level {
            Level::Base => {}
            Level::Raised => out.push_str("<w:vertAlign w:val=\"superscript\"/>"),
            Level::Lowered => out.push_str("<w:vertAlign w:val=\"subscript\"/>"),
        }
        if is_rtl {
            out.push_str("<w:rtl/>");
        }
        if out.is_empty() {
            return out;
        }
        format!("<w:rPr>{out}</w:rPr>")
    }
}

pub(super) fn by_direction(text: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let (mut start, mut current) = (0, direction(text).unwrap_or(false));
    let mut last_strong = 0;
    for (at, letter) in text.char_indices() {
        let Some(is_rtl) = (is_rtl(letter) || letter.is_alphabetic()).then(|| is_rtl(letter))
        else {
            continue;
        };
        if is_rtl != current {
            let end = if current { last_strong } else { at };
            parts.push((current, &text[start..end]));
            (start, current) = (end, is_rtl);
        }
        last_strong = at + letter.len_utf8();
    }
    parts.push((current, &text[start..]));
    parts
}

pub(super) fn write_text(text: &str, out: &mut String) {
    for piece in text.split_inclusive(['\n', '\t']) {
        let words = piece.trim_end_matches(['\n', '\t']);
        if !words.is_empty() {
            out.push_str("<w:t xml:space=\"preserve\">");
            escape_xml(words, out);
            out.push_str("</w:t>");
        }
        match piece.as_bytes().last() {
            Some(b'\n') => out.push_str("<w:br/>"),
            Some(b'\t') => out.push_str("<w:tab/>"),
            _ => {}
        }
    }
}
