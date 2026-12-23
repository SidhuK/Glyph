mod calendar;
mod model;
mod natural;

use chrono::NaiveDate;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render, Role,
    SharedString, Window, div, prelude::*, px,
};

pub use model::{is_same_month, month_start, visible_weeks, week_start};
pub use natural::parse_natural_date;

use self::model::{Navigation, PickerFocus, PickerView, Preset, PresetKind, presets};
use super::menu::row::{menu_row_frame, menu_separator, menu_trailing};
use crate::{
    i18n::{DateStyle, current_language, first_weekday, format_date},
    t,
    theme::ActiveTheme as _,
    ui::{HoverFill, HoverFilled as _, Named as _},
};

const WIDTH: f32 = 236.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerEvent {
    Selected(NaiveDate),
    Removed,
}

#[derive(Clone, Copy)]
struct Turned {
    month: NaiveDate,
    forward: bool,
}

pub struct DatePicker {
    value: Option<NaiveDate>,
    today: NaiveDate,
    presets: Vec<Preset>,
    view: PickerView,
    turned: Option<Turned>,
    removable: bool,
    focus: FocusHandle,
}

impl EventEmitter<DatePickerEvent> for DatePicker {}

impl Focusable for DatePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DatePicker {
    pub fn new(value: Option<NaiveDate>, cx: &mut Context<Self>) -> Self {
        let today = chrono::Local::now().date_naive();
        Self {
            value,
            today,
            presets: presets(today, ""),
            view: PickerView {
                focus: PickerFocus::Preset(0),
                month: value.unwrap_or(today),
            },
            turned: None,
            removable: false,
            focus: cx.focus_handle(),
        }
    }

    pub fn removable(mut self) -> Self {
        self.removable = true;
        self
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.presets = presets(self.today, query);
        self.view.focus = PickerFocus::Preset(0);
        cx.notify();
    }

    pub fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = event.keystroke.key.as_str();
        if key == "enter" {
            let date = match self.view.focus {
                PickerFocus::Day(date) => Some(date),
                PickerFocus::Preset(index) => self.presets.get(index).map(|preset| preset.date),
            };
            if let Some(date) = date {
                self.select(date, cx);
            }
            return date.is_some();
        }
        let navigation = Navigation {
            presets: &self.presets,
            selected: self.value,
            today: self.today,
            first_weekday: first_weekday(current_language()),
        };
        let Some(view) = navigation.step(key, self.view) else {
            return false;
        };
        self.look_at(view.month);
        self.view = view;
        cx.notify();
        true
    }

    fn select(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        self.value = Some(date);
        self.look_at(date);
        cx.emit(DatePickerEvent::Selected(date));
        cx.notify();
    }

    fn look_at(&mut self, month: NaiveDate) {
        let (shown, wanted) = (month_start(self.view.month), month_start(month));
        if shown != wanted {
            self.turned = Some(Turned {
                month: wanted,
                forward: wanted > shown,
            });
        }
        self.view.month = month;
    }

    fn focus_on(&mut self, focus: PickerFocus, cx: &mut Context<Self>) {
        if self.view.focus != focus {
            self.view.focus = focus;
            cx.notify();
        }
    }

    fn render_preset(
        &self,
        index: usize,
        preset: Preset,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (label, trailing): (SharedString, _) = match preset.kind {
            PresetKind::Query => (
                format_date(preset.date, DateStyle::WeekdayLongDay).into(),
                DateStyle::Year,
            ),
            PresetKind::Today => (t!("editor:taskDatePicker.today"), DateStyle::WeekdayShort),
            PresetKind::Tomorrow => (
                t!("editor:taskDatePicker.tomorrow"),
                DateStyle::WeekdayShort,
            ),
            PresetKind::NextWeek => (
                t!("editor:taskDatePicker.nextWeek"),
                DateStyle::WeekdayShortDay,
            ),
        };
        let trailing = format_date(preset.date, trailing).into();
        let focus = PickerFocus::Preset(index);
        menu_row_frame(self.view.focus == focus, cx)
            .id(("preset", index))
            .named(Role::Button, label.clone())
            .when(self.view.focus == focus, |row| row.aria_active_descendant())
            .child(div().min_w_0().truncate().child(label))
            .child(menu_trailing(trailing, cx))
            .on_mouse_move(cx.listener(move |picker, _, _, cx| picker.focus_on(focus, cx)))
            .on_click(cx.listener(move |picker, _, _, cx| picker.select(preset.date, cx)))
    }
}

impl Render for DatePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self.presets.clone().into_iter().enumerate().collect();
        let rows: Vec<_> = rows
            .into_iter()
            .map(|(index, preset)| self.render_preset(index, preset, cx).into_any_element())
            .collect();
        let calendar = self.render_calendar(window, cx).into_any_element();
        let theme = cx.theme();
        let (hover, error) = (theme.colors.bg_hover, theme.colors.text_error);
        div()
            .id("date-picker")
            .role(Role::Group)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|picker, event, _, cx| {
                if picker.key_down(event, cx) {
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(2.))
            .w(px(WIDTH))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_primary)
            .child(div().flex().flex_col().children(rows))
            .child(menu_separator(cx).mx(px(4.)))
            .child(calendar)
            .when(self.removable, |picker| {
                picker.child(menu_separator(cx).mx(px(4.))).child(
                    menu_row_frame(false, cx)
                        .id("remove-date")
                        .named(Role::Button, t!("editor:taskDatePicker.remove"))
                        .hover_fill(HoverFill::new(hover, theme.radius.md))
                        .hover(move |style| style.text_color(error))
                        .child(t!("editor:taskDatePicker.remove"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DatePickerEvent::Removed))),
                )
            })
    }
}
