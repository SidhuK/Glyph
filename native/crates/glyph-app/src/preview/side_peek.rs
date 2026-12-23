use std::time::Duration;

use glyph_core::{
    api::space_read_text,
    rel_path::{display_name_from_path, parent_dir},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Entity, IntoElement, Pixels, Render,
    SharedString, Subscription, Task, Window, div, prelude::*, px, relative,
};

use super::link_card::LinkCard;
use crate::{
    assets::IconName,
    editor::{NoteEditor, NoteEvent, Surface, preview::fixed_note},
    palette::{PaletteLaunch, open_palette},
    shell::{NotePreview, ShellContext, SpaceEvent},
    t,
    theme::{ActiveTheme as _, color::mix, motion::Curve},
    ui::{Hint, Icon, IconButton},
};

const ARRIVAL: Duration = Duration::from_millis(240);
const ARRIVAL_SHIFT: f32 = 16.;
const PULSE: Duration = Duration::from_millis(1200);
const SKELETON: [f32; 3] = [0.92, 0.78, 0.46];

enum Body {
    Loading,
    Failed(SharedString),
    Empty,
    Note {
        text: SharedString,
        editor: Entity<NoteEditor>,
        _events: Subscription,
    },
}

pub struct SidePeek {
    context: ShellContext,
    path: SharedString,
    body: Body,
    card: Entity<LinkCard>,
    _reading: Task<()>,
    _changes: [Subscription; 2],
}

impl SidePeek {
    pub fn new(
        context: ShellContext,
        path: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = [
            cx.subscribe_in(&context.changes, window, |peek, _, event, window, cx| {
                if matches!(event, SpaceEvent::Changed(refresh) if refresh.is_stale(&peek.path)) {
                    peek.read(window, cx);
                }
            }),
            cx.observe_keystrokes(|peek, event, _, cx| {
                if event.keystroke.key == "escape" && event.action.is_none() {
                    peek.close(cx);
                }
            }),
        ];
        let card = cx.new(|cx| LinkCard::new(context.clone(), cx));
        let mut peek = Self {
            context,
            path,
            body: Body::Loading,
            card,
            _reading: Task::ready(()),
            _changes: changes,
        };
        peek.read(window, cx);
        peek
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.to_string();
        let read = self
            .context
            .run(cx, move |core, window| space_read_text(core, window, path));
        self._reading = cx.spawn_in(window, async move |this, cx| {
            let read = read.await;
            let shown = this.update_in(cx, |peek, window, cx| match read {
                Ok(note) => peek.show(note.text.into(), window, cx),
                Err(error) => {
                    peek.body = Body::Failed(error.into());
                    cx.notify();
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the side peek closed before its note was read");
            }
        });
    }

    fn show(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.body, Body::Note { text: shown, .. } if *shown == text) {
            return;
        }
        self.body = if text.trim().is_empty() {
            Body::Empty
        } else {
            let note = NotePreview {
                path: self.path.clone(),
                text: text.clone(),
                highlight: SharedString::default(),
            };
            let editor = fixed_note(&self.context, &note, Surface::Peek, window, cx);
            let events = cx.subscribe_in(&editor, window, Self::follow);
            Body::Note {
                text,
                editor,
                _events: events,
            }
        };
        cx.notify();
    }

    fn follow(
        &mut self,
        _: &Entity<NoteEditor>,
        event: &NoteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.card
            .update(cx, |card, cx| card.follow(event, window, cx));
        match event {
            NoteEvent::OpenNote(file) => self.context.open_linked(file, cx),
            NoteEvent::Search(query) => {
                let (context, query) = (Some(self.context.clone()), query.clone());
                window.defer(cx, move |window, cx| {
                    open_palette(context, PaletteLaunch::Search, &query, window, cx);
                });
            }
            _ => {}
        }
    }

    fn close(&self, cx: &mut Context<Self>) {
        self.context
            .navigation
            .update(cx, |navigation, cx| navigation.peek(None, cx));
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (text, colors) = (theme.scale.text, theme.colors);
        let folder = parent_dir(&self.path).to_owned();
        let button = |id, icon, label: SharedString| {
            IconButton::new(id, icon)
                .size(px(30.))
                .icon_size(px(15.))
                .color(colors.text_tertiary)
                .hint(Hint::new(label))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .p(px(12.))
            .pl(px(14.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Icon::new(IconName::NoteIcon)
                            .size(px(16.))
                            .color(colors.text_tertiary),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(text.base)
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .line_height(relative(1.3))
                                    .child(display_name_from_path(&self.path).to_owned()),
                            )
                            .when(!folder.is_empty(), |copy| {
                                copy.child(
                                    div()
                                        .mt(px(2.))
                                        .truncate()
                                        .text_size(text.xs)
                                        .line_height(relative(1.25))
                                        .text_color(colors.text_tertiary)
                                        .child(folder),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        button(
                            "open-peeked",
                            IconName::ArrowUpRight01Icon,
                            t!("editor:sidePeek.open"),
                        )
                        .on_click(cx.listener(|peek, _, _, cx| {
                            peek.context.open_file(peek.path.clone(), cx);
                        })),
                    )
                    .child(
                        button(
                            "close-peek",
                            IconName::Cancel01Icon,
                            t!("editor:sidePeek.close"),
                        )
                        .on_click(cx.listener(|peek, _, _, cx| peek.close(cx))),
                    ),
            )
    }

    fn status(text: SharedString, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .min_h(relative(0.4))
            .items_center()
            .justify_center()
            .py(px(32.))
            .px(px(24.))
            .text_center()
            .text_size(theme.scale.text.base)
            .text_color(theme.colors.text_tertiary)
            .child(text)
            .into_any_element()
    }

    fn skeleton(cx: &Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let ink = mix(colors.bg_tertiary, 80., colors.border_light);
        let lines =
            SKELETON.map(|share| div().h(px(10.)).w(relative(share)).rounded_full().bg(ink));
        let lines = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .py(px(22.))
            .px(px(20.))
            .children(lines);
        if cx.reduce_motion() {
            return lines.into_any_element();
        }
        let pulse = Animation::new(PULSE).repeat();
        lines
            .with_animation("peek-skeleton", pulse, |lines, progress| {
                let swell = (1. - (progress * std::f32::consts::TAU).cos()) / 2.;
                lines.opacity(0.55 + 0.45 * swell)
            })
            .into_any_element()
    }
}

impl Render for SidePeek {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.header(cx);
        let body = match &self.body {
            Body::Loading => Self::skeleton(cx),
            Body::Failed(error) => Self::status(error.clone(), cx),
            Body::Empty => Self::status(t!("editor:sidePeek.empty"), cx),
            Body::Note { editor, .. } => editor.clone().into_any_element(),
        };
        let theme = cx.theme();
        let peek = div()
            .id("side-peek")
            .debug_selector(|| "side-peek".into())
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .occlude()
            .rounded(theme.radius.xl2)
            .bg(theme.colors.bg_primary)
            .shadow(theme.side_peek_shadow())
            .text_color(theme.colors.text_primary)
            .child(header)
            .child(div().flex_1().min_h_0().child(body));
        let card = self.card.clone();
        let shift = |progress: f32| -> Pixels { px(ARRIVAL_SHIFT * (progress - 1.)) };
        let peek = div().relative().size_full().child(peek);
        let peek = if cx.reduce_motion() {
            peek.into_any_element()
        } else {
            peek.with_animation(
                "peek-arrives",
                Curve::OutQuint.animation(ARRIVAL),
                move |peek, progress| peek.right(shift(progress)).opacity(progress),
            )
            .into_any_element()
        };
        div().size_full().child(peek).child(card)
    }
}
