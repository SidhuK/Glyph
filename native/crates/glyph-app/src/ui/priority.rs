use gpui::{
    App, Bounds, FontWeight, Hsla, IntoElement, PathBuilder, Pixels, RenderOnce, SharedString,
    Window, canvas, div, point, prelude::*, px,
};

use super::{
    animate,
    property_value::{custom_label, normalized},
};
use crate::{
    i18n::translate,
    theme::{
        ActiveTheme as _, TextColor, Theme,
        motion::{BASE, Curve},
        tone_text,
    },
};

const VIEW_BOX: f32 = 14.;
const BASELINE: f32 = 12.5;
const BARS: [(f32, f32); 3] = [(1.5, 5.), (5.75, 8.), (10., 11.)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Priority {
    No,
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Self; 5] = [Self::No, Self::Low, Self::Medium, Self::High, Self::Urgent];

    pub const fn id(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        match normalized(value).as_str() {
            "no" | "none" | "false" => Some(Self::No),
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "urgent" => Some(Self::Urgent),
            _ => None,
        }
    }

    pub fn label(self) -> SharedString {
        translate(&format!("collections.priority.{}", self.id()), None, &[])
    }

    pub const fn color(self) -> Option<TextColor> {
        match self {
            Self::No => None,
            Self::Low => Some(TextColor::Blue),
            Self::Medium => Some(TextColor::Yellow),
            Self::High => Some(TextColor::Orange),
            Self::Urgent => Some(TextColor::Red),
        }
    }

    pub fn tone(self, theme: &Theme) -> Hsla {
        self.color()
            .map_or(theme.colors.text_tertiary, |color| color.resolve(theme))
    }

    const fn level(self) -> usize {
        self as usize
    }
}

struct Shape {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Hsla,
}

impl Shape {
    fn paint(&self, bounds: Bounds<Pixels>, unit: Pixels, window: &mut Window) {
        let at = |x: f32, y: f32| bounds.origin + point(unit * x, unit * y);
        let (left, top) = (self.x, self.y);
        let (right, bottom) = (left + self.width, top + self.height);
        let radius = self.radius.min(self.height / 2.);
        let mut path = PathBuilder::fill();
        path.move_to(at(left + radius, top));
        path.line_to(at(right - radius, top));
        path.curve_to(at(right, top + radius), at(right, top));
        path.line_to(at(right, bottom - radius));
        path.curve_to(at(right - radius, bottom), at(right, bottom));
        path.line_to(at(left + radius, bottom));
        path.curve_to(at(left, bottom - radius), at(left, bottom));
        path.line_to(at(left, top + radius));
        path.curve_to(at(left + radius, top), at(left, top));
        path.close();
        match path.build() {
            Ok(path) => window.paint_path(path, self.color),
            Err(error) => tracing::warn!(%error, "a priority mark could not be drawn"),
        }
    }
}

fn urgent_shapes(tone: Hsla, mark: Hsla) -> Vec<Shape> {
    let stroke = |y: f32, height: f32| Shape {
        x: 6.1,
        y,
        width: 1.8,
        height,
        radius: 0.9,
        color: mark,
    };
    let badge = Shape {
        x: 1.,
        y: 1.,
        width: 12.,
        height: 12.,
        radius: 3.,
        color: tone,
    };
    vec![badge, stroke(3., 5.5), stroke(9.2, 1.81)]
}

fn bar_shapes(filled: f32, tone: Hsla, rest: Hsla) -> Vec<Shape> {
    let bar = |x: f32, height: f32, color: Hsla| Shape {
        x,
        y: BASELINE - height,
        width: 2.5,
        height,
        radius: 0.75,
        color,
    };
    let bars = BARS
        .into_iter()
        .enumerate()
        .flat_map(|(index, (x, height))| {
            let share = (filled - index as f32).clamp(0., 1.);
            let active = (share > 0.).then(|| bar(x, height * share, tone));
            let inactive = (share < 1.).then(|| bar(x, height, rest));
            inactive.into_iter().chain(active)
        });
    bars.collect()
}

#[derive(IntoElement)]
pub struct PriorityGlyph {
    priority: Option<Priority>,
    size: Option<Pixels>,
}

impl PriorityGlyph {
    pub fn new(priority: Option<Priority>) -> Self {
        Self {
            priority,
            size: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for PriorityGlyph {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let level = self.priority.map_or(0, Priority::level) as f32;
        let filled = animate("priority-level", level, (BASE, Curve::Standard), window, cx);
        let theme = cx.theme();
        let size = self.size.unwrap_or(theme.scale.icon.md);
        let unit = size / VIEW_BOX;
        let tone = self
            .priority
            .map_or(theme.colors.text_tertiary, |priority| priority.tone(theme));
        let (mark, rest) = (theme.colors.bg_primary, theme.colors.text_quaternary);
        let shapes = match self.priority {
            Some(Priority::Urgent) => urgent_shapes(tone, mark),
            _ => bar_shapes(filled, tone, rest),
        };
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for shape in &shapes {
                    shape.paint(bounds, unit, window);
                }
            },
        )
        .flex_none()
        .size(size)
    }
}

#[derive(IntoElement)]
pub struct PriorityValue {
    value: SharedString,
    quiet: bool,
}

impl PriorityValue {
    pub fn new(value: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            quiet: false,
        }
    }

    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
}

impl RenderOnce for PriorityValue {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let priority = Priority::from_value(&self.value);
        let label = priority.map_or_else(|| custom_label(&self.value), Priority::label);
        let tone = priority.map_or(theme.colors.text_tertiary, |priority| priority.tone(theme));
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .text_size(theme.scale.text.sm)
            .text_color(tone_text(theme, tone))
            .child(PriorityGlyph::new(priority))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .when(self.quiet, |text| {
                        text.font_weight(FontWeight::NORMAL)
                            .text_color(theme.colors.text_primary)
                    })
                    .child(label),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorities_accept_aliases_and_rank_by_urgency() {
        assert_eq!(Priority::from_value(" MED "), Some(Priority::Medium));
        assert_eq!(Priority::from_value("none"), Some(Priority::No));
        assert_eq!(Priority::from_value("p1"), None);
        assert!(Priority::Urgent > Priority::High);
        assert_eq!(Priority::High.level(), 3);
    }
}
