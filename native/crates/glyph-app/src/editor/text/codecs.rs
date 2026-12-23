use std::sync::LazyLock;

use glyph_core::note_text::markdown_paste::looks_like_markdown;
use markraft_commonmark::schema as md;
use markraft_commonmark::{CommonMarkCodecs, HardBreak, HouseStyle, HouseStyleHandle};
use markraft_core::{Slice, kind::Codecs};

use super::{markdown::schema, web};

static HOUSE: LazyLock<HouseStyleHandle> = LazyLock::new(|| {
    HouseStyleHandle::new(HouseStyle {
        hard_break: HardBreak::Spaces,
        ..HouseStyle::default()
    })
});

pub fn house_style() -> HouseStyleHandle {
    HOUSE.clone()
}

#[derive(Clone, Debug)]
pub struct NoteCodecs(CommonMarkCodecs);

impl Default for NoteCodecs {
    fn default() -> Self {
        Self(CommonMarkCodecs::new(schema().clone(), house_style()))
    }
}

fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_prose(slice: &Slice) -> bool {
    let paragraph = schema().node_id(md::PARAGRAPH);
    let mut nodes = slice.content().iter();
    nodes.all(|node| node.is_inline(schema()) || Some(node.type_id()) == paragraph)
}

impl NoteCodecs {
    fn literal(&self, line: &str) -> String {
        self.0
            .to_markup(&self.0.from_text(line))
            .unwrap_or_else(|| line.to_owned())
    }

    fn literal_paragraphs(&self, text: &str, line_end: &str) -> Slice {
        let paragraphs = text.split("\n\n").map(|paragraph| {
            let lines = paragraph.split('\n').filter(|line| !line.trim().is_empty());
            let lines: Vec<String> = lines.map(|line| self.literal(line)).collect();
            lines.join(line_end)
        });
        let paragraphs: Vec<String> = paragraphs.filter(|text| !text.is_empty()).collect();
        self.0
            .from_markup(&paragraphs.join("\n\n"))
            .unwrap_or_else(|| self.0.from_text(text))
    }
}

impl Codecs for NoteCodecs {
    fn to_text(&self, slice: &Slice) -> String {
        self.0.to_text(slice)
    }

    fn to_markup(&self, slice: &Slice) -> Option<String> {
        self.0.to_markup(slice)
    }

    fn to_html(&self, slice: &Slice) -> Option<String> {
        self.0.to_html(slice)
    }

    fn from_html(&self, html: &str) -> Option<Slice> {
        web::read(html, &HOUSE)
    }

    fn from_markup(&self, markup: &str) -> Option<Slice> {
        let text = unix_lines(markup);
        if looks_like_markdown(&text) || text.trim().is_empty() {
            return self.0.from_markup(&text);
        }
        if text.contains('\n') {
            return Some(self.literal_paragraphs(&text, "\n\n"));
        }
        Some(self.0.from_text(&text))
    }

    fn is_markup_source(&self, text: &str, html: &Slice) -> bool {
        let same = |a: &str, b: &str| {
            let letters = |text: &str| text.split_whitespace().collect::<String>();
            letters(a) == letters(b)
        };
        looks_like_markdown(text) && is_prose(html) && same(text, &self.0.to_text(html))
    }

    fn from_text(&self, text: &str) -> Slice {
        let text = unix_lines(text);
        if text.contains('\n') {
            return self.literal_paragraphs(&text, "  \n");
        }
        self.0.from_text(&text)
    }

    fn copied(&self, slice: &Slice) -> Slice {
        self.0.copied(slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(slice: Slice) -> String {
        NoteCodecs::default().to_markup(&slice).unwrap()
    }

    #[test]
    fn prose_is_pasted_as_written_and_markdown_as_markdown() {
        let codecs = NoteCodecs::default();
        let pasted = |text: &str| read(codecs.from_markup(text).unwrap());
        assert_eq!(pasted("one\r\ntwo\r\n\r\nthree"), "one\n\ntwo\n\nthree");
        assert_eq!(pasted("- a\r\n- b"), "- a\n- b");
        assert_eq!(pasted("2*3*4"), "2\\*3\\*4");
        assert_eq!(pasted("Use **bold** text"), "Use **bold** text");
        assert_eq!(pasted("#tag and @ada"), "#tag and @ada");
    }

    #[test]
    fn unformatted_text_keeps_its_lines_with_hard_breaks() {
        let codecs = NoteCodecs::default();
        let pasted = |text: &str| read(codecs.from_text(text));
        assert_eq!(pasted("a\nb\n\n# c"), "a  \nb\n\n\\# c");
    }

    #[test]
    fn web_pages_arrive_as_markdown() {
        let codecs = NoteCodecs::default();
        let html =
            "<h2>Plan</h2><ul><li>a <b>b</b></li><li><a href=\"https://x.y\">c</a></li></ul>";
        let read = read(codecs.from_html(html).unwrap());
        assert_eq!(read, "## Plan\n\n- a **b**\n- [c](https://x.y)");
    }
}
