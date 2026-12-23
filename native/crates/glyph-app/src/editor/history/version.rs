use std::rc::Rc;

use glyph_core::{api::git_history_note_text, note_text::NoteDiff};
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, IntoElement, ListAlignment, ListState,
    Pixels, Render, SharedString, Subscription, Task, Window, div, list, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement as _;

use super::{
    NoteHistory, OpenVersion,
    changes::{change_row, notice, row_count},
};
use crate::{
    editor::{ActiveSettings, NoteEditor, Surface, page_gutter, preview::fixed_note},
    shell::NotePreview,
    t,
    theme::ActiveTheme as _,
};

const OVERDRAW: Pixels = px(400.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum VersionMode {
    #[default]
    Changes,
    Note,
}

enum VersionNote {
    Reading { _task: Task<()> },
    Read(Entity<NoteEditor>),
    Failed(SharedString),
}

pub struct VersionView {
    pub(super) history: Entity<NoteHistory>,
    pub(super) mode: VersionMode,
    shown: Option<OpenVersion>,
    note: Option<VersionNote>,
    rows: ListState,
    focus: FocusHandle,
    _history: Subscription,
}

impl Focusable for VersionView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VersionView {
    pub fn new(history: Entity<NoteHistory>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let changed = cx.observe_in(&history, window, |view, _, window, cx| {
            view.follow(window, cx);
        });
        let mut view = Self {
            history,
            mode: VersionMode::default(),
            shown: None,
            note: None,
            rows: ListState::new(0, ListAlignment::Top, OVERDRAW),
            focus: cx.focus_handle(),
            _history: changed,
        };
        view.follow(window, cx);
        view
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opened = self.history.read(cx).opened().cloned();
        let diff = |version: &Option<OpenVersion>| version.as_ref().map(|held| held.diff.clone());
        let is_same = match (diff(&opened), diff(&self.shown)) {
            (Some(opened), Some(shown)) => Rc::ptr_eq(&opened, &shown),
            (opened, shown) => opened.is_none() && shown.is_none(),
        };
        if !is_same {
            self.rows.reset(
                opened
                    .as_ref()
                    .map_or(0, |version| row_count(&version.diff)),
            );
            self.shown = opened;
            self.note = None;
            if self.mode == VersionMode::Note {
                self.read_note(window, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn set_mode(
        &mut self,
        mode: VersionMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mode = mode;
        if mode == VersionMode::Note && !matches!(self.note, Some(VersionNote::Read(_))) {
            self.read_note(window, cx);
        }
        cx.notify();
    }

    fn read_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(commit) = self.shown.as_ref().map(|version| version.commit.clone()) else {
            return;
        };
        let history = self.history.read(cx);
        let (context, path) = (history.context.clone(), history.path.clone());
        let read = context.run(cx, {
            let path = path.to_string();
            move |core, window| git_history_note_text(core, window, path, commit)
        });
        let reading = cx.spawn_in(window, async move |this, cx| {
            let text = read.await;
            let shown = this.update_in(cx, |view, window, cx| {
                view.note = Some(match text {
                    Ok(text) => {
                        let note = NotePreview {
                            path,
                            text: text.into(),
                            highlight: SharedString::default(),
                        };
                        let surface = Surface::Embedded;
                        VersionNote::Read(fixed_note(&context, &note, surface, window, cx))
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the text of a version was not read");
                        VersionNote::Failed(error.into())
                    }
                });
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the version closed before its text was read");
            }
        });
        self.note = Some(VersionNote::Reading { _task: reading });
    }

    fn changes(&self, diff: Rc<NoteDiff>, gutter: Pixels) -> AnyElement {
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                list(self.rows.clone(), move |index, _, cx| {
                    change_row(&diff, index, gutter, cx.theme())
                })
                .size_full(),
            )
            .vertical_scrollbar(&self.rows)
            .into_any_element()
    }

    fn note_body(&self, gutter: Pixels, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        match &self.note {
            Some(VersionNote::Read(note)) => div()
                .flex_1()
                .min_h_0()
                .child(note.clone())
                .into_any_element(),
            Some(VersionNote::Failed(error)) => {
                notice(error.clone(), gutter, theme).into_any_element()
            }
            Some(VersionNote::Reading { .. }) | None => notice(
                t!("editor:infoSidebar.history.loadingVersion"),
                gutter,
                theme,
            )
            .into_any_element(),
        }
    }
}

impl Render for VersionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gutter = page_gutter(ActiveSettings::get(cx).width, window.viewport_size().width);
        let version = self.shown.clone();
        let content = version.map(|version| {
            let header = self.header(&version.commit, gutter, cx);
            let body = match self.mode {
                VersionMode::Changes => self.changes(version.diff, gutter),
                VersionMode::Note => self.note_body(gutter, cx),
            };
            [header, body]
        });
        let theme = cx.theme();
        div()
            .id("version-view")
            .debug_selector(|| "version-view".into())
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.colors.bg_primary)
            .text_color(theme.colors.text_primary)
            .text_size(theme.scale.text.base)
            .children(content.into_iter().flatten())
    }
}
