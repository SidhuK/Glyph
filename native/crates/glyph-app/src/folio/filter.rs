use glyph_core::settings::FolioDetail;
use gpui::{
    App, Context, Entity, Focusable as _, IntoElement, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::InputState;

use super::pane::FolioPane;
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Icon, IconButton, bare_input, input_keys},
};

const HEIGHT: f32 = 28.;
const CLEAR_SIZE: f32 = 18.;
const SHORTCUT: &str = "⌘F";

pub(super) fn filter_keys(
    filter: &Entity<InputState>,
    window: &Window,
    cx: &mut Context<FolioPane>,
) -> Subscription {
    input_keys(filter, window, cx, |pane, key, window, cx| {
        if key.key != "escape" {
            return false;
        }
        if !pane.filter_text(cx).is_empty() {
            pane.clear_filter(window, cx);
        } else if pane.can_hide_filter(cx) {
            pane.hide_filter(window, cx);
        } else {
            return false;
        }
        true
    })
}

impl FolioPane {
    pub(super) fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter
            .update(cx, |filter, cx| filter.set_value("", window, cx));
        cx.notify();
    }

    fn can_hide_filter(&self, cx: &App) -> bool {
        !self.shows(FolioDetail::FilterField, cx)
    }

    fn hide_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_filter(window, cx);
        self.is_filter_revealed = false;
        self.focus.focus(window, cx);
    }

    pub(super) fn shows_filter(&self, cx: &App) -> bool {
        !self.can_hide_filter(cx) || self.is_filter_revealed || !self.filter_text(cx).is_empty()
    }

    pub(super) fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_filter_revealed |= self.can_hide_filter(cx);
        cx.notify();
        self.filter.update(cx, |filter, cx| {
            filter.focus(window, cx);
            filter.select_all(window, cx);
        });
    }

    pub(super) fn render_filter(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let can_hide = self.can_hide_filter(cx);
        let is_plain = self.filter_text(cx).is_empty() && !can_hide;
        let clear_label = match can_hide {
            true => t!("folio.hideFilter"),
            false => t!("folio.clearFilter"),
        };
        let is_focused = self.filter.focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let (colors, scale) = (theme.colors, theme.scale);
        let trailing = match is_plain {
            true => div()
                .flex_none()
                .text_size(scale.text.xs)
                .text_color(colors.text_secondary)
                .child(SHORTCUT)
                .into_any_element(),
            false => IconButton::new("clear-folio-filter", IconName::Cancel01Icon)
                .size(px(CLEAR_SIZE))
                .icon_size(scale.icon.xs)
                .color(colors.text_tertiary)
                .hint(clear_label)
                .on_click(cx.listener(move |pane, _, window, cx| {
                    if can_hide {
                        return pane.hide_filter(window, cx);
                    }
                    pane.clear_filter(window, cx);
                    pane.focus_filter(window, cx);
                }))
                .into_any_element(),
        };
        div()
            .id("folio-filter")
            .debug_selector(|| "folio-filter".into())
            .flex()
            .flex_none()
            .h(px(HEIGHT))
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .pl(px(13.))
            .pr(px(10.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(match is_focused {
                true => colors.border_focus,
                false => colors.border_default,
            })
            .when(!is_focused, |field| {
                field.hover(move |style| style.border_color(colors.border_strong))
            })
            .bg(colors.bg_primary)
            .cursor_text()
            .child(
                Icon::new(IconName::SearchIcon)
                    .size(scale.icon.sm)
                    .color(colors.text_tertiary),
            )
            .child(bare_input(&self.filter).text_size(scale.text.sm))
            .child(trailing)
    }
}
