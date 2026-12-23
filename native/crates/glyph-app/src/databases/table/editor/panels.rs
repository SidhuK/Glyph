use gpui::{
    Anchor, AnyElement, Context, FontWeight, IntoElement, MouseButton, MouseMoveEvent,
    SharedString, anchored, deferred, div, prelude::*, px, relative,
};

use super::{CellEditor, Mode};
use crate::ui::{HoverFill, HoverFilled as _};
use crate::{databases::tag_name::tag_name, t, theme::ActiveTheme as _, ui::FloatingSurface};

const LINKS_WIDTH: f32 = 280.;
const PANEL_WIDTH: (f32, f32) = (180., 320.);
const PANEL_HEIGHT: f32 = 220.;
const LINKS_HEIGHT: f32 = 260.;

pub fn below(content: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .top(relative(1.))
        .mt(px(4.))
        .right_0()
        .child(
            deferred(
                anchored()
                    .anchor(Anchor::TopRight)
                    .snap_to_window_with_margin(px(8.))
                    .child(div().occlude().child(content)),
            )
            .with_priority(1),
        )
        .into_any_element()
}

impl CellEditor {
    pub(super) fn render_suggestions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let suggestions = self.suggestions(cx);
        if suggestions.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let (text, radius) = (theme.scale.text, theme.radius.md);
        let title = match self.mode {
            Mode::Tags => t!("collections.cell.suggestedTags"),
            _ => t!("collections.cell.suggestedValues"),
        };
        let rows = suggestions.into_iter().enumerate().map(|(index, value)| {
            let label = match self.mode {
                Mode::Tags => tag_name(&value).to_owned(),
                _ => value.clone(),
            };
            div()
                .id(index)
                .flex()
                .flex_none()
                .h(px(28.))
                .items_center()
                .px(px(8.))
                .rounded(radius)
                .hover_fill(HoverFill::new(colors.bg_hover, radius))
                .child(div().min_w_0().truncate().child(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |editor, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        match editor.mode.holds_tokens() {
                            true => editor.add(&value, window, cx),
                            false => editor.set_draft(&value, window, cx),
                        }
                    }),
                )
        });
        let rows: Vec<_> = rows.collect();
        let (least, most) = PANEL_WIDTH;
        let panel = FloatingSurface::new()
            .fades_in()
            .p(px(4.))
            .min_w(px(least))
            .max_w(px(most))
            .child(
                div()
                    .pt(px(2.))
                    .px(px(8.))
                    .pb(px(4.))
                    .text_size(text.xs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_secondary)
                    .child(title),
            )
            .child(
                div()
                    .id("suggestions")
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .max_h(px(PANEL_HEIGHT))
                    .overflow_y_scroll()
                    .text_size(text.sm)
                    .text_color(colors.text_primary)
                    .children(rows),
            );
        Some(below(panel))
    }

    pub(super) fn render_links(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.links.options.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let (colors, text, radius) = (theme.colors, theme.scale.text, theme.radius.md);
        let rows = self
            .links
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                div()
                    .id(index)
                    .flex_none()
                    .py(px(5.))
                    .px(px(8.))
                    .rounded(radius)
                    .when(index == self.links.active, |row| row.bg(colors.bg_hover))
                    .child(
                        div()
                            .truncate()
                            .text_size(text.sm)
                            .line_height(relative(1.4))
                            .child(SharedString::from(option.title.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(text.xs)
                            .line_height(relative(1.35))
                            .text_color(colors.text_tertiary)
                            .child(SharedString::from(option.path.clone())),
                    )
                    .on_mouse_move(cx.listener(move |editor, _: &MouseMoveEvent, _, cx| {
                        if editor.links.active != index {
                            editor.links.active = index;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |editor, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            editor.choose_link(index, false, window, cx);
                        }),
                    )
            });
        let rows: Vec<_> = rows.collect();
        let panel = FloatingSurface::new()
            .fades_in()
            .p(px(4.))
            .w(px(LINKS_WIDTH))
            .child(
                div()
                    .id("links")
                    .flex()
                    .flex_col()
                    .max_h(px(LINKS_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows),
            );
        Some(below(panel))
    }
}
