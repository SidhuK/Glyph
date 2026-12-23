use super::{
    super::{colors::Rgb, direction::direction, xml::xml},
    run::{by_direction, write_text, Marks},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Center,
    Right,
    Both,
}

impl Align {
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "left" | "start" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" | "end" => Some(Self::Right),
            "justify" => Some(Self::Both),
            _ => None,
        }
    }

    fn value(self, is_rtl: bool) -> &'static str {
        match self {
            Self::Left if is_rtl => "right",
            Self::Left => "left",
            Self::Center => "center",
            Self::Right if is_rtl => "left",
            Self::Right => "right",
            Self::Both => "both",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bar {
    pub at: i32,
    pub color: Rgb,
    pub fill: Option<Rgb>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub style: Option<&'static str>,
    pub left: i32,
    pub width: i32,
    pub bar: Option<Bar>,
    pub align: Option<Align>,
    pub list_depth: usize,
    pub is_loose: bool,
    pub keeps_next: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Marker {
    Number { list: usize, level: usize },
    Task { is_done: bool },
    Words(String),
}

pub(super) const HANGING: i32 = 360;
const BAR_GAP: i32 = 8;
const WIDEST_GAP: i32 = 31;
const TWIPS_PER_POINT: i32 = 20;

pub(super) struct Paragraph {
    pub place: Place,
    marker: Option<Marker>,
    runs: String,
    ends_in_space: bool,
    is_rtl: Option<bool>,
}

impl Paragraph {
    pub fn new(place: Place, marker: Option<Marker>) -> Self {
        Self {
            place,
            marker,
            runs: String::new(),
            ends_in_space: true,
            is_rtl: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty() && self.marker.is_none()
    }

    pub fn push(&mut self, xml: &str) {
        self.runs.push_str(xml);
        self.ends_in_space = false;
    }

    pub fn anchor(&mut self, xml: &str) {
        self.runs.push_str(xml);
    }

    pub fn break_line(&mut self) {
        while self.runs.ends_with(" </w:t></w:r>") {
            let end = self.runs.len() - " </w:t></w:r>".len();
            self.runs.replace_range(end..=end, "");
        }
        self.runs.push_str("<w:r><w:br/></w:r>");
        self.ends_in_space = true;
    }

    fn collapsed(&mut self, text: &str) -> String {
        let mut words = String::with_capacity(text.len());
        for letter in text.chars() {
            let is_space = matches!(letter, ' ' | '\t' | '\n' | '\r' | '\u{c}');
            if !is_space {
                words.push(letter);
            } else if !self.ends_in_space {
                words.push(' ');
            }
            self.ends_in_space = is_space;
        }
        words
    }

    pub fn text(&mut self, text: &str, marks: &Marks) {
        let words = if marks.pre {
            text.to_owned()
        } else {
            self.collapsed(text)
        };
        if words.is_empty() {
            return;
        }
        if self.is_rtl.is_none() {
            self.is_rtl = direction(&words);
        }
        for (is_rtl, part) in by_direction(&words) {
            let mut run = format!("<w:r>{}", marks.properties(is_rtl, 0));
            write_text(part, &mut run);
            run.push_str("</w:r>");
            self.runs.push_str(&marks.linking(&run));
        }
    }

    fn properties(&self) -> String {
        let place = &self.place;
        let is_rtl = self.is_rtl.unwrap_or(false);
        let mut out = String::new();
        if let Some(style) = place.style {
            xml!(out, "<w:pStyle w:val=\"{style}\"/>");
        }
        if place.keeps_next {
            out.push_str("<w:keepNext/>");
        }
        if let Some(Marker::Number { list, level }) = self.marker {
            xml!(
                out,
                "<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{list}\"/></w:numPr>"
            );
        }
        let hanging = if self.marker.is_some() { HANGING } else { 0 };
        if let Some(bar) = place.bar {
            let gap = (place.left - hanging - bar.at) / TWIPS_PER_POINT + BAR_GAP;
            let (gap, color) = (gap.clamp(0, WIDEST_GAP), bar.color.hex());
            let side = if is_rtl { "right" } else { "left" };
            xml!(
                out,
                "<w:pBdr><w:{side} w:val=\"single\" w:sz=\"18\" w:space=\"{gap}\" w:color=\"{color}\"/></w:pBdr>"
            );
            if let Some(fill) = bar.fill {
                let fill = fill.hex();
                xml!(
                    out,
                    "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
                );
            }
        }
        if is_rtl {
            out.push_str("<w:bidi/>");
        }
        if place.left > 0 || hanging > 0 {
            xml!(out, "<w:ind w:left=\"{}\"", place.left);
            if hanging > 0 {
                xml!(out, " w:hanging=\"{hanging}\"");
            }
            out.push_str("/>");
        }
        if place.is_loose && place.list_depth > 0 {
            out.push_str("<w:contextualSpacing w:val=\"0\"/>");
        }
        if let Some(align) = place.align {
            xml!(out, "<w:jc w:val=\"{}\"/>", align.value(is_rtl));
        }
        out
    }

    pub fn write(self, out: &mut String) {
        out.push_str("<w:p>");
        let properties = self.properties();
        if !properties.is_empty() {
            xml!(out, "<w:pPr>{properties}</w:pPr>");
        }
        match &self.marker {
            Some(Marker::Task { is_done }) => {
                out.push_str(&task_box(*is_done));
                out.push_str("<w:r><w:tab/></w:r>");
            }
            Some(Marker::Words(words)) => {
                out.push_str("<w:r>");
                write_text(words, out);
                out.push_str("<w:tab/></w:r>");
            }
            Some(Marker::Number { .. }) | None => {}
        }
        out.push_str(&self.runs);
        out.push_str("</w:p>");
    }
}

pub(super) fn task_box(is_done: bool) -> String {
    let (letter, state) = if is_done {
        ("\u{2612}", 1)
    } else {
        ("\u{2610}", 0)
    };
    let font = "MS Gothic";
    format!(
        "<w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val=\"{state}\"/>\
         <w14:checkedState w14:val=\"2612\" w14:font=\"{font}\"/>\
         <w14:uncheckedState w14:val=\"2610\" w14:font=\"{font}\"/></w14:checkbox></w:sdtPr>\
         <w:sdtContent><w:r><w:rPr><w:rFonts w:ascii=\"{font}\" w:eastAsia=\"{font}\" \
         w:hAnsi=\"{font}\" w:hint=\"eastAsia\"/></w:rPr><w:t>{letter}</w:t></w:r></w:sdtContent></w:sdt>"
    )
}
