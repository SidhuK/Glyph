use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

use chrono::NaiveDate;
use glyph_core::{
    activity::{DaySpan, HeatmapPeriod},
    dates::month_grid::week_start_for,
    home::HomeActivity,
};
use gpui::{
    Context, EventEmitter, FocusHandle, IntoElement, KeyDownEvent, Pixels, Point, Render, Role,
    SharedString, Size, Window, div, prelude::*, px,
};

use super::{sizes::Sizes, year_data::Year};
use crate::{
    app::day,
    home::{colors::day_colors, render::UNFOLD},
    i18n::app_language,
    t,
    theme::{ActiveTheme as _, TextColor, color::fade, motion::Curve, ring},
    ui::{Named as _, animate, measured},
};

pub(super) const QUICK: std::time::Duration = std::time::Duration::from_millis(140);
const UNFOLD_REACH: f32 = 10.;
const UNFOLD_RING: f32 = 40.;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::home) struct YearFolder {
    pub name: SharedString,
    pub color: Option<TextColor>,
}

pub(in crate::home) enum YearEvent {
    Picked(Option<DaySpan>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drag {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

pub(in crate::home) struct YearTray {
    pub(super) year: Option<Rc<Year>>,
    pub(super) before: Option<(Rc<Year>, Option<YearFolder>, Instant)>,
    pub(super) folder: Option<YearFolder>,
    pub(super) span: Option<DaySpan>,
    pub(super) drag: Option<Drag>,
    pub(super) hovered: Option<NaiveDate>,
    pub(super) focused: Option<NaiveDate>,
    pub(super) requested: HeatmapPeriod,
    pub(super) grid_focus: FocusHandle,
    pub(super) unfold_focus: FocusHandle,
    pub(super) grid_origin: Rc<Cell<Point<Pixels>>>,
    is_open: bool,
    pub(super) size: Size<Pixels>,
}

impl EventEmitter<YearEvent> for YearTray {}

#[derive(Clone, Copy)]
pub(super) struct Unfolding {
    pub height: f32,
    pub shown: f32,
}

impl YearTray {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            year: None,
            before: None,
            folder: None,
            span: None,
            drag: None,
            hovered: None,
            focused: None,
            requested: HeatmapPeriod::TrailingYear,
            grid_focus: cx.focus_handle(),
            unfold_focus: cx.focus_handle(),
            grid_origin: Rc::default(),
            is_open: false,
            size: Size::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn show(
        &mut self,
        activity: Arc<HomeActivity>,
        folder: Option<YearFolder>,
        span: Option<DaySpan>,
        cx: &mut Context<Self>,
    ) {
        self.span = span;
        self.draw(activity, folder, cx);
    }

    pub(super) fn show_period(&mut self, period: HeatmapPeriod, cx: &mut Context<Self>) {
        self.requested = period;
        if let Some(year) = self.year.clone() {
            self.draw(year.activity.clone(), self.folder.clone(), cx);
            self.before = None;
        }
    }

    fn draw(
        &mut self,
        activity: Arc<HomeActivity>,
        folder: Option<YearFolder>,
        cx: &mut Context<Self>,
    ) {
        let today = day(cx).read(cx).today();
        let start = week_start_for(app_language());
        let is_shown = |year: &Rc<Year>| year.shows(&activity, self.requested, today, start);
        if !self.year.as_ref().is_some_and(is_shown) || self.folder != folder {
            let next = Rc::new(Year::new(activity, self.requested, today, start));
            let previous = self.year.replace(next);
            let was = self.folder.take();
            self.before = previous
                .filter(|_| !cx.reduce_motion())
                .map(|year| (year, was, Instant::now()));
            self.folder = folder;
        }
        cx.notify();
    }

    pub(super) fn set_open(&mut self, is_open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = is_open;
        self.hovered = None;
        if !is_open {
            window.focus(&self.unfold_focus, cx);
        }
        cx.notify();
    }

    pub(super) fn draft(&self) -> Option<DaySpan> {
        let drag = self.drag.filter(|drag| drag.from != drag.to)?;
        Some(DaySpan::between(drag.from, drag.to))
    }

    pub(super) fn choose(&mut self, span: DaySpan, cx: &mut Context<Self>) {
        let has_notes = || {
            let year = self.year.as_ref();
            year.is_some_and(|year| year.activity.has_activity_on(span.from))
        };
        if self.span == Some(span) {
            cx.emit(YearEvent::Picked(None));
        } else if !span.is_single_day() || has_notes() {
            cx.emit(YearEvent::Picked(Some(span)));
        }
    }

    fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.is_open && self.span.is_none() {
            cx.stop_propagation();
            self.set_open(false, window, cx);
        }
    }

    fn render_unfold(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let line = ring(1.5, fade(cx.theme().colors.text_primary, UNFOLD_RING)).inset();
        div()
            .id("unfold-year")
            .debug_selector(|| "unfold-year".into())
            .named(Role::Button, t!("home.year.show"))
            .track_focus(&self.unfold_focus.clone().tab_stop(true))
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-UNFOLD_REACH))
            .right(px(-UNFOLD_REACH))
            .rounded(px(UNFOLD_REACH))
            .cursor_pointer()
            .focus_visible(move |style| style.shadow(vec![line]))
            .on_click(cx.listener(|tray, _, window, cx| tray.set_open(true, window, cx)))
    }
}

impl Render for YearTray {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(year) = self.year.clone() {
            self.draw(year.activity.clone(), self.folder.clone(), cx);
        }
        let target = f32::from(u8::from(self.is_open));
        let id = cx.entity_id();
        let unfolding = Unfolding {
            height: animate(
                format!("year-unfold-{id}"),
                target,
                (UNFOLD, Curve::OutQuint),
                window,
                cx,
            ),
            shown: animate(
                format!("year-shown-{id}"),
                target,
                (QUICK, Curve::Ease),
                window,
                cx,
            ),
        };
        let year = self.year.clone().filter(|_| self.size.width > px(0.));
        let content = year.map(|year| {
            let sizes = Sizes::fit(self.size.width.into(), year.heatmap.weeks.len());
            let colors = day_colors(
                self.folder.as_ref().and_then(|folder| folder.color),
                cx.theme(),
            );
            div()
                .child(self.render_head(&year, unfolding, cx))
                .child(self.render_body(&year, sizes, colors, unfolding, window, cx))
                .children(self.render_preview(&year, sizes, unfolding, cx))
        });
        div()
            .id("year-tray")
            .group("year-tray")
            .relative()
            .w_full()
            .pt(px(10.))
            .pb(px(20.))
            .bg(cx.theme().colors.bg_primary)
            .on_key_down(cx.listener(Self::pressed))
            .child(measured(
                self.size,
                |tray: &mut Self, size| tray.size = size,
                cx,
            ))
            .children(content)
            .when(!self.is_open, |tray| tray.child(self.render_unfold(cx)))
    }
}
