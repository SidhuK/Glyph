use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Image, ImageFormat,
    IntoElement, KeyDownEvent, Render, Rgba, Subscription, Window, div, img, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState, Textarea, TextareaState};
use markraft_math::{TypesetOptions, typeset};

use crate::{
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::{Button, ButtonSize, ButtonVariant, FloatingSurface, bare_input},
};

const WIDTH: f32 = 520.;
const PREVIEW_SCALE: f32 = 1.21;

pub enum FormulaEvent {
    Applied(String),
    Deleted,
    Cancelled,
}

enum Source {
    Line(Entity<InputState>),
    Block(Entity<TextareaState>),
}

pub struct FormulaEditor {
    source: Source,
    display: bool,
    _events: Subscription,
}

impl EventEmitter<FormulaEvent> for FormulaEditor {}

impl Focusable for FormulaEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.source {
            Source::Line(input) => input.focus_handle(cx),
            Source::Block(input) => input.focus_handle(cx),
        }
    }
}

impl FormulaEditor {
    pub fn new(tex: String, display: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if display {
            let input = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(4, 8)
                    .default_value(tex)
            });
            let events = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
            Self {
                source: Source::Block(input),
                display,
                _events: events,
            }
        } else {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(tex));
            let events = cx.subscribe(&input, |editor, _, event: &InputEvent, cx| match event {
                InputEvent::PressEnter { .. } => editor.apply(cx),
                _ => cx.notify(),
            });
            Self {
                source: Source::Line(input),
                display,
                _events: events,
            }
        }
    }

    fn tex(&self, cx: &App) -> String {
        match &self.source {
            Source::Line(input) => input.read(cx).value().to_string(),
            Source::Block(input) => input.read(cx).value().to_string(),
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let tex = self.tex(cx);
        cx.emit(if tex.trim().is_empty() {
            FormulaEvent::Deleted
        } else {
            FormulaEvent::Applied(tex)
        });
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if event.keystroke.key == "enter" && (modifiers.platform || modifiers.control) {
            cx.stop_propagation();
            self.apply(cx);
        }
    }

    fn preview(&self, cx: &App) -> (AnyElement, Option<String>) {
        let theme = cx.theme();
        let tex = self.tex(cx);
        let color = Rgba::from(theme.colors.text_primary);
        let options = TypesetOptions {
            display: self.display,
            font_size: f32::from(theme.scale.text.base) * PREVIEW_SCALE,
            color: [color.r, color.g, color.b, color.a],
        };
        if tex.trim().is_empty() {
            return (div().into_any_element(), None);
        }
        match typeset(&tex, options) {
            Ok(drawn) => {
                let image = Image::from_bytes(ImageFormat::Svg, drawn.svg.into_bytes());
                let picture = img(Arc::new(image))
                    .flex_none()
                    .w(px(drawn.width))
                    .h(px(drawn.ascent + drawn.descent));
                (picture.into_any_element(), None)
            }
            Err(error) => {
                let source = div()
                    .w_full()
                    .font_family(theme.fonts.mono.clone())
                    .text_color(theme.colors.status_danger_fg)
                    .child(tex);
                (source.into_any_element(), Some(error.to_string()))
            }
        }
    }
}

impl Render for FormulaEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let (preview, error) = self.preview(cx);
        let title = if self.display {
            t!("editor:math.display")
        } else {
            t!("editor:math.inline")
        };
        let focused = self.focus_handle(cx).is_focused(window);
        let border = if focused {
            colors.border_focus
        } else {
            colors.border_default
        };
        let source = match &self.source {
            Source::Line(input) => bare_input(input).into_any_element(),
            Source::Block(input) => Textarea::new(input).appearance(false).into_any_element(),
        };
        let room = window.viewport_size().width - px(24.);
        FloatingSurface::new()
            .fades_in()
            .w(px(WIDTH).min(room))
            .p(px(16.))
            .bg(mix(colors.bg_primary, 98., colors.bg_secondary))
            .child(
                div()
                    .on_key_down(cx.listener(Self::key))
                    .child(div().font_weight(gpui::FontWeight::MEDIUM).child(title))
                    .child(
                        div()
                            .mt(px(4.))
                            .text_color(colors.text_secondary)
                            .child(t!("editor:math.description")),
                    )
                    .child(
                        div()
                            .mt(px(12.))
                            .min_h(px(44.))
                            .flex()
                            .items_center()
                            .px(px(if self.display { 0. } else { 12. }))
                            .border_1()
                            .border_color(border)
                            .rounded(theme.radius.md)
                            .bg(colors.bg_secondary)
                            .font_family(theme.fonts.mono.clone())
                            .text_size(theme.scale.text.base)
                            .child(source),
                    )
                    .child(
                        div()
                            .id("formula-preview")
                            .flex()
                            .mt(px(12.))
                            .min_h(px(52.))
                            .p(px(12.))
                            .items_center()
                            .justify_center()
                            .overflow_x_scroll()
                            .rounded(theme.radius.md)
                            .bg(crate::theme::color::fade(colors.bg_secondary, 72.))
                            .child(preview),
                    )
                    .children(error.map(|error| {
                        div()
                            .mt(px(8.))
                            .text_color(colors.status_danger_fg)
                            .child(error)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .mt(px(16.))
                            .child(
                                Button::new("delete-formula", t!("editor:math.delete"))
                                    .variant(ButtonVariant::Destructive)
                                    .size(ButtonSize::Small)
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        cx.emit(FormulaEvent::Deleted);
                                    })),
                            )
                            .child(div().flex_1())
                            .child(
                                Button::new("cancel-formula", t!("editor:math.cancel"))
                                    .variant(ButtonVariant::Quiet)
                                    .size(ButtonSize::Small)
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        cx.emit(FormulaEvent::Cancelled);
                                    })),
                            )
                            .child(
                                Button::new("apply-formula", t!("editor:math.apply"))
                                    .size(ButtonSize::Small)
                                    .on_click(cx.listener(|editor, _, _, cx| editor.apply(cx))),
                            ),
                    ),
            )
    }
}
