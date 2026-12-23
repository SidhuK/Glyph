use std::collections::HashMap;

use glyph_core::{
    note_text::headings::{NoteHeading, heading_for_anchor, heading_slug},
    rel_path::is_markdown_path,
    workspace::links::LinkedFile,
};
use gpui::{App, Context, Global, SharedString, Window, px};
use markraft_gpui::EditorView;

use super::{NoteEditor, NoteEvent};
use crate::{editor::NoteSpace, t, ui::report_error};

#[derive(Default)]
struct PendingAnchors(HashMap<SharedString, String>);

impl Global for PendingAnchors {}

pub fn arrive_at(note: SharedString, anchor: String, cx: &mut App) {
    cx.default_global::<PendingAnchors>().0.insert(note, anchor);
}

pub fn is_web(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn has_scheme(href: &str) -> bool {
    let scheme = href.split(':').next().unwrap_or_default();
    scheme.len() > 1
        && scheme.len() < href.len()
        && scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|part| part.is_ascii_alphanumeric() || matches!(part, '+' | '-' | '.'))
}

impl NoteEditor {
    pub(in crate::editor) fn space(&self, cx: &App) -> Option<NoteSpace> {
        self.session.read(cx).host().space().cloned()
    }

    pub fn open_link(&mut self, href: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(anchor) = href.strip_prefix('#') {
            self.scroll_to_anchor(anchor, window, cx);
            return;
        }
        if is_web(&href) || href.to_ascii_lowercase().starts_with("mailto:") {
            EditorView::open_link(&href, cx);
            return;
        }
        let deeplink = href.to_ascii_lowercase().starts_with("glyph:");
        if has_scheme(&href) && !deeplink {
            report_error(t!("deeplink.openFailed"), &href, window, cx);
            return;
        }
        let Some(space) = self.space(cx) else {
            report_error(t!("deeplink.openFailed"), &href, window, cx);
            return;
        };
        let anchor = href.split_once('#').map(|(_, anchor)| anchor.to_owned());
        let work = space.run(cx, move |space| {
            if deeplink {
                space.open_deeplink(&href).map(|()| None)
            } else {
                space.open_path_link(&href).map(Some)
            }
        });
        self.opening(work, anchor, window, cx);
    }

    pub fn open_wiki_link(&mut self, target: String, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = target.split_once('#').map(|(_, anchor)| anchor.to_owned());
        if target.starts_with('#') {
            self.scroll_to_anchor(anchor.as_deref().unwrap_or_default(), window, cx);
            return;
        }
        let Some(space) = self.space(cx) else {
            report_error(t!("deeplink.openFailed"), &target, window, cx);
            return;
        };
        let work = space.run(cx, move |space| space.open_wiki_link(&target).map(Some));
        self.opening(work, anchor, window, cx);
    }

    fn opening(
        &mut self,
        work: gpui::Task<Result<Option<LinkedFile>, String>>,
        anchor: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let opened = work.await;
            this.update_in(cx, |editor, window, cx| match opened {
                Ok(Some(file)) => editor.go_to_note(file, anchor, window, cx),
                Ok(None) => {}
                Err(error) => report_error(t!("deeplink.openFailed"), &error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    fn go_to_note(
        &mut self,
        file: LinkedFile,
        anchor: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let here = self
            .space(cx)
            .is_some_and(|space| space.path() == file.path);
        let anchor = anchor.filter(|anchor| !anchor.is_empty() && !anchor.starts_with('^'));
        if let (true, Some(anchor)) = (here, &anchor) {
            self.scroll_to_anchor(anchor, window, cx);
            return;
        }
        if let Some(anchor) = anchor.filter(|_| is_markdown_path(&file.path)) {
            arrive_at(file.path.clone().into(), anchor, cx);
        }
        cx.emit(NoteEvent::OpenNote(file));
    }

    pub(super) fn arrived(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(space) = self.space(cx) else {
            return;
        };
        let path = SharedString::from(space.path().to_owned());
        let anchor = cx.default_global::<PendingAnchors>().0.remove(&path);
        if let Some(anchor) = anchor {
            cx.on_next_frame(window, move |editor, window, cx| {
                editor.scroll_to_anchor(&anchor, window, cx);
            });
        }
    }

    pub fn scroll_to_anchor(&mut self, anchor: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(presenter) = &self.presenter else {
            self.select_raw_heading(anchor, window, cx);
            return;
        };
        let headings = presenter.facts().headings();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let named: Vec<NoteHeading> = headings
            .iter()
            .map(|heading| {
                let slug = heading_slug(&heading.title);
                let count = seen.entry(slug.clone()).or_default();
                let unique = match *count {
                    0 => slug,
                    count => format!("{slug}-{count}"),
                };
                *count += 1;
                NoteHeading {
                    level: heading.level.min(6) as u8,
                    text: heading.title.clone(),
                    slug: unique,
                    offset: heading.before,
                }
            })
            .collect();
        let found = heading_for_anchor(&named, anchor).map(|heading| heading.offset);
        if let Some(before) = found {
            self.jump_to_heading(before, window, cx);
        }
    }

    pub(super) fn scroll_to_position(
        &mut self,
        position: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.view else {
            return;
        };
        let Some(line) = view.read(cx).projection().line_at(position) else {
            return;
        };
        self.unfold_around(line, cx);
        let half = window.viewport_size().height / 2. - px(24.);
        self.scroll_to_line(line, half, window, cx);
    }
}
