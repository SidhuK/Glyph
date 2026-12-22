use std::sync::LazyLock;

use markraft_core::{Fragment, Node, NodeTypeSpec, Schema, SchemaSpec, kind::DocTypes};

const LINE: &str = "line";

static SCHEMA: LazyLock<Schema> = LazyLock::new(|| {
    let spec = SchemaSpec::new()
        .node(NodeTypeSpec::new("doc", "line+"))
        .node(NodeTypeSpec::new(LINE, "text*").group("block").marks(""))
        .node(NodeTypeSpec::text("text"));
    Schema::new(spec).expect("the plain text schema is valid")
});

static TYPES: LazyLock<DocTypes> = LazyLock::new(|| DocTypes {
    paragraph: schema().node_id(LINE),
    ..DocTypes::none()
});

pub fn schema() -> &'static Schema {
    &SCHEMA
}

pub fn types() -> &'static DocTypes {
    &TYPES
}

#[cfg(test)]
pub fn document(text: &str) -> Node {
    let lines = split_lines(text);
    doc_of(lines.iter().map(|(line, _)| line_node(line)))
}

pub fn line_node(text: &str) -> Node {
    let content = (!text.is_empty()).then(|| schema().text(text));
    schema().node(LINE, content).expect("a line holds any text")
}

fn doc_of(lines: impl IntoIterator<Item = Node>) -> Node {
    schema().doc(lines).expect("a text has at least one line")
}

fn split_lines(text: &str) -> Vec<(&str, &'static str)> {
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('\n') {
        let (line, ending) = match rest[..at].strip_suffix('\r') {
            Some(line) => (line, "\r\n"),
            None => (&rest[..at], "\n"),
        };
        lines.push((line, ending));
        rest = &rest[at + 1..];
    }
    lines.push((rest, ""));
    lines
}

#[derive(Clone, Debug)]
pub struct RawTrack {
    doc: Node,
    endings: Vec<&'static str>,
    newline: &'static str,
}

impl RawTrack {
    pub fn new(text: &str) -> Self {
        let lines = split_lines(text);
        let endings: Vec<_> = lines.iter().map(|(_, ending)| *ending).collect();
        let newline = endings.first().filter(|ending| !ending.is_empty());
        Self {
            doc: doc_of(lines.iter().map(|(line, _)| line_node(line))),
            newline: newline.copied().unwrap_or("\n"),
            endings,
        }
    }

    pub fn document(&self) -> &Node {
        &self.doc
    }

    pub fn advance(&mut self, doc: &Node) {
        let (old, new) = (lines(&self.doc), lines(doc));
        let same = |(a, b): &(&Node, &Node)| a.ptr_eq(b) || a == b;
        let start = old.iter().zip(new).take_while(same).count();
        let room = old.len().min(new.len()) - start;
        let tail = old.iter().rev().zip(new.iter().rev());
        let end = tail.take(room).take_while(same).count();
        let removed = &self.endings[start..old.len() - end];
        let added: Vec<_> = (start..new.len() - end)
            .map(|line| {
                let kept = removed.get(line - start).copied();
                match kept.filter(|ending| !ending.is_empty()) {
                    Some(ending) => ending,
                    None if line + 1 == new.len() => "",
                    None => self.newline,
                }
            })
            .collect();
        self.endings.splice(start..old.len() - end, added);
        if let Some(before_last) = self.endings.len().checked_sub(2)
            && self.endings[before_last].is_empty()
        {
            self.endings[before_last] = self.newline;
        }
        if let Some(last) = self.endings.last_mut() {
            *last = "";
        }
        self.doc = doc.clone();
    }

    pub fn text(&self) -> String {
        let mut text = String::new();
        for (line, ending) in lines(&self.doc).iter().zip(&self.endings) {
            for run in line.children() {
                text.push_str(run.text().unwrap_or_default());
            }
            text.push_str(ending);
        }
        text
    }
}

fn lines(doc: &Node) -> &[Node] {
    let content: &Fragment = doc.content();
    content.as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(text: &str, change: impl Fn(&mut Vec<Node>)) -> String {
        let mut track = RawTrack::new(text);
        let mut nodes = lines(track.document()).to_vec();
        change(&mut nodes);
        track.advance(&doc_of(nodes));
        track.text()
    }

    #[test]
    fn untouched_text_is_the_same_bytes() {
        for text in [
            "",
            "a",
            "a\n",
            "a\r\nb\nc\r\n\r\n",
            "\n\n",
            "\ta \u{1F600}\n",
        ] {
            assert_eq!(RawTrack::new(text).text(), text);
            assert_eq!(edited(text, |_| {}), text);
        }
    }

    #[test]
    fn an_edit_keeps_the_endings_of_other_lines() {
        let text = "a\r\nb\nc\r\nd";
        let changed = edited(text, |lines| lines[1] = line_node("B"));
        assert_eq!(changed, "a\r\nB\nc\r\nd");
        let inserted = edited(text, |lines| lines.insert(2, line_node("new")));
        assert_eq!(inserted, "a\r\nb\nnew\r\nc\r\nd");
        let removed = edited(text, |lines| drop(lines.remove(1)));
        assert_eq!(removed, "a\r\nc\r\nd");
        let appended = edited(text, |lines| lines.push(line_node("e")));
        assert_eq!(appended, "a\r\nb\nc\r\nd\r\ne");
        let shortened = edited(text, |lines| drop(lines.pop()));
        assert_eq!(shortened, "a\r\nb\nc");
    }
}
