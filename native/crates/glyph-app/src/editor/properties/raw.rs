use gpui::{
    AppContext as _, Context, Entity, KeyDownEvent, Subscription, Window, div, prelude::*, px,
    relative,
};
use gpui_component::input::{InputEvent, Textarea, TextareaState};

use super::panel::{PropertiesEvent, PropertiesPanel};
use crate::theme::ActiveTheme as _;

const LEAST_ROWS: usize = 6;
const MOST_ROWS: usize = 200;

pub struct RawText {
    state: Entity<TextareaState>,
    _events: Subscription,
}

impl PropertiesPanel {
    fn open_raw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextareaState> {
        if let Some(raw) = &self.raw {
            return raw.state.clone();
        }
        let text = self
            .block
            .trim_end_matches(['\r', '\n'])
            .replace("\r\n", "\n");
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(LEAST_ROWS, MOST_ROWS)
                .placeholder("---\ntitle: Untitled\n---")
                .default_value(text)
        });
        let events = cx.subscribe(&state, |panel, _, event: &InputEvent, cx| match event {
            InputEvent::Change => panel.keep_raw(cx),
            InputEvent::Blur => cx.emit(PropertiesEvent::Settled),
            _ => {}
        });
        self.raw = Some(RawText {
            state: state.clone(),
            _events: events,
        });
        state
    }

    pub(super) fn keep_raw(&mut self, cx: &mut Context<Self>) {
        let Some(raw) = &self.raw else {
            return;
        };
        let text = raw.state.read(cx).value().to_string();
        let held = self
            .block
            .trim_end_matches(['\r', '\n'])
            .replace("\r\n", "\n");
        if text != held {
            self.write_raw(&text, cx);
        }
    }

    pub(super) fn raw_text(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.open_raw(window, cx);
        let theme = cx.theme();
        div()
            .w_full()
            .py(px(3.))
            .font_family(theme.fonts.mono.clone())
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.42))
            .text_color(theme.colors.text_primary)
            .capture_key_down(cx.listener(|panel, event: &KeyDownEvent, _, cx| {
                let held = event.keystroke.modifiers;
                if event.keystroke.key == "enter" && (held.platform || held.control) {
                    cx.stop_propagation();
                    panel.keep_raw(cx);
                    cx.emit(PropertiesEvent::Settled);
                }
            }))
            .child(Textarea::new(&state).appearance(false).p_0())
    }
}
