use glyph_core::{
    home::MAX_CARD_LINES,
    note_text::preview_lines::{PreviewLine, PreviewLineKind, preview_lines},
};
use gpui::{
    App, FontWeight, IntoElement, SharedString, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};

use super::colors::{card_fill, faint};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, color::fade, ring},
    ui::Icon,
};

const TEXT: f32 = 12.5;
const SPACE: f32 = TEXT * 0.25;
const LEADING: f32 = 19.;
const GAP: f32 = 7.;
const DOT: f32 = 3.5;
const DOT_INK: f32 = 60.;
const CHECK: f32 = 13.;
const CHECK_EDGE: f32 = 1.2;
const CHECK_INK: f32 = 28.;
const TICK: f32 = 9.;
const CUT_FADE: f32 = 30.;

fn check(is_checked: bool, cx: &App) -> impl IntoElement + use<> {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CHECK))
        .mt(px(3.))
        .rounded(px(4.))
        .map(|check| match is_checked {
            true => check.bg(colors.interactive_accent).child(
                Icon::new(IconName::Tick02Icon)
                    .size(px(TICK))
                    .stroke(3.)
                    .color(gpui::white()),
            ),
            false => {
                let edge = ring(CHECK_EDGE, fade(colors.text_primary, CHECK_INK)).inset();
                check.shadow(vec![edge])
            }
        })
}

fn line(line: PreviewLine, cx: &App) -> impl IntoElement + use<> {
    let colors = cx.theme().colors;
    let mark = match line.kind {
        PreviewLineKind::Task { is_checked } => Some(check(is_checked, cx).into_any_element()),
        PreviewLineKind::List => Some(
            div()
                .flex_none()
                .size(px(DOT))
                .mt(px(8.))
                .mx(px(2.))
                .rounded_full()
                .bg(fade(colors.text_secondary, DOT_INK))
                .into_any_element(),
        ),
        _ => None,
    };
    div()
        .flex()
        .flex_none()
        .gap(px(GAP))
        .map(|row| match line.kind {
            PreviewLineKind::Heading => row
                .text_color(colors.text_primary)
                .font_weight(FontWeight::SEMIBOLD),
            PreviewLineKind::Quote => row.italic(),
            _ => row,
        })
        .children(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .mr(px(-SPACE))
                .child(SharedString::from(line.text)),
        )
}

pub(super) fn home_lines(preview: &str, is_cut: bool, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let fill = card_fill(theme);
    let fade = linear_gradient(
        0.,
        linear_color_stop(fill, 0.),
        linear_color_stop(faint(fill), 1.),
    );
    let lines = preview_lines(preview).into_iter().take(MAX_CARD_LINES);
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .mt(px(6.))
        .overflow_hidden()
        .text_size(px(TEXT))
        .line_height(px(LEADING))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.colors.text_secondary)
        .children(lines.map(|shown| line(shown, cx)))
        .when(is_cut, |lines| {
            lines.child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .w_full()
                    .h(px(CUT_FADE))
                    .bg(fade),
            )
        })
}
