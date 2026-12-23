use glyph_core::{dates::localized::format_count, folio::FOLIO_FILE_LIMIT};
use gpui::{
    AnyElement, Context, FocusHandle, Focusable, IntoElement, Render, Role, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use gpui_base::v_virtual_list;
use gpui_component::scroll::ScrollableElement as _;
use std::ops::Range;

use super::{pane::FolioPane, rows::LIST_TOP};
use crate::{
    i18n::{app_language, translate},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::Named as _,
};

const LOAD_AHEAD: usize = 4;
const FILTER_GAP: f32 = 2.;
const SIDE: f32 = 6.;

impl Focusable for FolioPane {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FolioPane {
    fn render_state(&self, text: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .mx(px(12.))
            .my(px(14.))
            .text_size(theme.scale.text.base)
            .line_height(relative(1.4))
            .text_color(theme.colors.text_tertiary)
            .child(text)
            .into_any_element()
    }

    fn render_notice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let list = self.list.read(cx);
        if let Some(error) = list.error() {
            let text = t!("calendar.loadFailed", message = error);
            return Some(self.render_state(text, cx));
        }
        if !self.is_read() {
            return Some(self.render_state(t!("calendar.loading"), cx));
        }
        self.rows.items.items.is_empty().then(|| {
            let is_filtered = !self.rows.items.query.notes.text.is_empty();
            let text = match is_filtered {
                true => t!("folio.emptySearch"),
                false => t!("folio.empty"),
            };
            self.render_state(text, cx)
        })
    }

    fn load_near(&self, shown: &Range<usize>, cx: &mut Context<Self>) {
        let Some(last) = self.rows.last_note() else {
            return;
        };
        if self.rows.items.has_more() && shown.end + LOAD_AHEAD > last {
            self.list.update(cx, |list, cx| list.read_more(cx));
        }
    }

    fn render_rows(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let background = cx.theme().colors.bg_primary;
        let fade = linear_gradient(
            180.,
            linear_color_stop(background, 0.),
            linear_color_stop(fade(background, 0.), 1.),
        );
        let count = self.rows.items.items.len();
        let list = v_virtual_list(
            cx.entity(),
            "folio-rows",
            self.rows.sizes.clone(),
            move |pane, range, window, cx| {
                pane.load_near(&range, cx);
                pane.want_extras(&range, cx);
                range
                    .map(|slot| match slot.checked_sub(1) {
                        Some(index) if index < count => pane.render_row(index, window, cx),
                        _ => div().into_any_element(),
                    })
                    .collect()
            },
        );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list.track_scroll(&self.scroll).size_full())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(LIST_TOP))
                    .bg(fade),
            )
            .vertical_scrollbar(&self.scroll)
    }
}

impl Render for FolioPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(window, cx);
        let body = match self.render_notice(cx) {
            Some(notice) => notice,
            None => self.render_rows(cx).into_any_element(),
        };
        let truncated = self.is_read() && self.rows.items.files.truncated;
        let truncated = truncated.then(|| {
            let count = format_count(u64::from(FOLIO_FILE_LIMIT), app_language());
            let count = [("count", count)];
            self.render_state(translate("shell:folio.filesTruncated", None, &count), cx)
        });
        div()
            .id("folio-pane")
            .key_context("FolioList")
            .named(Role::ListBox, t!("folio.listAria"))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::pressed))
            .flex()
            .flex_col()
            .size_full()
            .child(self.render_header(cx))
            .children(self.shows_filter(cx).then(|| {
                div()
                    .flex_none()
                    .mt(px(-FILTER_GAP))
                    .px(px(SIDE))
                    .child(self.render_filter(window, cx))
            }))
            .children(truncated)
            .child(body)
    }
}
