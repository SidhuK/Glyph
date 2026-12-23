use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render,
    SharedString, Subscription, Window, div, prelude::*,
};
use gpui_component::input::Input;

use crate::ui::{InputEvent, InputState, bare_input};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameFieldEvent {
    Commit(SharedString),
    Cancel,
}

pub struct NameField {
    input: Entity<InputState>,
    label: SharedString,
    is_finished: bool,
    _changes: Subscription,
}

impl EventEmitter<NameFieldEvent> for NameField {}

impl Focusable for NameField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl NameField {
    pub fn new(
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = value.into();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let changes = cx.subscribe(&input, |field, _, event, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } | InputEvent::Blur => field.commit(cx),
            InputEvent::Focus => {}
        });
        Self {
            input,
            label: label.into(),
            is_finished: false,
            _changes: changes,
        }
    }

    pub fn value(&self, cx: &App) -> SharedString {
        self.input.read(cx).value()
    }

    pub fn input(&self) -> Input {
        bare_input(&self.input).aria_label(self.label.clone())
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        if !self.is_finished {
            self.is_finished = true;
            cx.emit(NameFieldEvent::Commit(self.value(cx)));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        cx.stop_propagation();
        self.is_finished = true;
        cx.emit(NameFieldEvent::Cancel);
    }
}

impl Render for NameField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .capture_key_down(cx.listener(Self::on_key))
            .child(self.input())
    }
}
