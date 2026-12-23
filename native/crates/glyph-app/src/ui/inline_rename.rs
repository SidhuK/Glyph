use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Pixels, Render, SharedString, Subscription, Window, deferred, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};

use super::text_field::bare_input;
use crate::{
    t,
    theme::{ActiveTheme as _, color::fade, ring},
};

const SHAKE: Duration = Duration::from_millis(240);
const SHAKE_OFFSETS: [f32; 7] = [0., -4., 4., -2.5, 2.5, -1., 0.];
const UNDERLINE_STRENGTH: f32 = 58.;
const LINE_HEIGHT: f32 = 1.25;
const PADDING: f32 = 2.;
const FORBIDDEN: char = '/';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineRenameEvent {
    Commit(SharedString),
    Cancel,
}

pub struct InlineRename {
    input: Entity<InputState>,
    invalid: bool,
    attempts: usize,
    submitted: bool,
    _changes: Subscription,
}

impl EventEmitter<InlineRenameEvent> for InlineRename {}

impl Focusable for InlineRename {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl InlineRename {
    pub fn new(
        value: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (value, placeholder) = (value.into(), placeholder.into());
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(value)
                .placeholder(placeholder)
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let changes = cx.subscribe(&input, |field, _, event, cx| match event {
            InputEvent::Change => {
                field.invalid = false;
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Blur => field.commit(cx),
            InputEvent::Focus => {}
        });
        Self {
            input,
            invalid: false,
            attempts: 0,
            submitted: false,
            _changes: changes,
        }
    }

    pub fn reopen(&mut self, cx: &mut Context<Self>) {
        self.submitted = false;
        cx.notify();
    }

    pub fn unsent(&self, cx: &App) -> Option<SharedString> {
        let value = self.input.read(cx).value();
        (!self.submitted && !value.contains(FORBIDDEN)).then_some(value)
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        if self.submitted {
            return;
        }
        let value = self.input.read(cx).value();
        if value.contains(FORBIDDEN) {
            self.invalid = true;
            self.attempts += 1;
            return cx.notify();
        }
        self.submitted = true;
        cx.emit(InlineRenameEvent::Commit(value));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.submitted = true;
        cx.emit(InlineRenameEvent::Cancel);
    }

    fn error(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .absolute()
            .top_full()
            .mt(px(4.))
            .left(px(-3.))
            .px(px(8.))
            .py(px(5.))
            .rounded(theme.radius.md)
            .bg(theme.colors.floating_surface_bg)
            .shadow(theme.floating_shadow())
            .text_color(theme.colors.text_error)
            .text_size(theme.scale.text.xs2)
            .whitespace_nowrap()
            .child(t!("fileTree.invalidName"))
    }
}

fn field_height(cx: &App) -> Pixels {
    (cx.theme().scale.text.sm * LINE_HEIGHT).ceil() + px(2. * PADDING)
}

pub fn underlined_rename(input: &Entity<InlineRename>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .relative()
        .flex()
        .flex_1()
        .min_w_0()
        .h(field_height(cx))
        .items_center()
        .child(input.clone())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(-1.))
                .h(px(1.))
                .bg(fade(theme.colors.interactive_accent, UNDERLINE_STRENGTH)),
        )
}

fn shake_offset(progress: f32) -> f32 {
    let position = progress * (SHAKE_OFFSETS.len() - 1) as f32;
    let index = (position as usize).min(SHAKE_OFFSETS.len() - 2);
    let (from, to) = (SHAKE_OFFSETS[index], SHAKE_OFFSETS[index + 1]);
    from + (to - from) * (position - index as f32)
}

impl Render for InlineRename {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = cx.theme().colors.text_error;
        let field = div()
            .id("inline-rename")
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h(field_height(cx))
            .items_center()
            .capture_key_down(cx.listener(|field, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    field.cancel(cx);
                }
            }))
            .when(self.invalid, |field| {
                field.rounded(px(2.)).shadow(vec![ring(1., error).inset()])
            })
            .child(bare_input(&self.input).text_size(cx.theme().scale.text.sm))
            .when(self.invalid, |field| field.child(deferred(self.error(cx))));
        if !self.invalid {
            return field.into_any_element();
        }
        field
            .with_animation(
                ("shake", self.attempts),
                Animation::new(SHAKE),
                |field, progress| field.left(px(shake_offset(progress))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shake_returns_to_rest() {
        assert_eq!(shake_offset(0.), 0.);
        assert_eq!(shake_offset(1.), 0.);
        assert_eq!(shake_offset(1. / 6.), -4.);
    }
}
