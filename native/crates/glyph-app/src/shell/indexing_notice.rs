use std::time::Duration;

use glyph_core::{dates::localized::format_count, index::IndexProgress};
use gpui::{
    Animation, AnimationExt as _, App, FontWeight, IntoElement, RenderOnce, SharedString, Window,
    div, prelude::*, px, relative,
};

use crate::{
    app::settings,
    theme::{ActiveTheme as _, color::fade, motion::Curve},
    ui::animate,
};

const WIDTH: f32 = 350.;
const WINDOW_GAP: f32 = 32.;
const DELAY: Duration = Duration::from_secs(1);
const ENTER: Duration = Duration::from_millis(160);
const PENDING: Duration = Duration::from_millis(2200);
const PENDING_WIDTH: f32 = 0.35;
const BAR: Duration = Duration::from_millis(120);

#[derive(IntoElement)]
pub(super) struct IndexingNotice {
    pub progress: Option<IndexProgress>,
}

impl IndexingNotice {
    fn detail(&self, cx: &App) -> SharedString {
        let language = settings(cx).ui.language;
        let count = |count: usize| format_count(count as u64, language);
        match &self.progress {
            Some(progress) if progress.total > 0 => format!(
                "{} of {} notes",
                count(progress.completed),
                count(progress.total)
            )
            .into(),
            _ => "Checking for note changes…".into(),
        }
    }
}

fn pending_position(progress: f32) -> f32 {
    let there = Curve::InOutStrong.sample(1. - (progress * 2. - 1.).abs());
    PENDING_WIDTH * (-0.9 + 3.7 * there)
}

impl RenderOnce for IndexingNotice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let share = self
            .progress
            .as_ref()
            .filter(|progress| progress.total > 0)
            .map(|progress| (progress.completed as f32 / progress.total as f32).min(1.));
        let shown =
            share.map(|share| animate("indexing-bar", share, (BAR, Curve::OutQuint), window, cx));
        let theme = cx.theme();
        let (colors, text) = (&theme.colors, theme.scale.text.sm);
        let bar = div().h_full().rounded_full().bg(colors.status_info_fg);
        let bar = match shown {
            Some(share) => bar.w(relative(share)).into_any_element(),
            None => bar
                .relative()
                .w(relative(PENDING_WIDTH))
                .with_animation(
                    "indexing-pending",
                    Animation::new(PENDING).repeat(),
                    |bar, progress| bar.left(relative(pending_position(progress))),
                )
                .into_any_element(),
        };
        let width = (window.viewport_size().width - px(WINDOW_GAP)).min(px(WIDTH));
        let start = DELAY.as_secs_f32() / (DELAY + ENTER).as_secs_f32();
        let notice = div()
            .w(width)
            .min_h(px(40.))
            .px(px(10.))
            .pt(px(8.))
            .pb(px(9.))
            .rounded(px(14.))
            .bg(colors.toast_fill)
            .shadow_lg()
            .text_size(text)
            .line_height(text * 1.3)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.toast_text)
                            .child("Indexing your space"),
                    )
                    .child(div().text_color(colors.toast_muted).child(self.detail(cx))),
            )
            .child(
                div()
                    .h(px(3.))
                    .mt(px(8.))
                    .overflow_hidden()
                    .rounded_full()
                    .bg(fade(colors.toast_text, 12.))
                    .child(bar),
            )
            .with_animation(
                "indexing-enter",
                Animation::new(DELAY + ENTER),
                move |notice, progress| {
                    notice.opacity(((progress - start) / (1. - start)).clamp(0., 1.))
                },
            );
        div()
            .absolute()
            .top(px(10.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(notice)
    }
}
