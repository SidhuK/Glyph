use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::{ShellContext, ShellLayout, chrome::collapsed_reserve, panes::header_band};
use crate::{
    theme::ActiveTheme as _,
    ui::{WindowDrag as _, tabular},
};

const LEFT: f32 = 20.;

#[derive(IntoElement)]
pub struct ListHeader {
    layout: Entity<ShellLayout>,
    title: SharedString,
    count: Option<SharedString>,
    actions: Vec<AnyElement>,
}

impl ListHeader {
    pub fn new(title: impl Into<SharedString>, context: &ShellContext) -> Self {
        Self {
            layout: context.layout.clone(),
            title: title.into(),
            count: None,
            actions: Vec::new(),
        }
    }

    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for ListHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let left = if self.layout.read(cx).sidebar_hidden(window, cx) {
            px(LEFT).max(collapsed_reserve(window, cx))
        } else {
            px(LEFT)
        };
        let theme = cx.theme();
        let (height, top) = header_band(theme);
        div()
            .id("list-header")
            .drags_window()
            .flex()
            .flex_none()
            .h(height)
            .items_center()
            .pt(top)
            .pl(left)
            .pr(px(12.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .text_size(theme.scale.text.md)
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.colors.text_primary)
                            .child(self.title),
                    )
                    .children(self.count.map(|count| {
                        div()
                            .flex_none()
                            .font_features(tabular())
                            .text_color(theme.colors.text_tertiary)
                            .child(count)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.))
                    .children(self.actions),
            )
    }
}
