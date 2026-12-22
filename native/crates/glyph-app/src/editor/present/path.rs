use markraft_core::{kind::DocTypes, projection::Projection};

use super::{
    blocks::{BlockKind, kind_of},
    folds::Outline,
    html::HtmlBlock,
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
            index: ancestor.index,
        });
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
