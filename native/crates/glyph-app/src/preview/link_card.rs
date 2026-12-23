use std::time::Duration;

use glyph_core::{
    api::{space_read_text_preview, space_resolve_wikilink},
    dates::display::{format_date, local_date_from_millis},
    note_text::preview::note_preview_content,
    rel_path::{display_name_from_path, parent_dir},
};
use gpui::{
    Anchor, AnyElement, Bounds, Context, Entity, IntoElement, Pixels, Render, SharedString, Task,
    Window, anchored, deferred, div, linear_color_stop, linear_gradient, prelude::*, px, relative,
};

use super::quiet;
use crate::{
    editor::{HoveredLink, NoteEditor, NoteEvent, Surface, preview::fixed_note},
    shell::{NotePreview, ShellContext},
    t,
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, SPRING_SMOOTH},
    },
    ui::{drift, presence, surface},
};

const OPEN_DELAY: Duration = Duration::from_millis(350);
const LEAVE: Duration = Duration::from_millis(120);
const CLOSE_DELAY: Duration = Duration::from_millis(300);
const MAX_BYTES: u32 = 96 * 1024;
const GAP: f32 = 10.;
const MARGIN: f32 = 12.;
const LONGEST_SIDE: f32 = 320.;
const FADE_HEIGHT: f32 = 20.;

struct Note {
    path: SharedString,
    date: Option<SharedString>,
    editor: Option<Entity<NoteEditor>>,
}

struct Card {
    beside: Bounds<Pixels>,
    note: Result<Note, SharedString>,
}

pub struct LinkCard {
    context: ShellContext,
    hovered: Option<HoveredLink>,
    card: Option<Card>,
    is_leaving: bool,
    loading: Option<Task<()>>,
    closing: Option<Task<()>>,
}

impl LinkCard {
    pub fn new(context: ShellContext, _: &mut Context<Self>) -> Self {
        Self {
            context,
            hovered: None,
            card: None,
            is_leaving: false,
            loading: None,
            closing: None,
        }
    }

    pub fn follow(&mut self, event: &NoteEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            NoteEvent::LinkHovered(Some(link)) => self.arrive(link.clone(), window, cx),
            NoteEvent::LinkHovered(None) if self.card.is_some() => self.close_soon(cx),
            NoteEvent::LinkHovered(None) | NoteEvent::Scrolled | NoteEvent::OpenNote(_) => {
                self.close(cx);
            }
            _ => {}
        }
    }

    fn arrive(&mut self, link: HoveredLink, window: &mut Window, cx: &mut Context<Self>) {
        self.closing = None;
        if self.hovered.as_ref() == Some(&link) {
            return;
        }
        let delay = if self.card.is_some() {
            Duration::ZERO
        } else {
            OPEN_DELAY
        };
        self.hovered = Some(link.clone());
        let context = self.context.clone();
        self.loading = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let read = this.update(cx, |_, cx| {
                let target = link.target.to_string();
                context.run(cx, move |core, window| {
                    let path = space_resolve_wikilink(core, window, target)?
                        .ok_or_else(|| t!("editor:embed.noteMissing").to_string())?;
                    space_read_text_preview(core, window, path, Some(MAX_BYTES))
                })
            });
            let Ok(read) = read else {
                return;
            };
            let read = read.await;
            let shown = this.update_in(cx, |card, window, cx| {
                let note = read.map(|document| {
                    let text = note_preview_content(&document.text);
                    card.note(
                        document.rel_path.into(),
                        text,
                        document.mtime_ms,
                        window,
                        cx,
                    )
                });
                card.is_leaving = false;
                card.card = Some(Card {
                    beside: link.bounds,
                    note: note.map_err(SharedString::from),
                });
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the note closed before a link was previewed");
            }
        }));
    }

    fn note(
        &self,
        path: SharedString,
        text: String,
        mtime_ms: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Note {
        let format = self.context.settings(cx).ui.date_display_format;
        let edited = i64::try_from(mtime_ms).ok().filter(|edited| *edited > 0);
        let date = edited.and_then(local_date_from_millis);
        let preview = NotePreview {
            path: path.clone(),
            text: text.into(),
            highlight: SharedString::default(),
        };
        let is_empty = preview.text.trim().is_empty();
        Note {
            path,
            date: date.map(|date| format_date(date, format).into()),
            editor: (!is_empty)
                .then(|| fixed_note(&self.context, &preview, Surface::Card, window, cx)),
        }
    }

    fn close_soon(&mut self, cx: &mut Context<Self>) {
        self.closing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLOSE_DELAY).await;
            if let Err(error) = this.update(cx, |card, cx| card.close(cx)) {
                tracing::debug!(%error, "the note closed before its link preview");
            }
        }));
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.hovered = None;
        self.loading = None;
        self.closing = None;
        if self.card.is_some() {
            self.is_leaving = true;
            cx.notify();
        }
    }

    fn crossed(&mut self, inside: &bool, _: &mut Window, cx: &mut Context<Self>) {
        match inside {
            true => self.closing = None,
            false => self.close_soon(cx),
        }
    }

    fn header(note: &Note, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let text = theme.scale.text;
        let folder = parent_dir(&note.path).replace('/', " / ");
        div()
            .flex_none()
            .pt(px(14.))
            .px(px(16.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(12.))
                    .mb(px(4.))
                    .text_size(text.xs)
                    .line_height(relative(1.3))
                    .text_color(theme.colors.text_tertiary)
                    .child(div().min_w_0().truncate().child(folder))
                    .children(note.date.clone().map(|date| div().flex_none().child(date))),
            )
            .child(
                div()
                    .line_clamp(2)
                    .text_size(text.md)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .line_height(relative(1.3))
                    .child(display_name_from_path(&note.path).to_owned()),
            )
    }

    fn body(content: AnyElement, is_alone: bool) -> impl IntoElement {
        div()
            .id("link-card-body")
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(if is_alone { 14. } else { 8. }))
            .px(px(16.))
            .pb(px(FADE_HEIGHT))
            .child(content)
    }

    fn bottom_fade(cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let ground = theme.colors.floating_surface_bg;
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(FADE_HEIGHT))
            .rounded_b(theme.radius.lg)
            .bg(linear_gradient(
                0.,
                linear_color_stop(ground, 0.),
                linear_color_stop(fade(ground, 0.), 1.),
            ))
    }
}

impl Render for LinkCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.card.is_none() {
            return div().into_any_element();
        }
        let enter = (SPRING_SMOOTH, Curve::SpringSmooth);
        let exit = (LEAVE, Curve::EaseOut);
        let is_shown = !self.is_leaving;
        let shown = presence("link-card-shown", is_shown, enter, exit, window, cx);
        if self.is_leaving && shown <= 0. {
            self.card = None;
            self.is_leaving = false;
        }
        let Some(card) = &self.card else {
            return div().into_any_element();
        };
        let screen = window.viewport_size();
        let width = px(LONGEST_SIDE).min(screen.width - px(MARGIN * 2.));
        let height = px(LONGEST_SIDE).min(screen.height - px(MARGIN * 2.));
        let fits_right = card.beside.right() + px(GAP) + width + px(MARGIN) <= screen.width;
        let fits_left = card.beside.left() - px(GAP) - width >= px(MARGIN);
        let (x, anchor) = match fits_right || !fits_left {
            true => (card.beside.right() + px(GAP), Anchor::LeftCenter),
            false => (card.beside.left() - px(GAP), Anchor::RightCenter),
        };
        let panel = surface(cx)
            .id("link-card")
            .debug_selector(|| "link-card".into())
            .relative()
            .occlude()
            .w(width)
            .max_h(height)
            .overflow_hidden()
            .on_hover(cx.listener(Self::crossed));
        let panel = match &card.note {
            Ok(note) => {
                let content = match &note.editor {
                    Some(editor) => editor.clone().into_any_element(),
                    None => quiet(t!("editor:embed.empty"), cx).into_any_element(),
                };
                panel
                    .child(Self::header(note, cx))
                    .child(Self::body(content, false))
            }
            Err(error) => panel.child(Self::body(
                quiet(error.clone(), cx).into_any_element(),
                true,
            )),
        };
        deferred(
            anchored()
                .position(gpui::point(x, card.beside.center().y))
                .anchor(anchor)
                .snap_to_window_with_margin(px(MARGIN))
                .child(
                    drift(
                        panel.child(Self::bottom_fade(cx)),
                        shown,
                        Default::default(),
                    )
                    .leaving(self.is_leaving),
                ),
        )
        .with_priority(1)
        .into_any_element()
    }
}
