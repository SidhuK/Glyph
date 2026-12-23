use glyph_core::settings::SettingsTab;
use gpui::{
    App, Context, FontWeight, Hsla, IntoElement, Pixels, Render, SharedString, Window, canvas, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement as _;

use super::{dialog::SettingsDialog, nav::NAV_WIDTH, pane::Rows};
use crate::{
    assets::IconName,
    i18n::AppText,
    t,
    theme::ActiveTheme as _,
    ui::{IconButton, SheetFrame, follows_focus},
};

const WIDTH: f32 = 880.;
const HEIGHT: f32 = 620.;
const COLUMN: f32 = 720.;
const GUTTER: f32 = 28.;
const TOP_FADE: f32 = 12.;
const BOTTOM_FADE: f32 = 24.;

fn width(window: &Window) -> Pixels {
    px(WIDTH).min(window.viewport_size().width - px(64.))
}

pub(super) fn column_width(window: &Window) -> Pixels {
    (width(window) - px(NAV_WIDTH + 2. * GUTTER)).min(px(COLUMN))
}

pub(super) fn frame(window: &Window) -> SheetFrame {
    SheetFrame::new(width(window)).closes_on_escape()
}

fn summary(rows: &Rows) -> Option<SharedString> {
    let filter = rows.filter.as_ref()?;
    let count = filter.pane_matches(rows.tab).len();
    if count > 0 {
        return Some(t!(
            "settings.general:nav.searchResults",
            count = count,
            query = filter.tokens.join(" ")
        ));
    }
    let is_empty = filter.matches.is_empty();
    is_empty.then(|| t!("settings.general:nav.searchEmpty"))
}

fn fade(height: f32, angle: f32, color: Hsla) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(height))
        .bg(linear_gradient(
            angle,
            linear_color_stop(color.opacity(0.), 0.),
            linear_color_stop(color, 1.),
        ))
}

impl SettingsDialog {
    fn header(&self, tab: SettingsTab, cx: &App) -> impl IntoElement + use<> {
        let summary = summary(self.rows.read(cx));
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .w_full()
            .max_w(px(COLUMN))
            .mx_auto()
            .items_baseline()
            .gap(px(10.))
            .child(
                div()
                    .text_size(theme.scale.text.xl)
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(theme.scale.leading(theme.scale.text.xl, 1.2))
                    .text_color(theme.colors.text_primary)
                    .child(tab.label(&AppText)),
            )
            .children(summary.map(|summary| {
                div()
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_tertiary)
                    .child(summary)
            }))
    }

    fn panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = self.pane_view(window, cx);
        let header = self.header(self.active_tab(cx), cx);
        let follower = self.reveal.is_some().then(|| {
            let dialog = cx.entity().downgrade();
            canvas(
                |_, _, _| {},
                move |_, _, window, cx| {
                    window.defer(cx, move |_, cx| {
                        if let Some(dialog) = dialog.upgrade() {
                            dialog.update(cx, |dialog, cx| dialog.follow_reveal(cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        let (surface, radius) = (cx.theme().colors.bg_primary, cx.theme().radius.xl);
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .id("settings-panel")
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .px(px(GUTTER))
                    .pt(px(22.))
                    .pb(px(48.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(header)
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .max_w(px(COLUMN))
                            .mx_auto()
                            .child(view),
                    )
                    .children(follower)
                    .child(follows_focus(&self.scroll)),
            )
            .child(fade(TOP_FADE, 0., surface).top_0().right(radius))
            .child(fade(BOTTOM_FADE, 180., surface).bottom_0().right(radius))
            .vertical_scrollbar(&self.scroll)
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = px(HEIGHT).min(window.viewport_size().height - px(96.));
        let nav = self.nav(window, cx);
        let panel = self.panel(window, cx);
        let focus = gpui::Focusable::focus_handle(self, cx);
        let theme = cx.theme();
        div()
            .id("settings-dialog")
            .key_context("SettingsDialog")
            .track_focus(&focus)
            .tab_group()
            .relative()
            .flex()
            .w_full()
            .h(height)
            .overflow_hidden()
            .rounded(theme.radius.xl)
            .bg(theme.colors.bg_primary)
            .text_size(theme.scale.text.base)
            .text_color(theme.colors.text_primary)
            .child(nav)
            .child(panel)
            .child(
                div().absolute().top(px(20.)).right(px(20.)).child(
                    IconButton::new("close-settings", IconName::Cancel01Icon)
                        .size(px(28.))
                        .icon_size(theme.scale.icon.md)
                        .hint(t!("settings.general:nav.closeAriaLabel"))
                        .on_click(cx.listener(|dialog, _, window, cx| dialog.close(window, cx))),
                ),
            )
    }
}
