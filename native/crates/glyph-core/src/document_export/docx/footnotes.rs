use super::{
    super::{
        tree::text_of,
        xml::{escaped, xml},
    },
    flow::{Flow, Shared, FULL_WIDTH},
    paragraph::Place,
    parts::Story,
};

const SEPARATORS: &str = "<w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>";
const RAISED: &str = "<w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr>";

impl Flow<'_, '_> {
    pub(super) fn footnote_mark(&mut self, number: usize) {
        let cited = self.shared.cited.iter().position(|cited| *cited == number);
        if self.is_note {
            let text = self.shared.notes.get(number - 1).map(|note| text_of(note));
            let words = match (cited, text) {
                (Some(shown), _) => format!("[{}]", shown + 1),
                (None, Some(text)) => format!("[{}]", text.trim()),
                (None, None) => return,
            };
            let run = format!(
                "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                escaped(&words)
            );
            return self.paragraph().push(&run);
        }
        let mut out = String::new();
        match cited {
            Some(shown) => {
                let shown = shown + 1;
                xml!(
                    out,
                    "<w:fldSimple w:instr=\" NOTEREF _GlyphNote{number} \\f \\h \"><w:r>{RAISED}<w:t>{shown}</w:t></w:r></w:fldSimple>"
                );
            }
            None => {
                self.shared.cited.push(number);
                let shown = self.shared.cited.len();
                let id = self.shared.next_id();
                xml!(
                    out,
                    "<w:bookmarkStart w:id=\"{id}\" w:name=\"_GlyphNote{number}\"/><w:r>{RAISED}<w:footnoteReference w:id=\"{shown}\"/></w:r><w:bookmarkEnd w:id=\"{id}\"/>"
                );
            }
        }
        self.paragraph().push(&out);
    }
}

pub(super) fn footnotes_xml(shared: &mut Shared<'_>) -> Story {
    let notes = shared.notes;
    let cited = shared.cited.clone();
    let mut place = Place::page(FULL_WIDTH);
    place.style = Some("FootnoteText");
    let mut flow = Flow::new(shared, place, true);
    flow.story.xml.push_str(SEPARATORS);
    for (index, number) in cited.into_iter().enumerate() {
        xml!(flow.story.xml, "<w:footnote w:id=\"{}\">", index + 1);
        let mark = format!(
            "<w:r>{RAISED}<w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>"
        );
        flow.lead_in(&mark);
        if let Some(note) = notes.get(number - 1) {
            flow.nodes(note);
        }
        flow.end_lead_in();
        flow.story.xml.push_str("</w:footnote>");
    }
    flow.finish()
}
