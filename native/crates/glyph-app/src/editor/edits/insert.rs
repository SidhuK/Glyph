use markraft_core::{
    AttrValue, Attrs, Change, EditorState, Fit, Fragment, Node, Schema, Selection, Slice, Token,
    TransactionSpec, commands::changes_spec,
};

use crate::editor::text::markdown;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caret {
    After,
    EndOf(usize),
    Select(usize),
}

pub struct Blocks {
    nodes: Vec<Node>,
    caret: Caret,
}

fn textblock_ranges(schema: &Schema, node: &Node, before: usize, found: &mut Vec<(usize, usize)>) {
    if schema.node_type(node.type_id()).is_textblock() {
        found.push((before + 1, before + 1 + node.content_size()));
        return;
    }
    let mut at = before + 1;
    for child in node.children() {
        textblock_ranges(schema, child, at, found);
        at += child.node_size();
    }
}

impl Blocks {
    pub fn new(nodes: Vec<Node>, caret: Caret) -> Self {
        Self { nodes, caret }
    }

    pub fn parse(text: &str, caret: Caret) -> Result<Self, String> {
        let doc = markdown::parse(text)?;
        Ok(Self::new(doc.children().cloned().collect(), caret))
    }

    pub fn code(language: &str, text: &str) -> Option<Self> {
        let schema = markdown::schema();
        let kind = markdown::types().code_block?;
        let attrs = schema
            .node_type(kind)
            .default_attrs()
            .with("language", AttrValue::from(language));
        let content = Fragment::from_node(schema.text(text));
        let node = schema
            .create(kind, attrs, markraft_core::MarkSet::empty(), content)
            .ok()?;
        Some(Self::new(vec![node], Caret::EndOf(0)))
    }

    pub fn raw(text: &str) -> Option<Self> {
        let content = Fragment::from_node(markdown::schema().text(text));
        let node = markdown::schema()
            .create(
                markdown::types().raw_block?,
                Attrs::empty(),
                markraft_core::MarkSet::empty(),
                content,
            )
            .ok()?;
        Some(Self::new(vec![node], Caret::After))
    }

    pub fn callout(kind: &str) -> Option<Self> {
        let types = markdown::types();
        let schema = markdown::schema();
        let quote = types.blockquote?;
        let attrs = schema
            .node_type(quote)
            .default_attrs()
            .with("callout", AttrValue::from(kind));
        let body = Fragment::from_node(paragraph("")?);
        let node = schema
            .create(quote, attrs, markraft_core::MarkSet::empty(), body)
            .ok()?;
        Some(Self::new(vec![node], Caret::EndOf(0)))
    }

    pub fn details(title: &str) -> Option<Self> {
        let raw = |text: &str| {
            let schema = markdown::schema();
            let content = Fragment::from_node(schema.text(text));
            schema
                .create(
                    markdown::types().raw_block?,
                    Attrs::empty(),
                    markraft_core::MarkSet::empty(),
                    content,
                )
                .ok()
        };
        let nodes = vec![
            raw(&format!("<details open>\n<summary>{title}</summary>"))?,
            paragraph("")?,
            raw("</details>")?,
        ];
        Some(Self::new(nodes, Caret::EndOf(1)))
    }

    pub fn divider() -> Option<Self> {
        let schema = markdown::schema();
        let kind = markdown::types().horizontal_rule?;
        let attrs = schema.node_type(kind).default_attrs().clone();
        let rule = schema
            .create(
                kind,
                attrs,
                markraft_core::MarkSet::empty(),
                Fragment::empty(),
            )
            .ok()?;
        Some(Self::new(vec![rule], Caret::After))
    }

    pub fn is_inline(&self) -> bool {
        let [only] = self.nodes.as_slice() else {
            return false;
        };
        Some(only.type_id()) == markdown::types().paragraph
    }

    fn size(&self) -> usize {
        self.nodes.iter().map(Node::node_size).sum()
    }

    fn selection(&self, at: usize) -> Option<Selection> {
        let mut found = Vec::new();
        let mut before = at;
        for node in &self.nodes {
            textblock_ranges(markdown::schema(), node, before, &mut found);
            before += node.node_size();
        }
        match self.caret {
            Caret::After => None,
            Caret::EndOf(index) => found.get(index).map(|(_, end)| Selection::cursor(*end)),
            Caret::Select(index) => found
                .get(index)
                .map(|(start, end)| Selection::text(*start, *end)),
        }
    }
}

pub fn paragraph(text: &str) -> Option<Node> {
    let schema = markdown::schema();
    let content = if text.is_empty() {
        Fragment::empty()
    } else {
        Fragment::from_node(schema.text(text))
    };
    schema
        .create(
            markdown::types().paragraph?,
            Attrs::empty(),
            markraft_core::MarkSet::empty(),
            content,
        )
        .ok()
}

pub fn insert_blocks(state: &EditorState, mut blocks: Blocks) -> Option<TransactionSpec> {
    let types = markdown::types();
    let doc = state.doc();
    let resolved = doc.resolve(state.selection().head(doc)).ok()?;
    let table = (1..=resolved.depth()).find(|d| Some(resolved.node(*d).type_id()) == types.table);
    let depth = table.unwrap_or(resolved.depth());
    if depth == 0 {
        return None;
    }
    let (block, offset) = (resolved.parent(), resolved.parent_offset());
    let plain = table.is_none() && Some(block.type_id()) == types.paragraph;
    let empty = plain && block.content_size() == 0;
    let (before, after) = (resolved.before(depth), resolved.after(depth));
    let at_end = table.is_some() || !plain || offset == block.content_size();
    let last = resolved.node(depth - 1).last_child().is_some_and(|last| {
        table.map_or(last.ptr_eq(block), |depth| {
            last.ptr_eq(resolved.node(depth))
        })
    });
    if blocks.caret == Caret::After && last && (empty || at_end) {
        blocks.nodes.push(paragraph("")?);
        blocks.caret = Caret::EndOf(blocks_before_last(&blocks.nodes));
    }
    let (change, at) = if empty {
        let slice = Slice::from_fragment(Fragment::from_nodes(blocks.nodes.clone()));
        (Change::replace(before, after, slice), before)
    } else {
        let mut tokens: Vec<Token> = blocks.nodes.iter().cloned().map(Token::Node).collect();
        let at = if at_end {
            after
        } else if offset == 0 {
            before
        } else {
            let markup = block.markup().clone();
            tokens.insert(0, Token::Close(markup.clone()));
            tokens.push(Token::Open(markup));
            resolved.pos()
        };
        let split = at == resolved.pos() && !at_end && offset != 0;
        let change = Change::insert(at, Slice::from_tokens(&tokens)).with_fit(Fit::Auto);
        (change, at + usize::from(split))
    };
    let selection = blocks
        .selection(at)
        .unwrap_or_else(|| Selection::cursor(at + blocks.size() + 1));
    let spec = changes_spec(state, vec![change], "insert")?;
    Some(spec.selection(selection).scroll_into_view())
}

fn blocks_before_last(nodes: &[Node]) -> usize {
    let mut found = Vec::new();
    let mut before = 0;
    for node in nodes {
        textblock_ranges(markdown::schema(), node, before, &mut found);
        before += node.node_size();
    }
    found.len().saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::edits::testing::{after, state, written};

    fn inserted(text: &str, blocks: Blocks) -> String {
        let state = state(text);
        written(&after(&state, insert_blocks(&state, blocks)))
    }

    #[test]
    fn blocks_go_after_the_line_or_split_it() {
        assert_eq!(
            inserted("one@", Blocks::callout("tip").unwrap()),
            "one\n\n> [!tip]\n> @"
        );
        assert_eq!(
            inserted("on@e", Blocks::code("mermaid", "a").unwrap()),
            "on\n\n```mermaid\na@\n```\n\ne"
        );
        assert_eq!(
            inserted("one\n\n- @x", Blocks::divider().unwrap()),
            "one\n\n- ***\n  @x"
        );
    }

    #[test]
    fn a_divider_at_the_end_leaves_a_line_to_type_on() {
        assert_eq!(
            inserted("one@", Blocks::divider().unwrap()),
            "one\n\n---\n\n@"
        );
    }

    #[test]
    fn a_details_block_takes_the_caret_inside() {
        assert_eq!(
            inserted("a@", Blocks::details("Title").unwrap()),
            "a\n\n<details open>\n<summary>Title</summary>\n\n@\n\n</details>"
        );
    }
}
