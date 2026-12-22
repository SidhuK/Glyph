use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px, relative};

use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::fade},
    ui::Icon,
};

#[derive(IntoElement)]
pub struct SidebarEmptyState {
    icon: IconName,
    title: SharedString,
    hint: Option<SharedString>,
}

impl SidebarEmptyState {
    pub fn new(icon: IconName, title: impl Into<SharedString>) -> Self {
        Self {
            icon,
            title: title.into(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for SidebarEmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .flex()
            .flex_col()
            .items_center()
            .px(px(20.))
            .py(px(24.))
            .text_center()
            .line_height(relative(1.4))
            .child(
                div()
                    .flex()
                    .size(px(32.))
                    .mb(px(8.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(fade(colors.text_primary, 6.))
                    .text_color(colors.text_tertiary)
                    .child(Icon::new(self.icon).size(theme.scale.icon.lg)),
            )
            .child(
                div()
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_secondary)
                    .child(self.title),
            )
            .children(self.hint.map(|hint| {
                div()
                    .mt(px(2.))
                    .text_size(theme.scale.text.xs)
                    .text_color(colors.text_tertiary)
                    .child(hint)
            }))
    }
}
