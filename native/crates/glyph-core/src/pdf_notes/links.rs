use std::collections::HashMap;

use lopdf::{Dictionary, Document, Object, ObjectId};

use super::{
    document::PdfDocument,
    values::{read_rect, read_text},
};

const MAX_NAME_NODES: usize = 100_000;

#[derive(Clone, Debug, PartialEq)]
pub enum PdfLinkTarget {
    Page { page: usize, top: Option<f32> },
    Address(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfLink {
    pub page: usize,
    pub rect: [f32; 4],
    pub target: PdfLinkTarget,
}

struct Places<'a> {
    document: &'a Document,
    pages: HashMap<ObjectId, usize>,
    names: HashMap<Vec<u8>, &'a Object>,
}

fn named(document: &Document) -> HashMap<Vec<u8>, &Object> {
    let mut names = HashMap::new();
    let Ok(catalog) = document.catalog() else {
        return names;
    };
    if let Ok(places) = catalog
        .get_deref(b"Dests", document)
        .and_then(Object::as_dict)
    {
        names.extend(places.iter().map(|(name, place)| (name.clone(), place)));
    }
    let tree = catalog
        .get_deref(b"Names", document)
        .and_then(Object::as_dict)
        .and_then(|names| names.get_deref(b"Dests", document))
        .and_then(Object::as_dict);
    let mut waiting: Vec<&Dictionary> = tree.into_iter().collect();
    let mut seen = 0;
    while let Some(node) = waiting.pop() {
        seen += 1;
        if seen > MAX_NAME_NODES {
            break;
        }
        if let Ok(pairs) = node
            .get_deref(b"Names", document)
            .and_then(Object::as_array)
        {
            names.extend(
                pairs
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .filter_map(|[name, place]| Some((name.as_str().ok()?.to_vec(), place))),
            );
        }
        if let Ok(kids) = node.get_deref(b"Kids", document).and_then(Object::as_array) {
            waiting.extend(
                kids.iter()
                    .filter_map(|kid| document.dereference(kid).ok()?.1.as_dict().ok()),
            );
        }
    }
    names
}

impl Places<'_> {
    fn page(&self, place: &Object) -> Option<PdfLinkTarget> {
        let place = self.document.dereference(place).ok()?.1;
        let place = match place.as_dict() {
            Ok(wrapped) => wrapped.get_deref(b"D", self.document).ok()?,
            Err(_) => place,
        };
        let place = match place {
            Object::Name(name) | Object::String(name, _) => {
                let found = self.document.dereference(self.names.get(name)?).ok()?.1;
                match found.as_dict() {
                    Ok(wrapped) => wrapped.get_deref(b"D", self.document).ok()?,
                    Err(_) => found,
                }
            }
            place => place,
        };
        let place = place.as_array().ok()?;
        let page = match place.first()? {
            Object::Reference(id) => *self.pages.get(id)?,
            page => usize::try_from(page.as_i64().ok()?).ok()?,
        };
        let at = match place.get(1).and_then(|kind| kind.as_name().ok()) {
            Some(b"XYZ") => 3,
            Some(b"FitH" | b"FitBH") => 2,
            _ => place.len(),
        };
        Some(PdfLinkTarget::Page {
            page,
            top: place.get(at).and_then(|top| top.as_float().ok()),
        })
    }

    fn target(&self, link: &Dictionary) -> Option<PdfLinkTarget> {
        if let Ok(place) = link.get(b"Dest") {
            return self.page(place);
        }
        let action = link.get_deref(b"A", self.document).ok()?.as_dict().ok()?;
        match action.get_deref(b"S", self.document).ok()?.as_name().ok()? {
            b"GoTo" => self.page(action.get(b"D").ok()?),
            b"URI" => {
                let address = read_text(action.get_deref(b"URI", self.document).ok()?)?;
                let url = url::Url::parse(address.trim()).ok()?;
                matches!(url.scheme(), "http" | "https" | "mailto")
                    .then(|| PdfLinkTarget::Address(url.into()))
            }
            _ => None,
        }
    }
}

pub(super) fn read_links(pdf: &PdfDocument) -> Vec<PdfLink> {
    let document = pdf.read();
    let places = Places {
        document,
        pages: pdf.pages.iter().copied().zip(0..).collect(),
        names: named(document),
    };
    (0..pdf.page_count())
        .flat_map(|page| {
            pdf.annotations(page)
                .into_iter()
                .map(move |link| (page, link))
        })
        .filter_map(|(page, link)| {
            let link = document.dereference(&link).ok()?.1.as_dict().ok()?.clone();
            let is_link = link
                .get(b"Subtype")
                .and_then(Object::as_name)
                .is_ok_and(|kind| kind == b"Link");
            Some(PdfLink {
                page,
                rect: read_rect(document, &link).filter(|_| is_link)?,
                target: places.target(&link)?,
            })
        })
        .collect()
}
