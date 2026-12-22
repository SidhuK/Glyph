use gpui::{
    App, FontWeight, Hsla, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use crate::{
    commands::{self, Command},
    theme::{ActiveTheme as _, color::fade},
};

const KEY_TEXT_RATIO: f32 = 10.5 / 14.;

#[derive(IntoElement)]
pub struct KeyHint {
    keys: Vec<SharedString>,
    ink: Option<Hsla>,
}

impl KeyHint {
    pub fn new(keys: Vec<SharedString>) -> Self {
        Self { keys, ink: None }
    }

    pub fn for_command(command: Command, cx: &App) -> Option<Self> {
        commands::shortcut_for(command, cx).map(|shortcut| Self::new(shortcut.parts()))
    }

    pub fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }
}

impl RenderOnce for KeyHint {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = self.ink.unwrap_or(theme.colors.text_primary);
        let (edge, text) = (fade(ink, 34.), fade(ink, 78.));
        let size = theme.scale.text.base * KEY_TEXT_RATIO;
        div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .children(self.keys.into_iter().map(move |key| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(16.))
                    .h(px(16.))
                    .px(px(3.))
                    .border_1()
                    .border_color(edge)
                    .rounded(px(4.))
                    .text_color(text)
                    .text_size(size)
                    .line_height(size)
                    .font_weight(FontWeight::MEDIUM)
                    .child(key)
            }))
    }
}
