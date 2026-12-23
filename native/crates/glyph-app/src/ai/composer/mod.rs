mod add_panel;
mod attach;
mod bar;
mod chips;
mod draft;
mod input;
mod model_menu;

use glyph_core::ai_chat::{AttachedContext, ChatStatus};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{InputContent, InputEvent, InputState, TextareaState};

use self::chips::file_name;
use super::{assistant::Assistant, beam::Beam};
use crate::{
    i18n::Language,
    shell::{NavigationEvent, ShellContext},
    t,
    theme::ActiveTheme as _,
    ui::translated_input,
};

const PANEL_GAP: f32 = 6.;
const CARD_GAP: f32 = 10.;
const LINES: (usize, usize) = (1, 5);

#[derive(Clone, Debug)]
pub enum ComposerEvent {
    Edited,
    Asked { draft: InputContent, text: String },
    Stopped,
}

pub struct Composer {
    context: ShellContext,
    assistant: Entity<Assistant>,
    input: Entity<TextareaState>,
    search: Entity<InputState>,
    attached: AttachedContext,
    chips: Vec<SharedString>,
    is_searching: bool,
    is_dismissed: bool,
    active_note: Option<SharedString>,
    _subscriptions: [Subscription; 5],
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    pub fn new(
        context: &ShellContext,
        assistant: &Entity<Assistant>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(LINES.0, LINES.1)
                .submit_on_enter(true)
        });
        let search = translated_input(|| t!("ai.composer.searchContext"), window, cx);
        let subscriptions = [
            cx.subscribe_in(&input, window, Self::follow_input),
            cx.subscribe_in(&search, window, |composer, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    composer.is_searching = true;
                    cx.notify();
                }
            }),
            cx.observe(assistant, |_, _, cx| cx.notify()),
            cx.observe_global_in::<Language>(window, Self::follow_active_note),
            cx.subscribe_in(
                &context.navigation,
                window,
                |composer, _, _: &NavigationEvent, window, cx| {
                    composer.follow_active_note(window, cx);
                },
            ),
        ];
        assistant.update(cx, |assistant, cx| assistant.refresh_index(cx));
        let mut composer = Self {
            context: context.clone(),
            assistant: assistant.clone(),
            input,
            search,
            attached: AttachedContext::default(),
            chips: Vec::new(),
            is_searching: false,
            is_dismissed: false,
            active_note: None,
            _subscriptions: subscriptions,
        };
        composer.follow_active_note(window, cx);
        composer
    }

    fn follow_active_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_note = self
            .context
            .open_path(cx)
            .filter(|path| glyph_core::rel_path::is_markdown_path(path))
            .map(SharedString::from);
        let placeholder = match self.active_note {
            Some(_) => SharedString::default(),
            None => t!("ai.composer.placeholder"),
        };
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
        });
        cx.notify();
    }

    pub fn attached(&self) -> &AttachedContext {
        &self.attached
    }

    pub fn has_text(&self, cx: &App) -> bool {
        !draft::own_text(&self.input.read(cx).content())
            .trim()
            .is_empty()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn is_locked(&self, cx: &App) -> bool {
        self.assistant.read(cx).is_awaiting_reply()
    }

    pub fn add_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            let content = input.content();
            let kept = content.text().trim_end().len();
            let gap = if kept == 0 { "" } else { " " };
            input.set_selected_range(kept..content.text().len(), cx);
            input.replace(format!("{gap}{text}"), window, cx);
        });
        self.follow_text(window, cx);
    }

    pub fn give_back(&mut self, draft: &InputContent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.input.read(cx).value().is_empty() {
            return;
        }
        self.input.update(cx, |input, cx| {
            input.set_value(draft.clone(), window, cx);
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
        });
        self.follow_text(window, cx);
    }

    pub fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.attached = AttachedContext::default();
        self.clear(window, cx);
        self.focus(window, cx);
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chips.clear();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.close_panel(window, cx);
        cx.emit(ComposerEvent::Edited);
    }

    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.assistant.read(cx).can_ask() || !self.has_text(cx) {
            return;
        }
        let draft = self.input.read(cx).content();
        let index = self.assistant.read(cx).index().clone();
        let text = self
            .attached
            .attach_mentions(&draft::own_text(&draft), &index);
        if text.is_empty() {
            return cx.notify();
        }
        self.clear(window, cx);
        cx.emit(ComposerEvent::Asked { draft, text });
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let is_focused = self.input.focus_handle(cx).is_focused(window);
        let is_streaming = matches!(
            self.assistant.read(cx).conversation().status(),
            ChatStatus::Streaming
        );
        let border = if is_focused {
            colors.border_strong
        } else {
            colors.border_default
        };
        let card = div()
            .relative()
            .flex()
            .flex_col()
            .rounded(theme.radius.r8)
            .bg(colors.bg_primary)
            .children(is_streaming.then_some(Beam))
            .children(self.suggestion(cx))
            .child(self.text_area(window, cx))
            .child(self.bar(cx))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(theme.radius.r8)
                    .border_1()
                    .border_color(border),
            );
        div()
            .flex()
            .flex_col()
            .children(self.commands(cx))
            .children(self.add_panel(window, cx))
            .child(div().pt(px(CARD_GAP)).child(card))
    }
}

pub(super) fn short_name(path: &str) -> SharedString {
    chips::shortened(file_name(path))
}
