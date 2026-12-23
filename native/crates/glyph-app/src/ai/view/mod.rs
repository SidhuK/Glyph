mod actions;
mod bubble;
mod citations;
mod empty;
mod errors;
mod header;
mod history;
mod markdown;
mod message;
mod selection;
mod state;
mod thread;
mod timeline;

use gpui::{
    AppContext as _, Context, Div, Entity, IntoElement, Pixels, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};

use self::{markdown::Replies, selection::HeldSelection, thread::Thread};
use super::{
    assistant::{Assistant, AssistantEvent, Handout, assistant},
    composer::{Composer, ComposerEvent},
};
use crate::{
    shell::{PanelId, ShellContext},
    theme::ActiveTheme as _,
};

const PAGE_WIDTH: f32 = 1040.;
const ACTION_SIZE: f32 = 32.;
const ACTION_GAP: f32 = 2.;
const ACTION_ICON: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Sidebar,
    Page,
}

pub struct AssistantView {
    context: ShellContext,
    place: Place,
    assistant: Entity<Assistant>,
    composer: Entity<Composer>,
    thread: Thread,
    replies: Replies,
    selection: Option<HeldSelection>,
    action_error: Option<SharedString>,
    is_history_open: bool,
    are_citations_open: bool,
    _subscriptions: [Subscription; 3],
}

impl AssistantView {
    pub fn new(
        context: ShellContext,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let assistant = assistant(&context, cx);
        let composer = cx.new(|cx| Composer::new(&context, &assistant, window, cx));
        let subscriptions = [
            cx.observe_in(&assistant, window, |view, _, _, cx| view.follow_thread(cx)),
            cx.subscribe_in(&assistant, window, |view, _, event, window, cx| {
                view.follow_assistant(event, window, cx);
            }),
            cx.subscribe_in(&composer, window, |view, _, event, _, cx| match event {
                ComposerEvent::Edited => cx.notify(),
                ComposerEvent::Asked { draft, text } => {
                    view.ask(draft.clone(), text.clone(), cx);
                }
                ComposerEvent::Stopped => view.assistant.update(cx, Assistant::stop),
            }),
        ];
        let mut view = Self {
            context,
            place,
            thread: Thread::new(assistant.read(cx).conversation().messages().len()),
            assistant,
            composer,
            replies: Replies::default(),
            selection: None,
            action_error: None,
            is_history_open: false,
            are_citations_open: false,
            _subscriptions: subscriptions,
        };
        view.take_handouts(window, cx);
        view
    }

    fn follow_assistant(
        &mut self,
        event: &AssistantEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AssistantEvent::Handed => self.take_handouts(window, cx),
            AssistantEvent::Opened => {
                self.selection = None;
                self.action_error = None;
                self.are_citations_open = false;
                self.replies.clear();
                self.thread.show_end();
            }
            AssistantEvent::Unsent {
                asker,
                draft,
                error,
            } if *asker == cx.entity_id() => {
                self.action_error.clone_from(error);
                self.composer
                    .update(cx, |composer, cx| composer.give_back(draft, window, cx));
            }
            AssistantEvent::Unsent { .. } => {}
        }
        cx.notify();
    }

    fn take_handouts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.place != Place::Sidebar {
            return;
        }
        let handouts = self
            .assistant
            .update(cx, |assistant, _| assistant.take_handouts());
        if handouts.is_empty() {
            return;
        }
        for handout in handouts {
            match handout {
                Handout::Selection(picked) => {
                    let answered = self.assistant.read(cx).conversation().messages().len();
                    self.selection = Some(HeldSelection { picked, answered });
                }
                Handout::Files(paths) => self
                    .composer
                    .update(cx, |composer, cx| composer.attach_files(&paths, window, cx)),
                Handout::Prompt(prompt) => self
                    .composer
                    .update(cx, |composer, cx| composer.add_text(&prompt, window, cx)),
            }
        }
        let composer = self.composer.clone();
        cx.on_next_frame(window, move |_, window, cx| {
            composer.update(cx, |composer, cx| composer.focus(window, cx));
        });
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.context
            .layout
            .update(cx, |layout, cx| layout.close_panel(PanelId::Assistant, cx));
    }

    fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.start_over(window, cx));
        self.assistant.update(cx, Assistant::start_over);
    }

    fn margin(&self, window: &Window) -> Pixels {
        match self.place {
            Place::Sidebar => px(12.),
            Place::Page => (window.viewport_size().width * 0.04).clamp(px(20.), px(48.)),
        }
    }

    fn column(&self, window: &Window) -> Div {
        div()
            .w_full()
            .px(self.margin(window))
            .when(self.place == Place::Page, |column| {
                column.max_w(px(PAGE_WIDTH)).mx_auto()
            })
    }
}

impl Render for AssistantView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.assistant.read(cx).conversation().messages().is_empty();
        let below = if self.place == Place::Page { 24. } else { 12. };
        div()
            .id("assistant")
            .debug_selector(|| "assistant".into())
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(cx.theme().colors.bg_primary)
            .child(self.header(window, cx))
            .children(self.is_history_open.then(|| self.history(window, cx)))
            .child(if is_empty {
                self.empty_thread(window, cx).into_any_element()
            } else {
                self.thread(window, cx).into_any_element()
            })
            .children(self.errors(window, cx))
            .children(self.selection_card(window, cx))
            .child(
                self.column(window)
                    .flex_none()
                    .pb(px(below))
                    .child(self.composer.clone()),
            )
    }
}
