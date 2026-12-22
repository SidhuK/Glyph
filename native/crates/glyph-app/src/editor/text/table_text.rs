use markraft_core::Node;

use super::markdown::schema;

fn atom_text(node: &Node) -> String {
    let attr = |name: &str| {
        node.attrs()
            .get(name)
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    };
    attr("alias")
        .or_else(|| attr("target"))
        .or_else(|| attr("alt"))
        .or_else(|| attr("src"))
        .or_else(|| attr("code").map(|code| format!(":{code}:")))
        .unwrap_or_else(|| "\n".to_owned())
}

fn visible(cell: &Node) -> String {
    let syntax = super::markdown::types().syntax;
    let mut lines: Vec<String> = Vec::new();
    cell.descendants(&mut |node, _, _, _| {
        if node.is_textblock(schema()) {
            lines.push(String::new());
            return true;
        }
        let marked = |line: &mut Vec<String>, text: &str| match line.last_mut() {
            Some(last) => last.push_str(text),
            None => line.push(text.to_owned()),
        };
        if let Some(text) = node.text() {
            if !node.marks().iter().any(|mark| Some(mark.ty) == syntax) {
                marked(&mut lines, text);
            }
        } else if node.child_count() == 0 {
            marked(&mut lines, &atom_text(node));
        }
        true
    });
    lines.join("\n")
}

fn delimited(table: &Node, delimiter: char, line_end: &str) -> String {
    let field = |cell: &Node| {
        let text = visible(cell);
        if text.contains([delimiter, '"', '\r', '\n']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    };
    let rows = table.content().as_slice().iter().map(|row| {
        let cells: Vec<String> = row.content().as_slice().iter().map(field).collect();
        cells.join(&delimiter.to_string())
    });
    rows.collect::<Vec<_>>().join(line_end)
}

pub fn table_csv(table: &Node) -> String {
    delimited(table, ',', "\r\n")
}

pub fn table_tsv(table: &Node) -> String {
    delimited(table, '\t', "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::text::markdown;

    #[test]
    fn cells_are_written_for_a_spreadsheet() {
        let doc = markdown::parse("| A | B |\n| - | - |\n| **1**, 2 | say \"hi\" |\n").unwrap();
        let table = doc.first_child().unwrap();
        assert_eq!(table_csv(table), "A,B\r\n\"1, 2\",\"say \"\"hi\"\"\"");
        assert_eq!(table_tsv(table), "A\tB\n1, 2\t\"say \"\"hi\"\"\"");
    }
}
