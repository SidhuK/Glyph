use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use markraft_commonmark::{SourceDocument, SourceTrack};
use markraft_core::{Node, Transaction};

use super::{markdown, raw_lines::RawTrack};
use crate::editor::EditorMode;

#[derive(Clone)]
pub enum Buffer {
    Markdown(Arc<SourceTrack>),
    Raw(Arc<Mutex<RawTrack>>),
}

fn lock(track: &Mutex<RawTrack>) -> MutexGuard<'_, RawTrack> {
    track.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Buffer {
    pub fn open(mode: EditorMode, body: &str) -> Result<(Self, Node), String> {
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
        match self {
            Self::Markdown(track) => track
                .apply_transactions(markdown::schema(), transactions)
                .map_err(|error| error.to_string()),
            Self::Raw(track) => {
                if let Some(last) = transactions.last() {
                    lock(track).advance(last.new_doc());
                }
                Ok(())
            }
        }
    }

    pub fn text(&self, doc: &Node) -> Result<String, String> {
        match self {
            Self::Markdown(track) => track
                .write(markdown::schema(), doc)
                .map_err(|error| error.to_string()),
            Self::Raw(track) => {
                let mut track = lock(track);
                track.advance(doc);
                Ok(track.text())
            }
        }
    }
}
