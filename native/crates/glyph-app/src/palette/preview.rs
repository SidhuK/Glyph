use std::time::Duration;

use chrono::Utc;
use glyph_core::{
    api::space_read_text_preview, note_text::preview::note_preview_content,
    rel_path::display_folder_from_path,
};
use gpui::{AnyView, Context, SharedString, Task};

use super::{PaletteLaunch, state::Palette};
use crate::{i18n::relative_time, shell::NotePreview, t};

const OPEN_DELAY: Duration = Duration::from_millis(280);
const MAX_BYTES: u32 = 96 * 1024;

pub(super) enum PreviewBody {
    Note {
        note: NotePreview,
        view: Option<AnyView>,
    },
    Empty,
    Failed(SharedString),
}

pub(super) struct Preview {
    pub path: String,
    pub meta: Option<SharedString>,
    pub body: Option<PreviewBody>,
    highlight: SharedString,
    _load: Task<()>,
}

fn meta(path: &str, mtime_ms: u64, matches: usize) -> SharedString {
    let folder = display_folder_from_path(path);
    let folder = if folder.is_empty() {
        t!("folio.noFolder").to_string()
    } else {
        folder
    };
    let mut parts = vec![folder];
    if mtime_ms > 0 {
        let elapsed = Utc::now().timestamp_millis() - mtime_ms as i64;
        let when = relative_time(elapsed);
        parts.push(t!("commandPalette.previewEdited", when = when).to_string());
    }
    if matches > 0 {
        parts.push(t!("commandPalette.previewMatches", count = matches).to_string());
    }
    parts.join(" · ").into()
}

impl Palette {
    pub(super) fn preview_path(&self) -> Option<&str> {
        if self.launch != PaletteLaunch::Search {
            return None;
        }
        self.selected_result()?.preview_path.as_deref()
    }

    pub(super) fn follow_preview(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.preview_path().map(str::to_owned) else {
            self.preview = None;
            return;
        };
        let result = self.selected_result();
        let highlight = result
            .and_then(|result| result.search_query.clone())
            .unwrap_or_else(|| self.typed_text(cx));
        let highlight: SharedString = highlight.trim().to_owned().into();
        let matches = result.map_or(0, |result| result.match_count);
        let is_shown = self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.path == path && preview.highlight == highlight);
        let Some(context) = self.context.clone().filter(|_| !is_shown) else {
            return;
        };
        let (window, wanted, marks) = (self.window, path.clone(), highlight.clone());
        let load = cx.spawn(async move |palette, cx| {
            cx.background_executor().timer(OPEN_DELAY).await;
            let read = cx.update(|cx| {
                let path = wanted.clone();
                context.run(cx, move |core, window| {
                    space_read_text_preview(core, window, path, Some(MAX_BYTES))
                })
            });
            let read = read.await;
            let shown = window.update(cx, |_, window, cx| {
                let (meta, body) = match read {
                    Ok(document) => {
                        let text = note_preview_content(&document.text);
                        let note = NotePreview {
                            path: wanted.clone().into(),
                            text: text.into(),
                            highlight: marks,
                        };
                        let body = if note.text.trim().is_empty() {
                            PreviewBody::Empty
                        } else {
                            let view = crate::shell::note_preview(&context, &note, window, cx);
                            PreviewBody::Note { note, view }
                        };
                        (Some(meta(&wanted, document.mtime_ms, matches)), body)
                    }
                    Err(error) => (None, PreviewBody::Failed(error.into())),
                };
                palette.update(cx, |palette, cx| {
                    if let Some(preview) = &mut palette.preview {
                        preview.meta = meta;
                        preview.body = Some(body);
                        cx.notify();
                    }
                })
            });
            if let Err(error) = shown.and_then(|shown| shown) {
                tracing::debug!(%error, "the palette closed before a note was previewed");
            }
        });
        self.preview = Some(Preview {
            path,
            meta: None,
            body: None,
            highlight,
            _load: load,
        });
    }
}
