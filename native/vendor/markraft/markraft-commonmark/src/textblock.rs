//! A textblock's inline content as the source it is.
//!
//! In this document kind a paragraph's, a heading's or a table cell's text is
//! its Markdown inline source, and every style mark on it is what
//! [`derive`](crate::derive::derive()) reads from that text. This module is where
//! the two meet: it lays a textblock's content out as the text `derive` reads —
//! each character, one U+FFFC per atom, one `\n` per line break — and builds
//! content back from such a text with the marks derived for it.
//!
//! The parser, the HTML importer and the canonicalising correction all go
//! through here, so a freshly read block and a freshly corrected one are built
//! by the same function and cannot disagree.

use markraft_core::kind::{SYNTAX_DISPLAY_ATTR, SYNTAX_SPAN_ATTR};
use markraft_core::projection::OBJECT_REPLACEMENT;
use markraft_core::{
    AttrValue, Attrs, Fragment, Mark, MarkSet, MarkTypeId, Node, NodeTypeId, Schema, attrs,
};

use crate::derive::{AtomSpan, BlockKind, DeriveContext, Derived, Style, derive, guard};
use crate::guard::item_lead_insertion;
use crate::schema as md;

/// The kind of inline source a textblock of type `ty` holds, or `None` for a
/// block whose text is not inline Markdown — a code block, a raw block.
pub(crate) fn block_kind(schema: &Schema, ty: NodeTypeId) -> Option<BlockKind> {
    match schema.node_type(ty).name() {
        md::PARAGRAPH => Some(BlockKind::Paragraph),
        md::HEADING => Some(BlockKind::Heading),
        md::TABLE_CELL => Some(BlockKind::TableCell),
        _ => None,
    }
}

/// The list marker the textblock whose content starts at `content_start` is
/// written after, when it is the first block of a list item — as the writer
/// spells it where that matters to how a line reads: the bullet character, an
/// ordered marker's delimiter, a task item's check box.
pub(crate) fn item_marker(schema: &Schema, doc: &Node, content_start: usize) -> Option<String> {
    let resolved = doc.resolve(content_start).ok()?;
    let depth = resolved.depth();
    if depth < 3 || resolved.index(depth - 1) != 0 {
        return None;
    }
    let item = resolved.node(depth - 1);
    let list = resolved.node(depth - 2);
    let attr = |name: &str, default: &str| -> String {
        list.attrs()
            .get(name)
            .and_then(|value| value.as_str())
            .unwrap_or(default)
            .to_owned()
    };
    let marker = match schema.node_type(list.type_id()).name() {
        md::BULLET_LIST => format!("{} ", attr("bullet_char", "-")),
        md::ORDERED_LIST => format!("1{} ", attr("delimiter", ".")),
        _ => return None,
    };
    Some(match schema.node_type(item.type_id()).name() {
        md::TASK_ITEM => {
            format!("{marker}[{}] ", task_symbol(item))
        }
        _ => marker,
    })
}

/// The character in a task item's box: a space, an `x`, or whatever other
/// status the source holds.
pub(crate) fn task_symbol(item: &Node) -> String {
    let status = item
        .attrs()
        .get(md::TASK_STATUS_ATTR)
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if !status.is_empty() {
        return status.to_owned();
    }
    let checked = item
        .attrs()
        .get("checked")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    if checked { "x" } else { " " }.to_owned()
}

/// One position of a textblock's content.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    /// A character of the source.
    Char(char),
    /// An inline atom, without marks.
    Atom(Node),
    /// A line ending.
    Break,
}

/// A textblock's content, one [`Item`] per document position.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Items(pub(crate) Vec<Item>);

impl Items {
    /// The items of source text that holds no atom: `\n` is a line break.
    pub(crate) fn from_source(text: &str) -> Items {
        Items(
            text.chars()
                .map(|c| {
                    if c == '\n' {
                        Item::Break
                    } else {
                        Item::Char(c)
                    }
                })
                .collect(),
        )
    }

    /// The items of a textblock's children.
    pub(crate) fn from_nodes<'a>(
        schema: &Schema,
        nodes: impl IntoIterator<Item = &'a Node>,
    ) -> Items {
        let mut out = Vec::new();
        for node in nodes {
            push_node(schema, node, &mut out);
        }
        Items(out)
    }

    /// The text [`derive`](fn@derive) reads: an atom is U+FFFC and a break is `\n`.
    pub(crate) fn text(&self) -> String {
        self.0
            .iter()
            .map(|item| match item {
                Item::Char(c) => *c,
                Item::Atom(_) => OBJECT_REPLACEMENT,
                Item::Break => '\n',
            })
            .collect()
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Replace every run of text a reader takes for an atom with that atom,
    /// until none is left. Answers whether anything changed.
    pub(crate) fn atomize(
        &mut self,
        schema: &Schema,
        kind: BlockKind,
        ctx: &DeriveContext,
    ) -> bool {
        let mut changed = false;
        // Each round removes at least one character, and folding atoms can
        // reveal another only rarely; the bound only guards against a reader
        // that keeps reporting what cannot be built.
        for _ in 0..8 {
            let derived = derive(kind, &self.text(), ctx);
            let atoms = atom_nodes(schema, &derived.atoms);
            if atoms.is_empty() {
                break;
            }
            for (range, node) in atoms.into_iter().rev() {
                self.0.splice(range, [Item::Atom(node)]);
            }
            changed = true;
        }
        changed
    }

    /// Insert the backslashes [`guard`] asks for.
    pub(crate) fn guard(&mut self, schema: &Schema, kind: BlockKind) {
        for at in self.guard_insertions(schema, kind, None).into_iter().rev() {
            self.0.insert(at, Item::Char('\\'));
        }
    }

    /// The item indexes [`guard`] puts a backslash before.
    ///
    /// The guard reads the text as the file will hold it, each atom spelled
    /// out: what a line opens can hang on an atom's spelling — `[a]: <b>(c)`
    /// is no link reference definition, but with its tag as one placeholder
    /// character it would be. A backslash the guard would put inside an atom's
    /// spelling cannot go there, and is left out.
    ///
    /// `item_marker` is the list marker the block is written after when it is
    /// the first paragraph of a list item, which some text reads differently
    /// after: see [`item_lead_insertion`].
    pub(crate) fn guard_insertions(
        &self,
        schema: &Schema,
        kind: BlockKind,
        item_marker: Option<&str>,
    ) -> Vec<usize> {
        let mut spelled = String::new();
        let mut owner: Vec<Option<usize>> = Vec::new();
        for (index, item) in self.0.iter().enumerate() {
            match item {
                Item::Char(c) => {
                    spelled.push(*c);
                    owner.push(Some(index));
                }
                Item::Break => {
                    spelled.push('\n');
                    owner.push(Some(index));
                }
                Item::Atom(node) => {
                    for c in atom_spelling(schema, node).chars() {
                        spelled.push(c);
                        owner.push(None);
                    }
                }
            }
        }
        owner.push(Some(self.len()));
        let guarded = guard(kind, &spelled);
        let mut insertions = guarded.insertions.clone();
        if let Some(marker) = item_marker.filter(|_| kind == BlockKind::Paragraph)
            && let Some(at) = item_lead_insertion(marker, &guarded.text)
        {
            let at = guarded.to_original(at);
            if let Err(index) = insertions.binary_search(&at) {
                insertions.insert(index, at);
            }
        }
        insertions
            .into_iter()
            .filter_map(|at| owner.get(at).copied().flatten())
            .collect()
    }

    /// The content these items make, with the marks derived for them. Adjacent
    /// characters with equal marks are one text leaf.
    pub(crate) fn nodes(&self, schema: &Schema, derived: &Derived) -> Vec<Node> {
        let marks = derived_marks(schema, derived, self.len());
        let line_break = schema.node_id(md::LINE_BREAK);
        let mut out: Vec<Node> = Vec::new();
        let mut run = String::new();
        let mut run_marks = MarkSet::empty();
        let flush = |run: &mut String, marks: &MarkSet, out: &mut Vec<Node>| {
            if !run.is_empty() {
                out.push(schema.text_marked(run, marks.clone()));
                run.clear();
            }
        };
        for (item, set) in self.0.iter().zip(marks) {
            match item {
                Item::Char(c) => {
                    if set != run_marks {
                        flush(&mut run, &run_marks, &mut out);
                        run_marks = set;
                    }
                    run.push(*c);
                }
                Item::Atom(node) => {
                    flush(&mut run, &run_marks, &mut out);
                    out.push(node.mark(set));
                }
                Item::Break => {
                    flush(&mut run, &run_marks, &mut out);
                    if let Some(ty) = line_break
                        && let Ok(node) = schema.create(ty, Attrs::empty(), set, Fragment::empty())
                    {
                        out.push(node);
                    }
                }
            }
        }
        flush(&mut run, &run_marks, &mut out);
        out
    }
}

fn push_node(schema: &Schema, node: &Node, out: &mut Vec<Item>) {
    if let Some(text) = node.text() {
        out.extend(text.chars().map(Item::Char));
    } else if schema.node_id(md::LINE_BREAK) == Some(node.type_id()) {
        out.push(Item::Break);
    } else if node.is_container() && !schema.node_type(node.type_id()).is_atom() {
        for child in node.children() {
            push_node(schema, child, out);
        }
    } else {
        out.push(Item::Atom(node.mark(MarkSet::empty())));
    }
}

/// How an atom is written in a file: the spelling a reader takes for it.
pub(crate) fn atom_spelling(schema: &Schema, node: &Node) -> String {
    let attr = |name: &str| {
        node.attrs()
            .get(name)
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string()
    };
    match schema.node_type(node.type_id()).name() {
        md::IMAGE => image_spelling(node.attrs()),
        md::WIKI_LINK => crate::wiki::WikiLink {
            target: attr("target"),
            alias: attr("alias"),
            embed: node
                .attrs()
                .get("embed")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
        }
        .source(),
        md::RAW_INLINE => attr("source"),
        md::EMOJI => crate::shortcode::spelling(&attr("code")),
        _ => OBJECT_REPLACEMENT.to_string(),
    }
}

/// How an image atom is written: the `<img>` tag it was read from, or else a
/// Markdown image.
pub(crate) fn image_spelling(attrs: &Attrs) -> String {
    let attr = |name: &str| {
        attrs
            .get(name)
            .and_then(|value| value.as_str())
            .unwrap_or_default()
    };
    if !attr("source").is_empty() {
        return attr("source").to_string();
    }
    format!(
        "![{}]({}{})",
        crate::escape::escape_label(attr("alt")),
        crate::escape::link_destination(attr("src")),
        crate::escape::link_title(attr("title")),
    )
}

/// The atom nodes the reported spans stand for, with the item ranges they
/// replace, in order and disjoint: a span overlapping an earlier one is left
/// for the next round. A span whose type the schema lacks, or whose
/// attributes it rejects, stays text.
fn atom_nodes(schema: &Schema, atoms: &[AtomSpan]) -> Vec<(std::ops::Range<usize>, Node)> {
    let mut folded_to = 0;
    atoms
        .iter()
        .filter(|atom| {
            let disjoint = atom.range.start >= folded_to;
            if disjoint {
                folded_to = atom.range.end;
            }
            disjoint
        })
        .filter_map(|atom| {
            let ty = schema.node_id(atom.node_type)?;
            let node = schema
                .create(ty, atom.attrs.clone(), MarkSet::empty(), Fragment::empty())
                .ok()?;
            Some((atom.range.clone(), node))
        })
        .collect()
}

/// The content a textblock of `kind` holding `source` is: its atoms folded,
/// its guard backslashes in place and its marks derived.
///
/// `source` is inline Markdown with `\n` line endings and no atoms; this is
/// what the parser reads a block into and what imported content is spelled
/// back through.
pub(crate) fn build(schema: &Schema, kind: BlockKind, source: &str) -> Vec<Node> {
    let ctx = DeriveContext::new();
    let mut items = Items::from_source(source);
    items.atomize(schema, kind, &ctx);
    items.guard(schema, kind);
    let derived = derive(kind, &items.text(), &ctx);
    items.nodes(schema, &derived)
}

/// The mark types this kind derives from the text. Every other mark type is
/// left as it is found.
pub(crate) fn derived_mark_types(schema: &Schema) -> Vec<MarkTypeId> {
    crate::styles::STYLES
        .iter()
        .map(|spec| spec.mark)
        .chain([
            md::LINK,
            md::TEXT_COLOR,
            md::FOOTNOTE_REFERENCE,
            md::CODE,
            md::MATH,
            md::SYNTAX,
        ])
        .filter_map(|name| schema.mark_id(name))
        .collect()
}

/// The mark a style is.
pub(crate) fn style_mark(schema: &Schema, style: &Style) -> Option<Mark> {
    let ty = schema.mark_id(style.mark_name())?;
    let given = match style {
        Style::Link { href, title } => attrs! {"href" => href.clone(), "title" => title.clone()},
        Style::Math { display } => attrs! {md::MATH_DISPLAY_ATTR => AttrValue::Bool(*display)},
        Style::FootnoteReference { label } => attrs! {md::FOOTNOTE_LABEL_ATTR => label.clone()},
        Style::TextColor { color } | Style::ColoredHighlight { color } => {
            attrs! {md::COLOR_ATTR => color.clone()}
        }
        _ => Attrs::empty(),
    };
    let attrs = schema.build_mark_attrs(ty, &given).ok()?;
    Some(Mark::with_attrs(ty, attrs))
}

/// The `syntax` mark on a concealed run: its span id and what it displays.
pub(crate) fn syntax_mark(schema: &Schema, span: u32, display: &str) -> Option<Mark> {
    let ty = schema.mark_id(md::SYNTAX)?;
    let given = attrs! {
        SYNTAX_SPAN_ATTR => AttrValue::Int(i64::from(span)),
        SYNTAX_DISPLAY_ATTR => display.to_string(),
    };
    let attrs = schema.build_mark_attrs(ty, &given).ok()?;
    Some(Mark::with_attrs(ty, attrs))
}

/// The derived marks over each of `len` positions.
///
/// Every position between two neighbouring range ends lies inside the same
/// ranges, so the set is worked out once per such stretch and shared by its
/// positions. Within a stretch the marks are added in the order they are
/// derived — styles, then conceals — which is what decides between marks that
/// exclude each other.
pub(crate) fn derived_marks(schema: &Schema, derived: &Derived, len: usize) -> Vec<MarkSet> {
    let styles = derived
        .styles
        .iter()
        .filter_map(|span| style_mark(schema, &span.style).map(|mark| (span.range.clone(), mark)));
    let conceals = derived.conceals.iter().filter_map(|conceal| {
        syntax_mark(schema, conceal.span, &conceal.display)
            .map(|mark| (conceal.range.clone(), mark))
    });
    let marks: Vec<(usize, usize, Mark)> = styles
        .chain(conceals)
        .map(|(range, mark)| (range.start.min(len), range.end.min(len), mark))
        .filter(|(start, end, _)| start < end)
        .collect();
    // Where each mark starts and stops applying, in position order.
    let mut edges: Vec<(usize, usize)> = marks
        .iter()
        .enumerate()
        .flat_map(|(index, (start, end, _))| [(*start, index), (*end, index)])
        .collect();
    edges.sort_unstable();
    let mut active = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(len);
    let mut edges = edges.into_iter().peekable();
    while out.len() < len {
        let at = out.len();
        while let Some(&(position, index)) = edges.peek()
            && position == at
        {
            if !active.remove(&index) {
                active.insert(index);
            }
            edges.next();
        }
        let stop = edges.peek().map_or(len, |&(position, _)| position.min(len));
        let set = active.iter().fold(MarkSet::empty(), |set, &index| {
            set.add(schema, marks[index].2.clone())
        });
        out.resize(stop, set);
    }
    out
}

/// The text of every raw block in `doc` that could hold link reference
/// definitions, in document order: the ones that start with `[`.
///
/// Cheap to compare, so a caller can tell whether a transaction changed the
/// definitions before it pays for [`document_context`].
pub(crate) fn definition_candidates(schema: &Schema, doc: &Node) -> Vec<String> {
    candidates_among(schema, doc.children())
}

/// Whether `new` holds other [`definition_candidates`] than `old`, read only
/// in the blocks an edit did not hand over as they were.
pub(crate) fn definitions_changed(schema: &Schema, old: &Node, new: &Node) -> bool {
    let old: Vec<Node> = old.children().cloned().collect();
    let new: Vec<Node> = new.children().cloned().collect();
    let kept = markraft_core::ends::KeptEnds::by_identity(&old, &new);
    candidates_among(schema, old[kept.old_middle()].iter())
        != candidates_among(schema, new[kept.new_middle()].iter())
}

fn candidates_among<'a>(schema: &Schema, blocks: impl Iterator<Item = &'a Node>) -> Vec<String> {
    let Some(raw) = schema.node_id(md::RAW_BLOCK) else {
        return Vec::new();
    };
    let footnote = schema.node_id(md::FOOTNOTE_DEFINITION);
    let mut out = Vec::new();
    let mut read = |node: &Node| {
        // A footnote's label is all a reference needs of it, so it stands in
        // as a definition whose content is a placeholder.
        if Some(node.type_id()) == footnote {
            let label = node
                .attrs()
                .get(md::FOOTNOTE_LABEL_ATTR)
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            out.push(format!("[^{label}]: x"));
        }
        if node.type_id() == raw {
            let text: String = node.children().filter_map(|leaf| leaf.text()).collect();
            if text.trim_start().starts_with('[') {
                out.push(text);
            }
            return false;
        }
        // Nothing inside a textblock is a block.
        !node.is_textblock(schema)
    };
    for block in blocks {
        if read(block) {
            block.descendants(&mut |node, _, _, _| read(node));
        }
    }
    out
}

/// What the textblocks of a document holding `candidates` — see
/// [`definition_candidates`] — are read against: the link reference
/// definitions among them, so `[a][ref]` resolves as it does in the file.
///
/// A definition may stand anywhere in a document and still apply to all of
/// it; the first of two with one label wins, which the order keeps.
pub(crate) fn definitions_context(candidates: &[String]) -> DeriveContext {
    let definitions: Vec<&str> = candidates
        .iter()
        .map(String::as_str)
        .filter(|text| reads_as_definitions(text))
        .collect();
    DeriveContext::new().with_definitions(definitions.join("\n\n"))
}

/// The context `doc`'s textblocks are read against.
pub(crate) fn document_context(schema: &Schema, doc: &Node) -> DeriveContext {
    definitions_context(&definition_candidates(schema, doc))
}

/// Whether `block` is a raw block holding nothing but link reference
/// definitions: source that tells links where they go, which a reader never
/// sees as text.
pub fn holds_definitions(schema: &Schema, block: &Node) -> bool {
    schema.node_id(md::RAW_BLOCK) == Some(block.type_id()) && {
        let text: String = block.children().filter_map(|leaf| leaf.text()).collect();
        reads_as_definitions(&text)
    }
}

/// Whether `text` reads as nothing but link reference definitions.
///
/// comrak does not read a definition whose destination is `<>` when nothing
/// follows it, so the text is given the line ending it had in the file. It
/// also drops a footnote definition nothing refers to, which is not a link
/// reference definition, so footnotes are off for the question.
pub(crate) fn reads_as_definitions(text: &str) -> bool {
    let arena = comrak::Arena::new();
    let mut options = crate::commonmark_options();
    options.extension.footnotes = false;
    !text.trim().is_empty()
        && comrak::parse_document(&arena, &format!("{text}\n"), &options)
            .first_child()
            .is_none()
}

/// `doc` with every textblock's marks derived against the document's own
/// definitions, which [`build`] could not know while the document was being
/// read.
pub(crate) fn resolve_references(schema: &Schema, doc: &Node) -> Node {
    resolve_references_from(schema, doc, doc)
}

/// `part`, a stretch of a document read on its own, with every textblock's
/// marks derived against the definitions `whole` holds, as they would be had
/// the whole document been read.
pub(crate) fn resolve_references_from(schema: &Schema, part: &Node, whole: &Node) -> Node {
    if !holds_bracket(part) {
        return part.clone();
    }
    let ctx = document_context(schema, whole);
    if ctx.definitions().is_empty() {
        return part.clone();
    }
    rederive(schema, part, &ctx)
}

/// Whether any text of `part` could name a definition: without a `]` there is
/// no reference for [`rederive`] to resolve.
fn holds_bracket(part: &Node) -> bool {
    let mut found = false;
    part.descendants(&mut |node, _, _, _| {
        found = found || node.text().is_some_and(|text| text.contains(']'));
        !found
    });
    found
}

fn rederive(schema: &Schema, node: &Node, ctx: &DeriveContext) -> Node {
    if let Some(kind) = block_kind(schema, node.type_id()) {
        let items = Items::from_nodes(schema, node.children());
        let text = items.text();
        if !text.contains(']') {
            return node.clone();
        }
        let derived = derive(kind, &text, ctx);
        return node.copy(Fragment::from_nodes(items.nodes(schema, &derived)));
    }
    if node.is_leaf() || node.is_textblock(schema) {
        return node.clone();
    }
    let children: Vec<Node> = node
        .children()
        .map(|child| rederive(schema, child, ctx))
        .collect();
    node.copy(Fragment::from_nodes(children))
}

/// Whether `block` is a textblock whose first line reads as a callout marker.
pub(crate) fn looks_like_callout(schema: &Schema, block: &Node) -> bool {
    if block_kind(schema, block.type_id()) != Some(BlockKind::Paragraph) {
        return false;
    }
    let text = Items::from_nodes(schema, block.children()).text();
    let first = text.split('\n').next().unwrap_or_default();
    crate::callout::read_callout(first).is_some()
}

/// `block` with a backslash before a first line that would read as a callout
/// marker, rebuilt with its marks derived.
///
/// Only a quote's first line can be one, so this is what keeps an ordinary
/// quote ordinary — the quote's own guard, as [`guard`] is a block's.
pub(crate) fn escape_callout_lookalike(schema: &Schema, block: &Node) -> Node {
    if !looks_like_callout(schema, block) {
        return block.clone();
    }
    let mut items = Items::from_nodes(schema, block.children());
    items.0.insert(0, Item::Char('\\'));
    let derived = derive(BlockKind::Paragraph, &items.text(), &DeriveContext::new());
    block.copy(Fragment::from_nodes(items.nodes(schema, &derived)))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    /// Mark every position on its own, adding each range's mark in turn: the
    /// plainest reading of what `derived_marks` has to produce.
    fn per_position(schema: &Schema, derived: &Derived, len: usize) -> Vec<MarkSet> {
        let mut out = vec![MarkSet::empty(); len];
        let styles = derived
            .styles
            .iter()
            .filter_map(|span| Some((span.range.clone(), style_mark(schema, &span.style)?)));
        let conceals = derived.conceals.iter().filter_map(|conceal| {
            Some((
                conceal.range.clone(),
                syntax_mark(schema, conceal.span, &conceal.display)?,
            ))
        });
        for (range, mark) in styles.chain(conceals) {
            for set in &mut out[range.start.min(len)..range.end.min(len)] {
                *set = set.add(schema, mark.clone());
            }
        }
        out
    }

    #[test]
    fn derived_marks_match_marking_each_position_on_its_own() {
        let schema = md::commonmark_schema();
        let sources = [
            "",
            "plain",
            "**bold** and *em* and `code`",
            "***both*** __under__ ~~gone~~ ==lit==",
            "[a **link**](https://example.com \"t\") and ![img](a.png)",
            "\\*escaped\\* &amp; &copy; <u>under</u> $x^2$",
            "**unclosed *nested `code` here",
            "a  \nhard break\\\nand soft\nline",
            "**`code` in bold** [^note] ~sub~ ^sup^",
        ];
        for source in sources {
            for kind in [
                BlockKind::Paragraph,
                BlockKind::Heading,
                BlockKind::TableCell,
            ] {
                let len = source.chars().count();
                let derived = derive(kind, source, &DeriveContext::new());
                assert_eq!(
                    derived_marks(&schema, &derived, len),
                    per_position(&schema, &derived, len),
                    "{kind:?} {source:?}"
                );
            }
        }
    }
}
