use std::{
    collections::HashMap,
    sync::LazyLock,
    time::{Duration, Instant},
};

use glyph_core::api::AiAssistantMode;
use gpui::{
    AnyElement, App, Context, Entity, HighlightStyle, Hsla, SharedString, StyledText, Subscription,
    Window, div, prelude::*,
};

use super::AssistantView;
use crate::{
    app::settings,
    editor::{NoteEditor, NoteEvent, Surface, fixed_note},
    palette::{PaletteLaunch, open_palette},
    shell::NotePreview,
    theme::ActiveTheme as _,
};

const KEPT_REPLIES: usize = 48;
const ANSWER_PATH: &str = "AI Response.md";
const CARET: &str = "▍";
const BLINK: Duration = Duration::from_millis(600);
const CHAT_LEADING: f32 = 1.625;
const STEP_LEADING: f32 = 1.5;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReplyKey {
    Message(usize),
    Entry(usize),
}

impl ReplyKey {
    const fn leading(self) -> f32 {
        match self {
            Self::Message(_) => CHAT_LEADING,
            Self::Entry(_) => STEP_LEADING,
        }
    }

    const fn surface(self) -> Surface {
        match self {
            Self::Message(_) => Surface::Chat,
            Self::Entry(_) => Surface::ChatStep,
        }
    }
}

struct Reply {
    text: SharedString,
    note: Entity<NoteEditor>,
    used: usize,
    _subscriptions: [Subscription; 2],
}

#[derive(Default)]
pub struct Replies {
    shown: HashMap<ReplyKey, Reply>,
    uses: usize,
}

impl Replies {
    pub fn clear(&mut self) {
        self.shown.clear();
    }

    fn find(&mut self, key: ReplyKey, text: &str) -> Option<Entity<NoteEditor>> {
        self.uses += 1;
        let reply = self.shown.get_mut(&key)?;
        reply.used = self.uses;
        (reply.text == text).then(|| reply.note.clone())
    }

    fn keep(&mut self, key: ReplyKey, reply: Reply) {
        self.shown.insert(key, reply);
        if self.shown.len() > KEPT_REPLIES {
            let oldest = self.shown.iter().min_by_key(|(_, reply)| reply.used);
            if let Some(oldest) = oldest.map(|(key, _)| *key) {
                self.shown.remove(&oldest);
            }
        }
    }
}

fn accent(cx: &App) -> Hsla {
    let colors = cx.theme().colors;
    match settings(cx).ui.ai_assistant_mode {
        AiAssistantMode::Chat => colors.ai_accent_chat,
        AiAssistantMode::Create | AiAssistantMode::Naming => colors.ai_accent_create,
    }
}

impl AssistantView {
    pub(super) fn chat_text(text: impl IntoElement, cx: &App) -> gpui::Div {
        let scale = &cx.theme().scale;
        div()
            .min_w_0()
            .text_size(scale.text.base)
            .line_height(scale.leading(scale.text.base, CHAT_LEADING))
            .text_color(cx.theme().colors.text_primary)
            .child(text)
    }

    fn reply_text(key: ReplyKey, text: impl IntoElement, cx: &App) -> AnyElement {
        let scale = &cx.theme().scale;
        Self::chat_text(text, cx)
            .line_height(scale.leading(scale.text.base, key.leading()))
            .into_any_element()
    }

    pub(super) fn growing_text(key: ReplyKey, text: &str, has_caret: bool, cx: &App) -> AnyElement {
        if !has_caret {
            return Self::reply_text(key, SharedString::from(text.to_owned()), cx);
        }
        let blinks = STARTED.elapsed().as_millis() / BLINK.as_millis();
        let is_lit = cx.reduce_motion() || blinks.is_multiple_of(2);
        let caret = HighlightStyle {
            color: Some(accent(cx).opacity(if is_lit { 1. } else { 0.15 })),
            ..HighlightStyle::default()
        };
        let range = text.len()..text.len() + CARET.len();
        let text = StyledText::new(format!("{text}{CARET}")).with_highlights([(range, caret)]);
        Self::reply_text(key, text, cx)
    }

    pub(super) fn markdown(
        &mut self,
        key: ReplyKey,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let note = self
            .replies
            .find(key, text)
            .unwrap_or_else(|| self.load_markdown(key, text, window, cx));
        if note.read(cx).is_measured(cx) {
            return div().w_full().min_w_0().child(note).into_any_element();
        }
        div()
            .relative()
            .w_full()
            .min_w_0()
            .child(Self::growing_text(key, text, false, cx))
            .child(div().absolute().inset_0().opacity(0.).child(note))
            .into_any_element()
    }

    fn load_markdown(
        &mut self,
        key: ReplyKey,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<NoteEditor> {
        let text = SharedString::from(text.to_owned());
        let preview = NotePreview {
            path: ANSWER_PATH.into(),
            text: text.clone(),
            highlight: SharedString::default(),
        };
        let note = fixed_note(&self.context, &preview, key.surface(), window, cx);
        let subscriptions = [
            cx.observe(&note, |_, _, cx| cx.notify()),
            cx.subscribe_in(&note, window, |view, _, event, window, cx| match event {
                NoteEvent::OpenNote(file) => view.context.open_linked(file, cx),
                NoteEvent::Search(query) => {
                    let (context, query) = (Some(view.context.clone()), query.clone());
                    window.defer(cx, move |window, cx| {
                        open_palette(context, PaletteLaunch::Search, &query, window, cx);
                    });
                }
                _ => {}
            }),
        ];
        let reply = Reply {
            text,
            note: note.clone(),
            used: self.replies.uses,
            _subscriptions: subscriptions,
        };
        self.replies.keep(key, reply);
        note
    }
}
