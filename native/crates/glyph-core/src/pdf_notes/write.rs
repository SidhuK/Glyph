use chrono::Utc;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, StringFormat};

use super::{
    appearance::{default_look, drawn, helvetica},
    document::{PageFrame, PdfDocument},
    values::{name, number, numbers, text},
    NoteChange, NoteShape, PdfNote, PdfRef, Quad,
};

const PRINTED: i64 = 4;
const COMMENT_WIDTH: f32 = 180.;
const COMMENT_HEIGHT: f32 = 100.;

struct Revision<'a> {
    before: &'a Document,
    after: Document,
    font: Option<ObjectId>,
}

fn missing(dictionary: &mut Dictionary, key: &str, value: impl Into<Object>) {
    if !dictionary.has(key.as_bytes()) {
        dictionary.set(key, value.into());
    }
}

fn flat(quads: &[Quad]) -> Object {
    numbers(quads.iter().flatten().copied())
}

impl Revision<'_> {
    fn font(&mut self) -> ObjectId {
        if let Some(font) = self.font {
            return font;
        }
        let font = self.after.add_object(helvetica());
        self.font = Some(font);
        font
    }

    fn describe(&self, note: &PdfNote, rect: [f32; 4]) -> Result<Dictionary, String> {
        let kept = match note.source {
            Some(source) => self
                .before
                .get_dictionary(source)
                .map_err(|error| error.to_string())?
                .clone(),
            None => Dictionary::new(),
        };
        let mut annotation = kept;
        let stamp = Object::String(
            Utc::now().format("D:%Y%m%d%H%M%S").to_string().into_bytes(),
            StringFormat::Literal,
        );
        missing(&mut annotation, "Type", name("Annot"));
        annotation.set(
            if note.source.is_some() {
                "M"
            } else {
                "CreationDate"
            },
            stamp,
        );
        annotation.set("Rect", numbers(rect));
        missing(&mut annotation, "F", PRINTED);
        missing(&mut annotation, "Border", vec![Object::Integer(0); 3]);
        annotation.set("Rotate", note.rotation);
        match &note.shape {
            NoteShape::Highlight(quads) => {
                missing(&mut annotation, "Subtype", name("Highlight"));
                annotation.set("QuadPoints", flat(quads));
            }
            NoteShape::Stroke { points, thickness } => {
                missing(&mut annotation, "Subtype", name("Ink"));
                let points = numbers(points.iter().flatten().copied());
                annotation.set("InkList", vec![points]);
                annotation.set("IT", name("InkHighlight"));
                annotation.set("BS", dictionary! { "W" => number(*thickness) });
            }
            NoteShape::Text { text: words, size } => {
                missing(&mut annotation, "Subtype", name("FreeText"));
                annotation.remove(b"RC");
                annotation.set("DA", default_look(note, *size));
                annotation.set("Contents", text(words));
                return Ok(annotation);
            }
        }
        annotation.set("C", numbers(note.color));
        missing(&mut annotation, "CA", 1);
        Ok(annotation)
    }

    fn put(
        &mut self,
        note: &PdfNote,
        frame: PageFrame,
        listed: &mut Vec<Object>,
    ) -> Result<(), String> {
        let (rect, look) = drawn(note, frame.size, || self.font());
        let mut annotation = self.describe(note, rect)?;
        match look {
            Some(look) => {
                let look = self.after.add_object(look);
                annotation.set("AP", dictionary! { "N" => look });
            }
            None => {
                annotation.remove(b"AP");
            }
        }
        let id = match note.source {
            Some(source) => source,
            None => self.after.new_object_id(),
        };
        if !listed.contains(&Object::Reference(id)) {
            listed.push(Object::Reference(id));
        }
        if !matches!(note.shape, NoteShape::Text { .. }) {
            self.comment(note, (id, rect), frame, &mut annotation, listed)?;
        }
        self.after.objects.insert(id, annotation.into());
        Ok(())
    }

    fn comment(
        &mut self,
        note: &PdfNote,
        (id, rect): (ObjectId, [f32; 4]),
        frame: PageFrame,
        annotation: &mut Dictionary,
        listed: &mut Vec<Object>,
    ) -> Result<(), String> {
        let popup = annotation.get(b"Popup").and_then(Object::as_reference).ok();
        if note.comment.is_empty() {
            for key in [&b"Popup"[..], b"Contents", b"RC"] {
                annotation.remove(key);
            }
            listed.retain(|entry| popup.is_none_or(|popup| *entry != Object::Reference(popup)));
            return Ok(());
        }
        let was = annotation.get_deref(b"Contents", self.before).ok();
        if was.and_then(super::values::read_text).as_deref() != Some(&note.comment) {
            annotation.remove(b"RC");
            annotation.set("Contents", text(&note.comment));
        }
        if popup.is_some_and(|popup| self.before.get_dictionary(popup).is_ok()) {
            return Ok(());
        }
        let left = frame.origin[0] + frame.size[0] + 1.;
        let popup = self.after.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Popup",
            "Open" => false,
            "Rect" => numbers([left, rect[3] - COMMENT_HEIGHT, left + COMMENT_WIDTH, rect[3]]),
            "Parent" => id,
        });
        annotation.set("Popup", popup);
        listed.push(Object::Reference(popup));
        Ok(())
    }

    fn remove(&self, source: PdfRef, listed: &mut Vec<Object>) {
        let popup = self
            .before
            .get_dictionary(source)
            .and_then(|annotation| annotation.get(b"Popup"))
            .and_then(Object::as_reference)
            .ok();
        listed.retain(|entry| {
            let entry = entry.as_reference().ok();
            entry.is_none() || (entry != Some(source) && entry != popup)
        });
    }
}

fn page_of(change: &NoteChange) -> usize {
    match change {
        NoteChange::Put(note) => note.page,
        NoteChange::Remove { page, .. } => *page,
    }
}

pub(super) fn write(pdf: &mut PdfDocument, changes: &[NoteChange]) -> Result<Vec<u8>, String> {
    if changes.is_empty() {
        return Ok(pdf.revision.get_prev_documents_bytes().to_vec());
    }
    let mut touched: Vec<usize> = changes.iter().map(page_of).collect();
    touched.sort_unstable();
    touched.dedup();
    let mut after = Document::new_from_prev(pdf.read());
    after.trailer.remove(b"XRefStm");
    let mut revision = Revision {
        before: pdf.read(),
        after,
        font: None,
    };
    for page in touched {
        let missing_page = || format!("page {} is missing", page + 1);
        let mut dictionary = pdf.page(page).ok_or_else(missing_page)?.clone();
        let frame = pdf.frame(page).ok_or_else(missing_page)?;
        let mut listed = pdf.annotations(page);
        for change in changes.iter().filter(|change| page_of(change) == page) {
            match change {
                NoteChange::Put(note) => revision.put(note, frame, &mut listed)?,
                NoteChange::Remove { source, .. } => revision.remove(*source, &mut listed),
            }
        }
        dictionary.set("Annots", listed);
        revision
            .after
            .objects
            .insert(pdf.pages[page], dictionary.into());
    }
    let after = revision.after;
    pdf.revision.new_document = after;
    let mut bytes = Vec::with_capacity(pdf.revision.get_prev_documents_bytes().len() + 4096);
    pdf.revision
        .save_to(&mut bytes)
        .map_err(|error| error.to_string())?;
    check(pdf, &bytes)?;
    Ok(bytes)
}

fn check(pdf: &PdfDocument, bytes: &[u8]) -> Result<(), String> {
    let kept = bytes.starts_with(pdf.revision.get_prev_documents_bytes());
    let pages = Document::load_mem(bytes)
        .map(|document| document.get_pages().into_values().collect::<Vec<_>>());
    if kept && pages.is_ok_and(|pages| pages == pdf.pages) {
        return Ok(());
    }
    Err("the changed PDF could not be read back, so the file was left as it was".into())
}
