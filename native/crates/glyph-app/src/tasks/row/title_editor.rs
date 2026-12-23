use std::sync::Arc;

use glyph_core::api::TaskRecord;
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, IntoElement, Keystroke,
    Render, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::{
    t,
    tasks::state::Tasks,
    theme::{ActiveTheme as _, color::fade},
    ui::{InputEvent, InputState, bare_input, input_keys},
};

const HEIGHT: f32 = 24.;

pub struct Cancelled;

pub struct TitleEditor {
    tasks: Entity<Tasks>,
    id: SharedString,
    record: Arc<TaskRecord>,
    input: Entity<InputState>,
    sent: Option<String>,
    is_small: bool,
    _changes: [Subscription; 2],
}

impl EventEmitter<Cancelled> for TitleEditor {}

impl TitleEditor {
    pub fn new(
        tasks: &Entity<Tasks>,
        id: SharedString,
        record: Arc<TaskRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = record.title.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        input.update(cx, |input, cx| input.focus(window, cx));
        let changes = [
            cx.subscribe_in(&input, window, |editor, _, event, window, cx| {
                if matches!(event, InputEvent::Blur) {
                    editor.commit(window, cx);
                }
            }),
            input_keys(&input, window, cx, Self::pressed),
        ];
        Self {
            tasks: tasks.clone(),
            is_small: id.starts_with("board:"),
            id,
            record,
            input,
            sent: None,
            _changes: changes,
        }
    }

    pub fn id(&self) -> &SharedString {
        &self.id
    }

    pub fn follow(
        &mut self,
        record: &Arc<TaskRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.record.title != record.title {
            self.sent = None;
            let title = record.title.clone();
            self.input
                .update(cx, |input, cx| input.set_value(title, window, cx));
        }
        self.record = record.clone();
    }

    fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.record.title.clone();
        self.sent = None;
        self.input
            .update(cx, |input, cx| input.set_value(title, window, cx));
    }

    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.input.read(cx).value().trim().to_owned();
        if self.sent.as_ref() == Some(&next) {
            return;
        }
        if next.is_empty() || next == self.record.title.trim() {
            return self.revert(window, cx);
        }
        self.sent = Some(next.clone());
        let record = self.record.clone();
        let saved = self
            .tasks
            .update(cx, |tasks, cx| tasks.set_title(&record, next, window, cx));
        cx.spawn_in(window, async move |editor, cx| {
            if matches!(saved.await, Ok(true)) {
                return;
            }
            let reverted = editor.update_in(cx, |editor, window, cx| editor.revert(window, cx));
            if let Err(error) = reverted {
                tracing::debug!(%error, "the title closed before it was saved");
            }
        })
        .detach();
    }

    fn pressed(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key.key.as_str() {
            "enter" => self.commit(window, cx),
            "escape" => {
                self.revert(window, cx);
                cx.emit(Cancelled);
            }
            _ => return false,
        }
        true
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }
}

impl Render for TitleEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.is_focused(window, cx);
        let theme = cx.theme();
        let text = match self.is_small {
            true => theme.scale.text.sm,
            false => theme.scale.text.base,
        };
        div()
            .id("task-title")
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h(px(HEIGHT))
            .line_height(px(HEIGHT))
            .ml(px(-4.))
            .px(px(4.))
            .rounded(theme.radius.sm)
            .when(is_focused, |field| {
                field.bg(fade(theme.colors.bg_primary, 70.))
            })
            .child(
                bare_input(&self.input)
                    .aria_label(t!("tasks.properties.title"))
                    .text_size(text),
            )
    }
}
