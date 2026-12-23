use std::rc::Rc;

use gpui::{
    App, Context, Entity, Focusable as _, IntoElement, KeyDownEvent, MouseButton, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};

use super::{CONTROL_HEIGHT, pill};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::fade, ring},
    ui::{HoverFill, HoverFilled as _, Icon, InputEvent, InputState, bare_input},
};

const NUMBER_WIDTH: f32 = 64.;
const STEPPER_WIDTH: f32 = 14.;
const STEP_HEIGHT: f32 = 10.;
const RING_WIDTH: f32 = 2.;
const RING_PERCENT: f32 = 42.;

pub(in crate::settings) fn text_box(
    input: &Entity<InputState>,
    width: impl Into<gpui::DefiniteLength>,
    disabled: bool,
    window: &Window,
    cx: &App,
) -> gpui::Div {
    let is_focused = input.focus_handle(cx).is_focused(window);
    let fill = pill(cx).fill;
    let theme = cx.theme();
    let accent = fade(theme.colors.interactive_accent, RING_PERCENT);
    div()
        .flex()
        .w(width.into())
        .min_w_0()
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .items_center()
        .rounded(theme.radius.md)
        .bg(fill)
        .when(is_focused, |field| {
            field.shadow(vec![ring(RING_WIDTH, accent)])
        })
        .when(disabled, |field| field.opacity(0.5))
        .child(
            bare_input(input)
                .text_size(theme.scale.text.sm)
                .disabled(disabled),
        )
}

type NumberHandler = Rc<dyn Fn(u32, &mut App)>;

pub(in crate::settings) struct NumberField {
    input: Entity<InputState>,
    range: (u32, u32),
    saved: u32,
    on_change: NumberHandler,
    _events: Subscription,
}

impl NumberField {
    pub fn new(
        value: u32,
        range: (u32, u32),
        on_change: impl Fn(u32, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()));
        let events = cx.subscribe_in(&input, window, |field, _, event, window, cx| match event {
            InputEvent::Change => field.typed(cx),
            InputEvent::Blur | InputEvent::PressEnter { .. } => field.settle(window, cx),
            _ => {}
        });
        Self {
            input,
            range,
            saved: value,
            on_change: Rc::new(on_change),
            _events: events,
        }
    }

    fn draft(&self, cx: &App) -> Option<u32> {
        self.input.read(cx).value().trim().parse().ok()
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let (min, max) = self.range;
        let draft = self.draft(cx).filter(|value| (min..=max).contains(value));
        if let Some(value) = draft {
            self.save(value, cx);
        }
    }

    fn save(&mut self, value: u32, cx: &mut Context<Self>) {
        if self.saved != value {
            self.saved = value;
            (self.on_change)(value, cx);
        }
    }

    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (min, max) = self.range;
        let value = self
            .draft(cx)
            .map_or(self.saved, |value| value.clamp(min, max));
        self.save(value, cx);
        self.write(value, window, cx);
    }

    fn write(&self, value: u32, window: &mut Window, cx: &mut Context<Self>) {
        let text = SharedString::from(value.to_string());
        self.input.update(cx, |input, cx| {
            if input.value() != text {
                input.set_value(text, window, cx);
            }
        });
    }

    fn step(&mut self, is_up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (min, max) = self.range;
        let value = self.draft(cx).unwrap_or(self.saved);
        let next = if is_up {
            value.saturating_add(1)
        } else {
            value.saturating_sub(1)
        };
        let next = next.clamp(min, max);
        self.save(next, cx);
        self.write(next, window, cx);
    }

    fn stepper(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let arrow = |id: &'static str, icon, is_up| {
            div()
                .id(id)
                .flex()
                .w_full()
                .h(px(STEP_HEIGHT))
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .text_color(colors.text_tertiary)
                .hover_fill(HoverFill::new(colors.bg_hover, px(3.)))
                .hover(move |arrow| arrow.text_color(colors.text_primary))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |field, _, window, cx| field.step(is_up, window, cx)))
                .child(Icon::new(icon).size(px(STEP_HEIGHT)))
        };
        div()
            .flex_none()
            .w(px(STEPPER_WIDTH))
            .mr(px(-4.))
            .child(arrow("step-up", IconName::ArrowUp01Icon, true))
            .child(arrow("step-down", IconName::ArrowDown01Icon, false))
    }

    pub fn follow(&mut self, value: u32, window: &mut Window, cx: &mut Context<Self>) {
        let is_focused = self.input.focus_handle(cx).is_focused(window);
        if self.saved != value && !is_focused {
            self.saved = value;
            self.write(value, window, cx);
        }
    }
}

impl Render for NumberField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        text_box(
            &self.input,
            cx.theme().scale.px(NUMBER_WIDTH),
            false,
            window,
            cx,
        )
        .child(self.stepper(cx))
        .capture_key_down(cx.listener(|field, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            if matches!(key, "up" | "down") {
                cx.stop_propagation();
                field.step(key == "up", window, cx);
            }
        }))
    }
}
