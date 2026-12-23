use glyph_core::{
    dates::localized::{DateStyle, format_localized},
    dates::{DateDisplayFormat, format_date},
    rel_path::display_name_from_path,
};
use gpui::{
    Anchor, Context, FontWeight, IntoElement, SharedString, anchored, deferred, div, prelude::*, px,
};

use super::{
    sizes::Sizes,
    tray::{Unfolding, YearTray},
    year_data::Year,
};
use crate::{
    app::settings,
    i18n::app_language,
    t,
    theme::ActiveTheme as _,
    ui::{surface, tabular},
};

const TITLES: usize = 3;
const WIDEST: f32 = 260.;
const LEADING: f32 = 1.4;
const ABOVE: f32 = 8.;
const WINDOW_MARGIN: f32 = 12.;
const COUNT_SEPARATOR: &str = " · ";

impl YearTray {
    pub(super) fn render_preview(
        &self,
        year: &Year,
        sizes: Sizes,
        unfolding: Unfolding,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.is_open() || self.draft().is_some() || unfolding.height < 1. {
            return None;
        }
        let date = self.hovered?;
        let day = year.activity.tray_days.get(&date)?;
        let (column, row) = year.column_and_row(date)?;
        let notes = day.sorted_notes();
        let created = notes.iter().filter(|note| note.is_created).count();
        let edited = notes.len() - created;
        let counts: Vec<String> = [
            (created > 0).then(|| t!("activity.createdCount", count = created)),
            (edited > 0).then(|| t!("activity.editedCount", count = edited)),
        ]
        .into_iter()
        .flatten()
        .map(String::from)
        .collect();
        let label = match settings(cx).ui.date_display_format {
            DateDisplayFormat::Friendly => format_localized(date, app_language(), DateStyle::Full),
            format => format_date(date, format),
        };
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let titles = notes.iter().take(TITLES).map(|note| {
            let name = display_name_from_path(&note.note_path).to_owned();
            div().truncate().child(SharedString::from(name))
        });
        let more = notes.len().saturating_sub(TITLES);
        let quiet = |text: SharedString| div().text_color(colors.text_tertiary).child(text);
        let card = surface(cx)
            .debug_selector(|| "year-preview".into())
            .max_w(px(WIDEST))
            .px(px(10.))
            .py(px(8.))
            .rounded(theme.radius.md)
            .text_size(text.xs)
            .line_height((text.xs * LEADING).floor())
            .font_features(tabular())
            .font_weight(FontWeight::NORMAL)
            .child(div().font_weight(FontWeight::MEDIUM).child(label))
            .child(quiet(counts.join(COUNT_SEPARATOR).into()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .my(px(6.))
                    .text_color(colors.text_secondary)
                    .children(titles)
                    .when(more > 0, |list| {
                        list.child(quiet(t!("activity.moreNotes", count = more)))
                    }),
            )
            .child(quiet(t!("activity.selectDayHint")));
        let at = self.grid_origin.get();
        let x = at.x + px(column as f32 * sizes.pitch + sizes.cell / 2.);
        let y = at.y + px(row as f32 * sizes.pitch - ABOVE);
        Some(
            deferred(
                anchored()
                    .position(gpui::point(x, y))
                    .anchor(Anchor::BottomCenter)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(card),
            )
            .with_priority(1),
        )
    }
}
