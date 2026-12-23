use lopdf::{Dictionary, Document, IncrementalDocument, Object, ObjectId};

use super::{
    links::{read_links, PdfLink},
    read::read_notes,
    values::read_numbers,
    write, NoteChange, PdfNote,
};

const ROOM_FOR_NOTES: u32 = 1 << 20;
const MAX_PARENTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfLock {
    Protected,
    Signed,
    Damaged,
}

pub struct PdfDocument {
    pub(super) revision: IncrementalDocument,
    pub(super) pages: Vec<ObjectId>,
}

#[derive(Clone, Copy)]
pub(super) struct PageFrame {
    pub origin: [f32; 2],
    pub size: [f32; 2],
}

fn is_signed(document: &Document) -> bool {
    document.objects.values().any(|object| {
        object
            .as_dict()
            .is_ok_and(|dictionary| dictionary.has(b"ByteRange") && dictionary.has(b"Contents"))
    })
}

impl PdfDocument {
    pub fn open(bytes: &[u8]) -> Result<Self, PdfLock> {
        let document = Document::load_mem(bytes).map_err(|error| {
            tracing::warn!(%error, "a PDF could not be read for notes");
            PdfLock::Damaged
        })?;
        if document.is_encrypted() || document.was_encrypted() {
            return Err(PdfLock::Protected);
        }
        if is_signed(&document) {
            return Err(PdfLock::Signed);
        }
        let pages: Vec<ObjectId> = document.get_pages().into_values().collect();
        let has_room = document.max_id < u32::MAX - ROOM_FOR_NOTES;
        if !has_room || document.xref_start == 0 || pages.is_empty() || !bytes.starts_with(b"%PDF-")
        {
            return Err(PdfLock::Damaged);
        }
        Ok(Self {
            revision: IncrementalDocument::create_from(bytes.to_vec(), document),
            pages,
        })
    }

    pub(super) fn read(&self) -> &Document {
        self.revision.get_prev_documents()
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(super) fn page(&self, page: usize) -> Option<&Dictionary> {
        self.read().get_dictionary(*self.pages.get(page)?).ok()
    }

    pub(super) fn frame(&self, page: usize) -> Option<PageFrame> {
        let mut node = self.page(page)?;
        let mut media = None;
        for _ in 0..MAX_PARENTS {
            if let Some(found) = read_numbers(self.read(), node, b"CropBox") {
                media = Some(found);
                break;
            }
            media = media.or_else(|| read_numbers(self.read(), node, b"MediaBox"));
            let Some(parent) = node.get_deref(b"Parent", self.read()).ok() else {
                break;
            };
            node = parent.as_dict().ok()?;
        }
        let [a, b, c, d] = media?.try_into().ok()?;
        Some(PageFrame {
            origin: [a.min(c), b.min(d)],
            size: [(a - c).abs(), (b - d).abs()],
        })
    }

    pub(super) fn annotations(&self, page: usize) -> Vec<Object> {
        let annotations = self
            .page(page)
            .and_then(|page| page.get_deref(b"Annots", self.read()).ok())
            .and_then(|annotations| annotations.as_array().ok());
        annotations.cloned().unwrap_or_default()
    }

    pub fn notes(&self) -> Vec<PdfNote> {
        read_notes(self)
    }

    pub fn links(&self) -> Vec<PdfLink> {
        read_links(self)
    }

    pub fn write(&mut self, changes: &[NoteChange]) -> Result<Vec<u8>, String> {
        write::write(self, changes)
    }
}
