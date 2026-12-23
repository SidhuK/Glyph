use chrono::NaiveDate;
use glyph_core::{
    activity::HeatmapPeriod,
    dates::localized::{DateStyle, format_localized},
};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};

use super::{
    tray::{Unfolding, YearTray},
    year_data::Year,
};
use crate::{
    assets::IconName,
    home::colors::day_colors,
    i18n::app_language,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, tabular},
};

const HEIGHT: f32 = 38.;
const BUTTON: f32 = 26.;
const PERIOD_WIDTH: f32 = 66.;
const DISABLED: f32 = 0.3;

fn period_label(period: HeatmapPeriod) -> SharedString {
    let HeatmapPeriod::Year(year) = period else {
        return t!("activity.pastYear");
    };
    match NaiveDate::from_ymd_opt(year, 1, 1) {
        Some(date) => format_localized(date, app_language(), DateStyle::Year).into(),
        None => year.to_string().into(),
    }
}

impl YearTray {
    fn head_button(
        &self,
        (id, icon, hint): (&'static str, IconName, SharedString),
        is_disabled: bool,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let hovered = day_colors(None, theme)[0];
        let button = div()
            .id(id)
            .debug_selector(move || id.into())
            .group(id)
            .flex()
            .flex_none()
            .items_center()
            .size(px(BUTTON))
            .rounded(theme.radius.r8)
            .hover_fill(HoverFill::new(hovered, theme.radius.r8))
            .text_color(colors.text_secondary)
            .child(Icon::new(icon).size(theme.scale.icon.lg));
        match is_disabled {
            true => button.opacity(DISABLED).into_any_element(),
            false => button
                .cursor_pointer()
                .tab_index(0)
                .inner_focus_ring(cx)
                .role(Role::Button)
                .hover(move |style| style.text_color(colors.text_primary))
                .on_click(cx.listener(move |tray, _: &ClickEvent, window, cx| {
                    act(tray, window, cx);
                }))
                .hinted(hint)
                .into_any_element(),
        }
    }

    fn render_title(&self, year: &Year, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let draft = self.draft();
        let title: SharedString = match (draft, &self.folder) {
            (Some(range), _) => range.label(year.today, app_language()).into(),
            (None, Some(folder)) => folder.name.clone(),
            (None, None) => t!("home.year.title"),
        };
        let summary = draft.is_none().then(|| {
            let notes = t!("home.noteCount", count = year.heatmap.note_count);
            let days = t!("activity.activeDays", count = year.heatmap.active_days);
            t!("home.year.summary", notes = notes, days = days)
        });
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .items_baseline()
            .gap(px(9.))
            .h(px(20.))
            .mt(px(4.))
            .mb(px(14.))
            .line_height(px(20.))
            .child(
                div()
                    .flex_none()
                    .text_size(text.base)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(title),
            )
            .children(summary.map(|summary| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(text.sm)
                    .font_weight(FontWeight::NORMAL)
                    .font_features(tabular())
                    .text_color(colors.text_secondary)
                    .child(summary)
            }))
    }

    fn render_period(&self, year: &Year, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let index = year
            .periods
            .iter()
            .position(|period| *period == year.period);
        let older = index.and_then(|index| year.periods.get(index + 1)).copied();
        let newer = index
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| year.periods.get(index))
            .copied();
        let step = |period: Option<HeatmapPeriod>| {
            move |tray: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                if let Some(period) = period {
                    tray.show_period(period, cx);
                }
            }
        };
        let back = (
            "older-year",
            IconName::ArrowLeft01Icon,
            t!("activity.previousPeriod"),
        );
        let forward = (
            "newer-year",
            IconName::ArrowRight01Icon,
            t!("activity.nextPeriod"),
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .mb(px(10.))
            .child(self.head_button(back, older.is_none(), cx, step(older)))
            .child(
                div()
                    .debug_selector(|| "year-period".into())
                    .min_w(px(PERIOD_WIDTH))
                    .text_center()
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.colors.text_secondary)
                    .child(period_label(year.period)),
            )
            .child(self.head_button(forward, newer.is_none(), cx, step(newer)))
    }

    pub(super) fn render_head(
        &self,
        year: &Year,
        unfolding: Unfolding,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let fold = ("fold-year", IconName::ArrowDown01Icon, t!("home.year.fold"));
        let is_shown = unfolding.height > 0.;
        div()
            .h(px(HEIGHT * unfolding.height))
            .overflow_hidden()
            .opacity(unfolding.shown)
            .when(is_shown, |head| {
                head.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .h(px(HEIGHT))
                        .child(self.render_title(year, cx))
                        .child(self.render_period(year, cx))
                        .child(div().flex_none().mb(px(10.)).child(self.head_button(
                            fold,
                            false,
                            cx,
                            |tray, window, cx| tray.set_open(false, window, cx),
                        ))),
                )
            })
    }
}
