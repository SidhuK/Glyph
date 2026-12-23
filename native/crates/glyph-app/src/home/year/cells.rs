use std::{rc::Rc, time::Instant};

use chrono::NaiveDate;
use glyph_core::activity::DaySpan;
use gpui::{
    App, Bounds, Canvas, Context, Hsla, Pixels, Point, Styled as _, Window, canvas, point, px,
    quad, size, transparent_black,
};

use super::{
    sizes::Sizes,
    tray::{Unfolding, YearTray},
    year_data::Year,
};
use crate::{
    home::colors::day_colors,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
};

const FADE_SECONDS: f32 = 0.22;
const UNPICKED_DAY: f32 = 0.32;
const UNPICKED_WEEK: f32 = 0.35;
const RING_GAP: f32 = 1.5;
const HOVER_INK: f32 = 45.;

#[derive(Clone, Copy)]
struct Rings {
    hovered: Option<NaiveDate>,
    focused: Option<NaiveDate>,
    today: NaiveDate,
    hover_color: Hsla,
    focus_color: Hsla,
    today_color: Hsla,
    ground: Hsla,
}

struct Before {
    year: Rc<Year>,
    colors: [Hsla; 5],
    share: f32,
}

struct Picture {
    year: Rc<Year>,
    before: Option<Before>,
    sizes: Sizes,
    colors: [Hsla; 5],
    unfolding: Unfolding,
    picked: Option<DaySpan>,
    rings: Rings,
}

impl Rings {
    fn of(&self, date: NaiveDate) -> Option<(f32, Hsla)> {
        if self.focused == Some(date) {
            Some((3.5, self.focus_color))
        } else if self.today == date {
            Some((2.5, self.today_color))
        } else {
            (self.hovered == Some(date)).then_some((3., self.hover_color))
        }
    }
}

fn square(bounds: Bounds<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    window.paint_quad(quad(
        bounds,
        px(radius),
        color,
        px(0.),
        transparent_black(),
        gpui::BorderStyle::Solid,
    ));
}

impl Picture {
    fn color(&self, level: u8, before: impl FnOnce(&Year) -> Option<u8>) -> Hsla {
        let color = self.colors[usize::from(level)];
        let Some(known) = &self.before else {
            return color;
        };
        let level = before(&known.year).unwrap_or(0);
        mix(color, known.share * 100., known.colors[usize::from(level)])
    }

    fn paint_weeks(&self, origin: Point<Pixels>, window: &mut Window) {
        let shown = 1. - self.unfolding.shown;
        if shown <= 0. {
            return;
        }
        let Sizes { pitch, cell, .. } = self.sizes;
        for (column, week) in self.year.heatmap.weeks.iter().enumerate() {
            let is_dim = self
                .picked
                .is_some_and(|picked| !self.year.has_week_in(column, picked));
            let color = self.color(week.level, |year| {
                Some(year.heatmap.weeks.get(column)?.level)
            });
            let opacity = shown * if is_dim { UNPICKED_WEEK } else { 1. };
            let at = origin + point(px(column as f32 * pitch), px(0.));
            let bounds = Bounds::new(at, size(px(cell), px(cell)));
            square(bounds, self.sizes.radius(), color.opacity(opacity), window);
        }
    }

    fn paint_days(&self, origin: Point<Pixels>, window: &mut Window) {
        let shown = self.unfolding.shown;
        if shown <= 0. {
            return;
        }
        let Sizes { pitch, cell, .. } = self.sizes;
        let radius = self.sizes.radius();
        for (column, week) in self.year.heatmap.weeks.iter().enumerate() {
            for (row, day) in week.days.iter().enumerate() {
                let Some(day) = day else {
                    continue;
                };
                let is_dim = self.picked.is_some_and(|picked| !picked.contains(day.date));
                let opacity = shown * if is_dim { UNPICKED_DAY } else { 1. };
                let color = self.color(day.level, |year| Some(year.cell(column, row)?.level));
                let at = origin
                    + point(
                        px(column as f32 * pitch),
                        px(row as f32 * pitch * self.unfolding.height),
                    );
                let bounds = Bounds::new(at, size(px(cell), px(cell)));
                if let Some((width, ink)) = self.rings.of(day.date) {
                    let outer = bounds.dilate(px(width));
                    square(outer, radius + width, ink.opacity(ink.a * opacity), window);
                    let inner = bounds.dilate(px(RING_GAP));
                    square(inner, radius + RING_GAP, self.rings.ground, window);
                }
                square(bounds, radius, color.opacity(opacity), window);
            }
        }
    }
}

fn before(tray: &YearTray, year: &Rc<Year>, cx: &App) -> Option<Before> {
    let (known, folder, start) = tray.before.as_ref()?;
    let share = Instant::now()
        .saturating_duration_since(*start)
        .as_secs_f32()
        / FADE_SECONDS;
    let same_shape = known.heatmap.weeks.len() == year.heatmap.weeks.len();
    (share < 1. && same_shape).then(|| Before {
        year: known.clone(),
        colors: day_colors(folder.as_ref().and_then(|folder| folder.color), cx.theme()),
        share: gpui::ease_out_quint()(share),
    })
}

pub(super) fn paint_cells(
    tray: &YearTray,
    year: &Rc<Year>,
    sizes: Sizes,
    colors: [Hsla; 5],
    unfolding: Unfolding,
    cx: &Context<YearTray>,
) -> Canvas<()> {
    let ink = cx.theme().colors;
    let picture = Picture {
        before: before(tray, year, cx),
        year: year.clone(),
        sizes,
        colors,
        unfolding,
        picked: tray.draft().or(tray.span),
        rings: Rings {
            hovered: tray.hovered,
            focused: None,
            today: year.today,
            hover_color: fade(ink.text_primary, HOVER_INK),
            focus_color: ink.interactive_accent,
            today_color: ink.text_secondary,
            ground: ink.bg_primary,
        },
    };
    let (origin, focus) = (tray.grid_origin.clone(), tray.grid_focus.clone());
    let focused = tray.tab_stop();
    canvas(
        move |bounds, _, _| origin.set(bounds.origin),
        move |bounds, (), window, _| {
            let mut picture = picture;
            if focus.is_focused(window) && window.last_input_was_keyboard() {
                picture.rings.focused = focused;
            }
            if picture.before.is_some() {
                window.request_animation_frame();
            }
            picture.paint_weeks(bounds.origin, window);
            picture.paint_days(bounds.origin, window);
        },
    )
    .size_full()
}
