use super::{super::xml::xml, paragraph::HANGING};

pub(super) const LEVELS: usize = 9;
pub(super) const BULLETS: usize = 1;
const LARGEST_START: usize = 32_767;
const MOST_LISTS: usize = 2_000;
const BULLET_LETTERS: [&str; 3] = ["\u{2022}", "\u{25e6}", "\u{25aa}"];

#[derive(Default)]
pub(super) struct Numbering {
    lists: Vec<(usize, usize)>,
}

fn abstract_list(id: usize, level_text: impl Fn(usize) -> String, format: &str) -> String {
    let mut out = format!(
        "<w:abstractNum w:abstractNumId=\"{id}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>"
    );
    for level in 0..LEVELS {
        let left = 720 + 360 * level;
        xml!(
            out,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
             <w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr>\
             <w:ind w:left=\"{left}\" w:hanging=\"{HANGING}\"/></w:pPr></w:lvl>",
            level_text(level)
        );
    }
    out.push_str("</w:abstractNum>");
    out
}

impl Numbering {
    pub fn start(&mut self, level: usize, start: usize) -> Option<usize> {
        if start > LARGEST_START || self.lists.len() >= MOST_LISTS {
            return None;
        }
        self.lists.push((level, start));
        Some(BULLETS + self.lists.len())
    }

    pub fn xml(&self) -> String {
        let bullet = |level: usize| BULLET_LETTERS[level % BULLET_LETTERS.len()].to_owned();
        let mut out = abstract_list(0, bullet, "bullet");
        out.push_str(&abstract_list(
            1,
            |level| format!("%{}.", level + 1),
            "decimal",
        ));
        xml!(
            out,
            "<w:num w:numId=\"{BULLETS}\"><w:abstractNumId w:val=\"0\"/></w:num>"
        );
        for (index, (level, start)) in self.lists.iter().enumerate() {
            let id = BULLETS + index + 1;
            xml!(
                out,
                "<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"1\"/>\
                 <w:lvlOverride w:ilvl=\"{level}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>"
            );
        }
        out
    }
}
