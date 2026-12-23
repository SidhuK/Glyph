mod blocks;
mod flow;
mod footnotes;
mod grid;
mod lists;
mod numbering;
mod paragraph;
mod parts;
mod pictures;
mod run;
mod tables;
mod zip;

use std::collections::HashMap;

use self::{
    flow::{Flow, Shared, FULL_WIDTH},
    footnotes::footnotes_xml,
    numbering::Numbering,
    paragraph::Place,
    parts::{Media, Package},
};
use super::{
    document::ExportDocument,
    picture::Pictures,
    tree::{Element, Name, Node},
};

const PAGE: &str = "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1800\" w:bottom=\"1440\" w:left=\"1800\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";

fn link_targets(nodes: &[Node], found: &mut HashMap<String, String>) {
    for node in nodes {
        if let Node::Element(element) = node {
            if let Some(id) = fragment(element) {
                let next = found.len() + 1;
                found
                    .entry(id.to_owned())
                    .or_insert_with(|| format!("_Glyph{next}"));
            }
            link_targets(&element.children, found);
        }
    }
}

fn fragment(element: &Element) -> Option<&str> {
    element.get(Name::Href)?.strip_prefix('#')
}

pub fn docx_bytes(document: &ExportDocument, pictures: &Pictures) -> Result<Vec<u8>, String> {
    let mut targets = HashMap::new();
    link_targets(&document.body, &mut targets);
    let mut shared = Shared {
        pictures,
        media: Media::default(),
        numbering: Numbering::default(),
        ids: 0,
        targets,
        notes: &document.footnotes,
        cited: Vec::new(),
    };
    let mut flow = Flow::new(&mut shared, Place::page(FULL_WIDTH), false);
    flow.nodes(&document.body);
    let mut body = flow.finish();
    let footnotes = footnotes_xml(&mut shared);
    body.xml = format!("<w:body>{}{PAGE}</w:body>", body.xml);
    let Shared {
        media, numbering, ..
    } = shared;
    Package {
        title: &document.title,
        body,
        footnotes,
        numbering: numbering.xml(),
        media,
    }
    .zip()
}
