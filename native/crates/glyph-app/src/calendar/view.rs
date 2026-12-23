use chrono::{NaiveDate, Weekday};
use glyph_core::{
    api::{Period, SidebarCalendarSettings},
    dates::{
        month_grid::{is_date_in_view, midweek_of, visible_weeks, week_start_for},
        periods::PeriodKind,
    },
    settings::{SidebarCalendarDayClick, SidebarCalendarLayout},
};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};

use super::loading::Loaded;
use crate::{
    app::day,
    i18n::app_language,
    shell::{ShellContext, SpaceEvent},
    ui::{unfold, unfolding},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Sidebar,
    Palette,
}

pub enum CalendarEvent {
    Leaves,
    ShowsMonth,
    Folds(bool),
}

pub struct Calendar {
    pub(super) context: ShellContext,
    pub(super) place: Place,
    pub(super) today: NaiveDate,
    pub(super) anchor: NaiveDate,
    pub(super) selected: NaiveDate,
    pub(super) focused: Option<NaiveDate>,
    pub(super) day_focus: FocusHandle,
    pub(super) loaded: Loaded,
    _changes: [Subscription; 2],
}

impl EventEmitter<CalendarEvent> for Calendar {}

impl Focusable for Calendar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.day_focus.clone()
    }
}

impl Calendar {
    pub fn new(context: &ShellContext, place: Place, cx: &mut Context<Self>) -> Self {
        let day = day(cx).clone();
        let today = day.read(cx).today();
        let changes = [
            cx.observe(&day, |calendar, day, cx| {
                calendar.today = day.read(cx).today();
                cx.notify();
            }),
            cx.subscribe(&context.changes, |calendar, _, event, cx| match event {
                SpaceEvent::Changed(_) | SpaceEvent::Indexed => {
                    calendar.loaded.expire();
                    cx.notify();
                }
            }),
        ];
        Self {
            context: context.clone(),
            place,
            today,
            anchor: today,
            selected: today,
            focused: None,
            day_focus: cx.focus_handle(),
            loaded: Loaded::default(),
            _changes: changes,
        }
    }

    pub(super) fn settings<'a>(&self, cx: &'a App) -> &'a SidebarCalendarSettings {
        &self.context.settings(cx).ui.sidebar_calendar
    }

    pub(super) fn layout(&self, cx: &App) -> SidebarCalendarLayout {
        match self.place {
            Place::Sidebar => self.settings(cx).layout,
            Place::Palette => SidebarCalendarLayout::Month,
        }
    }

    pub(super) fn is_folded(&self, cx: &App) -> bool {
        self.place == Place::Sidebar && self.settings(cx).collapsed
    }

    pub(super) fn shows_summary(&self, cx: &App) -> bool {
        self.place == Place::Palette || self.settings(cx).show_day_summary
    }

    pub(super) fn week_start(&self) -> Weekday {
        week_start_for(app_language())
    }

    pub(super) fn weeks(&self, cx: &App) -> Vec<[NaiveDate; 7]> {
        visible_weeks(self.anchor, self.week_start(), self.layout(cx))
    }

    pub(super) fn is_in_view(&self, date: NaiveDate, cx: &App) -> bool {
        is_date_in_view(date, self.anchor, self.week_start(), self.layout(cx))
    }

    pub(super) fn folder(&self, cx: &App) -> Option<SharedString> {
        let folder = &self.context.settings(cx).daily_notes.folder;
        folder.clone().map(SharedString::from)
    }

    pub(super) fn has_notes_for(&self, kind: PeriodKind, cx: &App) -> bool {
        self.context.settings(cx).daily_notes.is_enabled(kind)
    }

    pub(super) fn show(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        self.anchor = date;
        cx.notify();
    }

    pub(super) fn go_to_today(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.anchor = self.today;
        self.selected = self.today;
        self.focus_on(self.today, window, cx);
    }

    pub(super) fn focus_on(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focused = Some(date);
        if !self.is_in_view(date, cx) {
            self.anchor = date;
        }
        self.day_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn select(&mut self, date: NaiveDate, window: &mut Window, cx: &mut Context<Self>) {
        let was_selected = self.selected == date;
        self.selected = date;
        self.anchor = date;
        self.focus_on(date, window, cx);
        if self.settings(cx).day_click == SidebarCalendarDayClick::Open || was_selected {
            self.open_period(PeriodKind::Day, date, window, cx);
        }
    }

    pub(super) fn open_week(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let midweek = midweek_of(date, self.week_start());
        self.open_period(PeriodKind::Week, midweek, window, cx);
    }

    pub(super) fn open_period(
        &mut self,
        kind: PeriodKind,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(CalendarEvent::Leaves);
        self.context
            .open_period(Period::containing(kind, date), window, cx);
    }

    pub(super) fn open_note(&mut self, path: SharedString, cx: &mut Context<Self>) {
        cx.emit(CalendarEvent::Leaves);
        self.context.open_file(path, cx);
    }
}

impl Render for Calendar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_folded = self.is_folded(cx);
        if !is_folded {
            self.load(cx);
        }
        let shown = unfolding("calendar-grid", !is_folded, window, cx);
        let grid = (shown > 0.).then(|| {
            let grid = self.render_grid(cx).into_any_element();
            match shown < 1. {
                true => unfold("calendar-reveal", shown, grid),
                false => grid,
            }
        });
        div()
            .flex()
            .flex_col()
            .when(self.place == Place::Sidebar, |card| {
                card.mx(px(8.)).pt(px(4.)).px(px(2.)).pb(px(6.))
            })
            .child(self.render_header(window, cx))
            .children(grid)
    }
}
