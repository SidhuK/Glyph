use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use glyph_core::diagnostics::lock_soon;
use markraft_commonmark::{SourceDocument, SourceSnapshot, SourceTrack};
use markraft_core::{Node, Transaction};

use super::{markdown, raw_lines::RawTrack};
use crate::{careful::careful, editor::EditorMode};

#[derive(Clone)]
pub enum Buffer {
    Markdown(Arc<SourceTrack>),
    Raw(Arc<Mutex<RawTrack>>),
}

fn lock(track: &Mutex<RawTrack>) -> MutexGuard<'_, RawTrack> {
    track.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
pub enum BufferSnapshot {
    Markdown(SourceSnapshot),
    Raw(Arc<Mutex<RawTrack>>),
}

fn text_of(track: &mut RawTrack, doc: &Node) -> String {
    track.advance(doc);
    track.text()
}

impl Buffer {
    pub fn open(mode: EditorMode, body: &str) -> Result<(Self, Node), String> {
        careful(|| Self::read(mode, body))
    }

    fn read(mode: EditorMode, body: &str) -> Result<(Self, Node), String> {
        if mode == EditorMode::Raw {
            let track = RawTrack::new(body);
            let doc = track.document().clone();
            return Ok((Self::Raw(Arc::new(Mutex::new(track))), doc));
        }
        let source = SourceDocument::parse_body(markdown::schema(), body)
            .map_err(|error| error.to_string())?;
        let doc = source.document().clone();
        Ok((Self::Markdown(Arc::new(SourceTrack::new(source))), doc))
    }

    pub fn accept(&self, transactions: &[Transaction]) -> Result<(), String> {
        careful(|| match self {
            Self::Markdown(track) => track
                .apply_transactions(markdown::schema(), transactions)
                .map_err(|error| error.to_string()),
            Self::Raw(track) => {
                if let Some(last) = transactions.last() {
                    lock(track).advance(last.new_doc());
                }
                Ok(())
            }
        })
    }

    pub fn text(&self, doc: &Node) -> Result<String, String> {
        careful(|| match self {
            Self::Markdown(track) => track
                .write(markdown::schema(), doc)
                .map_err(|error| error.to_string()),
            Self::Raw(track) => Ok(text_of(&mut lock(track), doc)),
        })
    }

    pub fn snapshot(&self) -> BufferSnapshot {
        match self {
            Self::Markdown(track) => BufferSnapshot::Markdown(track.snapshot()),
            Self::Raw(track) => BufferSnapshot::Raw(track.clone()),
        }
    }
}

impl BufferSnapshot {
    pub fn text(&self, doc: &Node) -> Result<String, String> {
        match self {
            Self::Markdown(source) => source
                .render(markdown::schema(), doc)
                .map_err(|error| error.to_string()),
            Self::Raw(track) => lock_soon(track)
                .map(|mut track| text_of(&mut track, doc))
                .ok_or_else(|| "the text was in use".to_owned()),
        }
    }
}
