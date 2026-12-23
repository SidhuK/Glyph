use glyph_core::ai_chat::CANVAS_COMMAND;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, SharedString, Window, div,
    prelude::*, px, relative,
};
use gpui_base::input::{Enter, Escape, IndentInline, OutdentInline};
use gpui_component::{
    Sizable as _, Size,
    input::{InputEvent, Textarea, TextareaState},
};

use super::{Composer, ComposerEvent, PANEL_GAP, chips, draft};
use crate::{t, theme::ActiveTheme as _, ui::surface};

const MIN_HEIGHT: f32 = 48.;
const MAX_HEIGHT: f32 = 140.;
const SIDE_PADDING: f32 = 13.;
const LEADING: f32 = 1.5;

impl Composer {
    pub(super) fn follow_input(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => self.follow_text(window, cx),
            InputEvent::PressEnter {
                secondary: false,
                shift: false,
            } => {
                if self.offers_canvas(cx) {
                    self.choose_canvas(window, cx);
                } else {
                    self.ask(window, cx);
                }
            }
            InputEvent::PressEnter { .. } => {}
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        }
    }

    pub(super) fn follow_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.input.read(cx).content();
        let shown: Vec<SharedString> = content
            .tokens()
            .iter()
            .map(|span| span.token().id().clone())
            .collect();
        for id in self.chips.iter().filter(|id| !shown.contains(id)) {
            if let Some((kind, path)) = chips::context_of(id) {
                self.attached.detach(kind, path);
            }
        }
        for (kind, path) in shown.iter().filter_map(|id| chips::context_of(id)) {
            self.attached.attach(kind, path);
        }
        self.chips = shown;
        self.is_dismissed = false;
        if let Some(trigger) = draft::add_trigger(&content) {
            self.assistant
                .update(cx, |assistant, cx| assistant.refresh_index(cx));
            if !self.is_searching {
                self.search
                    .update(cx, |search, cx| search.set_value(trigger.query, window, cx));
            }
        }
        cx.emit(ComposerEvent::Edited);
        cx.notify();
    }

    fn offers_canvas(&self, cx: &App) -> bool {
        !self.is_locked(cx) && draft::offers_canvas(&self.input.read(cx).content())
    }

    fn choose_canvas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            let end = input.value().len();
            input.set_selected_range(0..end, cx);
            input.replace(format!("{CANVAS_COMMAND} "), window, cx);
            input.focus(window, cx);
        });
        self.follow_text(window, cx);
    }

    pub(super) fn commands(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.offers_canvas(cx) {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let item = div()
            .id("canvas-command")
            .debug_selector(|| "canvas-command".into())
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(30.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .bg(colors.bg_hover)
            .line_height(relative(1.4))
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_primary)
                    .child(CANVAS_COMMAND),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.xs)
                    .text_color(colors.text_secondary)
                    .child(t!("ai.commands.canvas")),
            )
            .on_click(cx.listener(|composer, _, window, cx| composer.choose_canvas(window, cx)));
        let menu = surface(cx).mb(px(PANEL_GAP)).p(px(4.)).child(item);
        Some(menu.into_any_element())
    }

    pub(super) fn text_area(&self, _: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let size = theme.scale.text.base;
        let entity = cx.entity().downgrade();
        let chip_theme = theme.clone();
        let area = Textarea::new(&self.input)
            .appearance(false)
            .xsmall()
            .px_0()
            .py_0()
            .text_size(size)
            .line_height(theme.scale.leading(size, LEADING))
            .aria_label(t!("ai.composer.message"))
            .readonly(self.is_locked(cx))
            .token(move |token, _, _| chips::chip(token, &chip_theme))
            .on_token_click(move |event, window, cx| {
                let id = event.token().id().clone();
                let removed = entity.update(cx, |composer, cx| {
                    if !composer.is_locked(cx) {
                        composer.remove_context(&id, window, cx);
                    }
                });
                if let Err(error) = removed {
                    tracing::debug!(%error, "the composer closed before its chip was removed");
                }
            });
        let is_empty = self.input.read(cx).value().is_empty();
        let hint = (is_empty && self.active_note.is_none()).then(|| {
            div()
                .absolute()
                .top(px(11.))
                .left(px(SIDE_PADDING))
                .right(px(SIDE_PADDING))
                .text_size(size)
                .line_height(theme.scale.leading(size, LEADING))
                .text_color(theme.colors.text_tertiary)
                .truncate()
                .child(t!("ai.composer.placeholder"))
        });
        div()
            .id("composer-input")
            .debug_selector(|| "composer-input".into())
            .relative()
            .min_h(px(MIN_HEIGHT))
            .max_h(px(MAX_HEIGHT))
            .py(px(11.))
            .px(px(SIDE_PADDING) - Size::XSmall.input_px())
            .cursor_text()
            .capture_action(cx.listener(|composer, _: &IndentInline, window, cx| {
                cx.stop_propagation();
                if composer.offers_canvas(cx) {
                    composer.choose_canvas(window, cx);
                } else if !composer.add_first_suggestion(window, cx) {
                    window.focus_next(cx);
                }
            }))
            .capture_action(cx.listener(|composer, enter: &Enter, window, cx| {
                if !enter.shift && !enter.secondary && composer.add_first_suggestion(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|_, _: &OutdentInline, window, cx| {
                cx.stop_propagation();
                window.focus_prev(cx);
            }))
            .capture_action(cx.listener(|composer, _: &Escape, window, cx| {
                if composer.shows_add_panel(cx) {
                    cx.stop_propagation();
                    composer.close_panel(window, cx);
                }
            }))
            .on_click(cx.listener(|composer, _, window, cx| composer.focus(window, cx)))
            .children(hint)
            .child(area)
    }
}
