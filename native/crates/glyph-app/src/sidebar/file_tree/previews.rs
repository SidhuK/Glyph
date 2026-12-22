use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use glyph_core::{
    api::space_read_text_previews_batch, note_text::preview::markdown_preview_snippet,
};
use gpui::{Context, SharedString};

use super::FileTree;
use crate::files::TreeRow;

const PREVIEW_BYTES: u32 = 4096;
const PREVIEW_BATCH: usize = 100;

#[derive(Default)]
pub(super) struct Previews {
    texts: HashMap<String, Option<SharedString>>,
    loading: HashSet<String>,
    stale: HashSet<String>,
}

impl Previews {
    pub fn forget_changed(&mut self) {
        self.stale = self.texts.keys().cloned().collect();
    }

    fn missing(&mut self, paths: impl Iterator<Item = String>) -> Vec<String> {
        let missing: Vec<String> = paths
            .filter(|path| {
                !self.loading.contains(path)
                    && (!self.texts.contains_key(path) || self.stale.contains(path))
            })
            .take(PREVIEW_BATCH)
            .collect();
        self.loading.extend(missing.iter().cloned());
        missing
    }
}

impl FileTree {
    pub(super) fn preview(&self, row: &TreeRow) -> Option<SharedString> {
        if !self.shows_previews() || !row.entry.is_markdown {
            return None;
        }
        self.previews.texts.get(row.path()).cloned().flatten()
    }

    pub(super) fn load_previews(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        if !self.shows_previews() {
            return;
        }
        let header = self.header_rows();
        let rows = self.rows.clone();
        let shown = range
            .filter_map(|index| rows.get(index.checked_sub(header)?))
            .filter(|row| row.entry.is_markdown)
            .map(|row| row.path().to_owned());
        let missing = self.previews.missing(shown);
        if missing.is_empty() {
            return;
        }
        let paths = missing.clone();
        let loaded = self.context.run(cx, move |core, window| {
            space_read_text_previews_batch(core, window, paths, Some(PREVIEW_BYTES))
        });
        cx.spawn(async move |tree, cx| {
            let loaded = loaded.await;
            tree.update(cx, |tree, cx| {
                for path in &missing {
                    tree.previews.loading.remove(path);
                    tree.previews.stale.remove(path);
                }
                match loaded {
                    Ok(documents) => {
                        for document in documents {
                            let text = document
                                .text
                                .map(|text| markdown_preview_snippet(&text, 1))
                                .filter(|text| !text.is_empty())
                                .map(Into::into);
                            tree.previews.texts.insert(document.rel_path, text);
                        }
                    }
                    Err(error) => tracing::warn!(%error, "file previews could not be read"),
                }
                cx.notify();
            })
        })
        .detach();
    }
}
