use markraft_core::{
    AttrValue,
    kind::DocTypes,
    projection::{Line, Projection, RunContent},
};

use super::{
    blocks::{BlockKind, kind_of},
    folds::Outline,
    html::HtmlBlock,
    inline::is_picture,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub kind: BlockKind,
    pub before: usize,
    pub index: usize,
}

pub type Path = Vec<Step>;

fn html_kind(block: &HtmlBlock) -> BlockKind {
    match block {
        HtmlBlock::Comment => BlockKind::Comment,
        HtmlBlock::Toc => BlockKind::Toc,
        HtmlBlock::DetailsOpen(_) => BlockKind::Summary,
        HtmlBlock::DetailsWhole(_) => BlockKind::WholeDetails,
        HtmlBlock::DetailsClose => BlockKind::DetailsEnd,
        HtmlBlock::Other => BlockKind::Html,
    }
}

fn is_formula(line: &Line, types: &DocTypes) -> bool {
    let Some(math) = types.math else {
        return false;
    };
    let mut runs = line.runs().iter().peekable();
    runs.peek().is_some()
        && runs.all(|run| {
            run.marks.iter().any(|mark| {
                let display = mark.attrs.get("display");
                mark.ty == math && display.and_then(AttrValue::as_bool) == Some(true)
            })
        })
}

pub fn embed_of(line: &Line, types: &DocTypes) -> Option<String> {
    let mut found = None;
    for run in line.runs() {
        match &run.content {
            RunContent::Atom(node) if Some(node.type_id()) == types.wiki_link => {
                let attrs = node.attrs();
                let embed = attrs.get("embed").and_then(AttrValue::as_bool) == Some(true);
                let target = attrs.get("target").and_then(AttrValue::as_str)?;
                if !embed || is_picture(target) || found.is_some() {
                    return None;
                }
                found = Some(target.to_owned());
            }
            RunContent::Text(text) if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    found
}

pub fn path_of(
    projection: &Projection,
    index: usize,
    types: &DocTypes,
    outline: &Outline,
) -> Option<Path> {
    let line = projection.line(index)?;
    let ancestors = line.ancestors();
    let mut path = Vec::with_capacity(ancestors.len() + 1);
    for (depth, ancestor) in ancestors.iter().enumerate() {
        path.push(Step {
            kind: kind_of(types, ancestor),
            before: line.ancestor_before(depth),
            index: if depth == 0 { 0 } else { ancestor.index },
        });
    }
    if let Some(own) = path.last_mut()
        && own.kind == BlockKind::Paragraph
        && is_formula(line, types)
    {
        own.kind = BlockKind::Math;
    }
    if let Some(own) = path.last_mut()
        && own.kind == BlockKind::Paragraph
        && embed_of(line, types).is_some()
    {
        own.kind = BlockKind::Embed;
    }
    if let (Some(own), Some(block)) = (path.last_mut(), outline.html.get(&index)) {
        own.kind = html_kind(block);
    }
    let mut inserted = 0;
    for disclosure in &outline.disclosures {
        if disclosure.line > index {
            break;
        }
        if disclosure.close < index {
            continue;
        }
        let Some(opening) = projection.line(disclosure.line) else {
            continue;
        };
        let depth = opening.ancestors().len() - 1 + inserted;
        path.insert(
            depth.min(path.len()),
            Step {
                kind: BlockKind::Details,
                before: opening.from() - 1,
                index: 0,
            },
        );
        inserted += 1;
    }
    Some(path)
}

pub fn shared_depth(a: &[Step], b: &[Step]) -> usize {
    a.iter()
        .zip(b)
        .take_while(|(a, b)| a.before == b.before && a.kind == b.kind)
        .count()
}
