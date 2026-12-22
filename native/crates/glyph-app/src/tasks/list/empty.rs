use glyph_core::{
    api::TaskView,
    tasks::{filters::TaskFilters, views::EmptyTasks},
};
use gpui::{Context, FontWeight, IntoElement, div, prelude::*, px};

use crate::{
    assets::IconName,
    i18n::translate,
    t,
    tasks::pane::TasksPane,
    theme::ActiveTheme as _,
    ui::{Button, ButtonSize, ButtonVariant, Icon},
};

const BODY_WIDTH: f32 = 36.;

fn icon_of(empty: EmptyTasks) -> IconName {
    match empty {
        EmptyTasks::Today => IconName::Sun03Icon,
        EmptyTasks::None => IconName::CheckmarkSquare02Icon,
        EmptyTasks::Filtered => IconName::FilterIcon,
        EmptyTasks::Done => IconName::TaskDone01Icon,
    }
}

impl TasksPane {
    fn empty_action(&self, empty: EmptyTasks, cx: &Context<Self>) -> Option<Button> {
        let button = |label| {
            Button::new("empty-action", label)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Small)
        };
        match empty {
            EmptyTasks::Today => {
                let see_all = cx.listener(|pane, _, window, cx| {
                    pane.show_view(TaskView::All, window, cx);
                });
                Some(button(t!("tasks.empty.seeAll")).on_click(see_all))
            }
            EmptyTasks::Filtered => {
                let clear = cx.listener(|pane, _, window, cx| {
                    pane.change_filters(|filters| *filters = TaskFilters::default(), window, cx);
                });
                Some(button(t!("tasks.empty.clearFilters")).on_click(clear))
            }
            EmptyTasks::None | EmptyTasks::Done => None,
        }
    }

    pub(super) fn render_empty(
        &self,
        empty: EmptyTasks,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let copy = |part: &str| translate(&format!("tasks.empty.{empty}.{part}"), None, &[]);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .px(px(16.))
            .pt(px(36.))
            .pb(px(28.))
            .text_center()
            .child(
                div()
                    .flex()
                    .size(px(32.))
                    .mb(px(4.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colors.bg_hover)
                    .child(
                        Icon::new(icon_of(empty))
                            .size(theme.scale.icon.md)
                            .color(colors.text_tertiary),
                    ),
            )
            .child(
                div()
                    .text_size(text.base)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_primary)
                    .child(copy("title")),
            )
            .child(
                div()
                    .max_w(text.sm * (BODY_WIDTH * 0.56))
                    .mb(px(6.))
                    .text_size(text.sm)
                    .line_height(theme.scale.leading(text.sm, 1.45))
                    .text_color(colors.text_secondary)
                    .child(copy("body")),
            )
            .children(self.empty_action(empty, cx))
    }
}
