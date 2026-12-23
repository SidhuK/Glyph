use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, mpsc},
};

use glyph_core::api::{NoteChange, PdfDocument, PdfLink, PdfLock, PdfNote};
use hayro::{
    RenderCache,
    hayro_interpret::{InterpreterSettings, TransformExt as _},
    hayro_syntax::{
        LoadPdfError, Pdf,
        page::{Page, Rotation},
    },
};

use super::{
    Job, PageShape, Reply,
    letters::{PageText, read_letters},
    picture::draw,
};

use crate::t;

pub struct Contents {
    pub pages: Vec<PageShape>,
    pub notes: Vec<PdfNote>,
    pub links: Vec<PdfLink>,
    pub lock: Option<PdfLock>,
}

pub struct Worker {
    document: Option<PdfDocument>,
    bytes: Arc<Vec<u8>>,
    settings: InterpreterSettings,
    refused: Option<String>,
}

enum Next {
    Again,
    Stop,
}

pub fn guarded<T>(what: &str, work: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|_| {
        tracing::error!(what, "the PDF library panicked");
        super::STOPPED.to_owned()
    })
}

fn load(bytes: &Arc<Vec<u8>>) -> Result<Pdf, String> {
    let read = guarded("opening", || Pdf::new(bytes.clone()))?;
    read.map_err(|error| match error {
        LoadPdfError::Decryption(_) => t!("pdf.needsPassword").to_string(),
        LoadPdfError::Invalid => t!("pdf.notValid").to_string(),
    })
}

fn shape(page: &Page<'_>) -> PageShape {
    let (width, height) = page.render_dimensions();
    let paper = page.initial_transform(true).to_kurbo().inverse();
    let rotation = match page.rotation() {
        Rotation::None => 0,
        Rotation::Horizontal => 90,
        Rotation::Flipped => 180,
        Rotation::FlippedHorizontal => 270,
    };
    PageShape {
        width,
        height,
        rotation,
        to_paper: paper.as_coeffs(),
    }
}

impl Worker {
    pub fn open(
        bytes: Arc<Vec<u8>>,
        jobs: mpsc::Receiver<Job>,
        reply: Reply<Result<Contents, String>>,
    ) {
        let pdf = match load(&bytes) {
            Ok(pdf) => pdf,
            Err(error) => {
                reply.send(Err(error)).ok();
                return;
            }
        };
        let pages: Vec<PageShape> = pdf.pages().iter().map(shape).collect();
        if pages.is_empty() {
            reply.send(Err(t!("pdf.noPages").to_string())).ok();
            return;
        }
        let document = guarded("reading notes", || PdfDocument::open(&bytes))
            .unwrap_or(Err(PdfLock::Damaged))
            .and_then(|document| {
                let agrees = document.page_count() == pages.len();
                agrees.then_some(document).ok_or(PdfLock::Damaged)
            });
        let (document, lock) = match document {
            Ok(document) => (Some(document), None),
            Err(lock) => (None, Some(lock)),
        };
        let contents = Contents {
            pages,
            notes: document
                .as_ref()
                .map(PdfDocument::notes)
                .unwrap_or_default(),
            links: document
                .as_ref()
                .map(PdfDocument::links)
                .unwrap_or_default(),
            lock,
        };
        let mut worker = Self {
            document,
            bytes,
            settings: InterpreterSettings::default(),
            refused: None,
        };
        if reply.send(Ok(contents)).is_ok() {
            worker.run(pdf, &jobs);
        }
    }

    fn run(&mut self, mut pdf: Pdf, jobs: &mpsc::Receiver<Job>) {
        while let Next::Again = self.serve(&pdf, jobs) {
            match load(&self.bytes) {
                Ok(next) => pdf = next,
                Err(error) => tracing::error!(%error, "the changed PDF could not be opened"),
            }
        }
    }

    fn serve(&mut self, pdf: &Pdf, jobs: &mpsc::Receiver<Job>) -> Next {
        let cache = RenderCache::new();
        let pages = pdf.pages();
        while let Ok(job) = jobs.recv() {
            match job {
                Job::Draw { reply, .. } if reply.is_canceled() => {}
                Job::Read { reply, .. } if reply.is_canceled() => {}
                Job::Draw { page, scale, reply } => {
                    let drawn = guarded("drawing", || {
                        let page = pages.get(page).ok_or("the page is missing")?;
                        draw(page, &cache, &self.settings, scale)
                    });
                    let broke = drawn.is_err();
                    reply.send(drawn.and_then(|drawn| drawn)).ok();
                    if broke {
                        return Next::Again;
                    }
                }
                Job::Read { page, reply } => {
                    let text = guarded("reading text", || {
                        let page = pages.get(page).ok_or("the page is missing")?;
                        Ok::<PageText, String>(read_letters(page, &self.settings))
                    });
                    reply.send(text.and_then(|text| text).map(Arc::new)).ok();
                }
                Job::Change { changes, reply } => {
                    let written = self.change(&changes);
                    let changed = written.is_ok();
                    self.refused = written.as_ref().err().cloned();
                    reply.send(written).ok();
                    if changed {
                        return Next::Again;
                    }
                }
                Job::Bytes { reply } => {
                    let bytes = self
                        .refused
                        .clone()
                        .map_or_else(|| Ok(self.bytes.clone()), Err);
                    reply.send(bytes).ok();
                }
            }
        }
        Next::Stop
    }

    fn change(&mut self, changes: &[NoteChange]) -> Result<(), String> {
        let document = self.document.as_mut().ok_or("the PDF cannot be changed")?;
        let bytes = guarded("writing notes", || document.write(changes))??;
        let bytes = Arc::new(bytes);
        load(&bytes)?;
        self.bytes = bytes;
        Ok(())
    }
}
