use std::ops::Range;

use chrono::Datelike as _;
use glyph_core::{
    activity::CalendarDayTone,
    api::{CalendarDateNote, CalendarNoteKind},
    dates::{iso_date, month_grid::midweek_of, periods::PeriodKind},
};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, PathBuilder, SharedString, Window, canvas, div,
    point, prelude::*, px, uniform_list,
};

use super::{grid::WEEK_COLUMN, view::Calendar};
use crate::{
    assets::IconName,
    i18n::{DateStyle, format_date},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{Icon, Pressable, tabular},
};

const ROW: f32 = 26.;
const CARET: (f32, f32) = (12., 6.);
const DRAWER_FILL: f32 = 5.;

impl Calendar {
    pub(super) fn render_drawer(
        &self,
        column: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let fill = fade(theme.colors.text_primary, DRAWER_FILL);
        let caret = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let middle = bounds.center().x;
                let bottom = bounds.bottom();
                let mut path = PathBuilder::fill();
                path.move_to(point(middle, bounds.top()));
                path.line_to(point(middle + px(CARET.0 / 2.), bottom));
                path.line_to(point(middle - px(CARET.0 / 2.), bottom));
                path.close();
                match path.build() {
                    Ok(path) => window.paint_path(path, fill),
                    Err(error) => tracing::warn!(%error, "the calendar caret could not be drawn"),
                }
            },
        )
        .size_full();
        let mut cells: [_; 7] = std::array::from_fn(|_| div().flex_1().h_full());
        cells[column] = div().flex_1().h_full().child(caret);
        div()
            .flex()
            .flex_col()
            .pb(px(4.))
            .child(
                div()
                    .flex()
                    .h(px(CARET.1))
                    .child(div().flex_none().w(px(WEEK_COLUMN)))
                    .children(cells),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(px(8.))
                    .px(px(4.))
                    .pb(px(6.))
                    .rounded(theme.radius.lg)
                    .bg(fill)
                    .child(self.render_summary_header(cx))
                    .child(self.render_daily_row(cx))
                    .child(self.render_other_notes(cx)),
            )
    }

    fn render_summary_header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let selected = self.selected;
        let title: SharedString = match selected == self.today {
            true => t!("calendar.today"),
            false => format_date(selected, DateStyle::WeekdayShortDay).into(),
        };
        let week = midweek_of(selected, self.week_start()).iso_week().week();
        let pill = self.has_notes_for(PeriodKind::Week, cx).then(|| {
            Pressable::new("summary-week")
                .selector("summary-week")
                .gap(px(1.))
                .h(px(18.))
                .pl(px(7.))
                .pr(px(3.))
                .rounded_full()
                .border_1()
                .border_color(colors.border_default)
                .text_size(theme.scale.text.xs2)
                .font_weight(FontWeight::MEDIUM)
                .font_features(tabular())
                .text_color(colors.text_secondary)
                .hover_fill(colors.bg_hover)
                .hover_ink(colors.text_primary)
                .hint(t!("calendar.openWeeklyNoteForWeek", week = week))
                .on_click(cx.listener(move |calendar, _, window, cx| {
                    calendar.open_week(selected, window, cx);
                }))
                .child(t!("calendar.weekNumber", week = week))
                .child(Icon::new(IconName::ArrowRight01Icon).size(theme.scale.icon.xs))
        });
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .pt_0()
            .pl(px(8.))
            .pr(px(2.))
            .pb(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.xs)
                    .line_height(theme.scale.leading(theme.scale.text.xs, 1.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .children(pill)
    }

    fn render_message(&self, message: SharedString, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .py(px(3.))
            .px(px(6.))
            .text_size(theme.scale.text.xs)
            .line_height(theme.scale.leading(theme.scale.text.xs, 1.35))
            .text_color(theme.colors.text_tertiary)
            .child(message)
            .into_any_element()
    }

    fn row(&self, id: SharedString, cx: &Context<Self>) -> Pressable {
        let theme = cx.theme();
        Pressable::new(id)
            .gap(px(8.))
            .w_full()
            .h(px(ROW))
            .px(px(8.))
            .rounded(theme.radius.r7)
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_primary)
            .hover_fill(theme.colors.bg_hover)
    }

    fn render_daily_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        if self.folder(cx).is_none() {
            return div()
                .id("no-daily-folder")
                .h(px(ROW))
                .px(px(6.))
                .truncate()
                .text_size(theme.scale.text.xs)
                .line_height(px(ROW))
                .text_color(colors.text_tertiary)
                .child(t!("calendar.dailyNotesNotConfigured"))
                .into_any_element();
        }
        let selected = self.selected;
        let notes = self.loaded.notes(selected);
        let title = notes
            .and_then(|notes| notes.as_ref().ok())
            .and_then(|notes| {
                let daily = |kinds: &[CalendarNoteKind]| kinds.contains(&CalendarNoteKind::Daily);
                notes.iter().find(|note| daily(&note.kinds))
            })
            .map(|note| SharedString::from(note.title.clone()));
        let is_known = self.loaded.tone(selected) == Some(CalendarDayTone::Daily);
        let title = title.or_else(|| is_known.then(|| iso_date(selected).into()));
        let accent = colors.interactive_accent;
        let icon_box = div()
            .flex()
            .flex_none()
            .size(px(16.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.sm);
        let size = theme.scale.icon.xs;
        let row = self.row("daily-note".into(), cx).selector("daily-note");
        let row = match title {
            Some(title) => row
                .child(
                    icon_box
                        .bg(fade(accent, 16.))
                        .text_color(accent)
                        .child(Icon::new(IconName::Calendar03Icon).size(size)),
                )
                .label(title.clone())
                .child(div().flex_1().min_w_0().truncate().child(title)),
            None => row
                .text_color(colors.text_secondary)
                .child(icon_box.child(Icon::new(IconName::PlusSignIcon).size(size)))
                .text(t!("calendar.createDailyNote")),
        };
        row.on_click(cx.listener(move |calendar, _, window, cx| {
            calendar.open_period(PeriodKind::Day, selected, window, cx);
        }))
        .into_any_element()
    }

    fn daily_index(&self, notes: &[CalendarDateNote], cx: &Context<Self>) -> Option<usize> {
        self.folder(cx)?;
        let daily = |note: &CalendarDateNote| note.kinds.contains(&CalendarNoteKind::Daily);
        notes.iter().position(daily)
    }

    fn render_note_row(&self, note: &CalendarDateNote, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let icon = Icon::new(IconName::NoteIcon)
            .size(theme.scale.icon.xs)
            .color(theme.colors.text_secondary);
        let path = SharedString::from(note.path.clone());
        self.row(path.clone(), cx)
            .selector(format!("day-note-{path}"))
            .hint(path.clone())
            .label(note.title.clone())
            .on_click(cx.listener(move |calendar, _, _, cx| {
                calendar.open_note(path.clone(), cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .size(px(16.))
                    .items_center()
                    .justify_center()
                    .child(icon),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(note.title.clone())),
            )
            .into_any_element()
    }

    fn render_note_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(Ok(notes)) = self.loaded.notes(self.selected) else {
            return Vec::new();
        };
        let daily = self.daily_index(notes, cx).unwrap_or(notes.len());
        range
            .filter_map(|row| notes.get(if row < daily { row } else { row + 1 }))
            .map(|note| self.render_note_row(note, cx))
            .collect()
    }

    fn render_other_notes(&self, cx: &mut Context<Self>) -> AnyElement {
        let height = px(ROW * 2.);
        let message = match self.loaded.notes(self.selected) {
            None => t!("calendar.loading"),
            Some(Err(error)) => t!("calendar.loadFailed", message = error),
            Some(Ok(notes)) => {
                let daily = usize::from(self.daily_index(notes, cx).is_some());
                let count = notes.len() - daily;
                if count > 0 {
                    let id = format!("day-notes-{}", iso_date(self.selected));
                    let rows = cx.processor(Self::render_note_rows);
                    return uniform_list(SharedString::from(id), count, rows)
                        .h(height)
                        .into_any_element();
                }
                t!("calendar.noOtherNotes")
            }
        };
        div()
            .h(height)
            .child(self.render_message(message, cx))
            .into_any_element()
    }
}
