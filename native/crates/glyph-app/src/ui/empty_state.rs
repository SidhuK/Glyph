use gpui::{
    AnyElement, App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::Glyph;
use crate::theme::ActiveTheme as _;

const TEXT_WIDTH: f32 = 320.;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: Option<Glyph>,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<AnyElement>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            title: title.into(),
            description: None,
            action: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .p(theme.scale.px(20.))
            .text_center()
            .children(self.icon.map(|icon| {
                div()
                    .mb(px(6.))
                    .text_color(colors.text_tertiary)
                    .child(icon.size(theme.scale.icon.xl3))
            }))
            .child(
                div()
                    .text_size(theme.scale.text.base)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_primary)
                    .child(self.title),
            )
            .children(self.description.map(|description| {
                div()
                    .max_w(px(TEXT_WIDTH))
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_tertiary)
                    .child(description)
            }))
            .children(self.action.map(|action| div().mt(px(8.)).child(action)))
    }
}
