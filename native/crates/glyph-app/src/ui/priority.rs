use gpui::{
    App, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Window, div, prelude::*,
    px, relative,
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
        let glyph = div().relative().flex_none().size(size);
        if self.priority == Some(Priority::Urgent) {
            let mark = theme.colors.bg_primary;
            let stroke = |top: f32, height: f32| {
                div()
                    .absolute()
                    .left(unit * 6.1)
                    .top(unit * top)
                    .w(unit * 1.8)
                    .h(unit * height)
                    .rounded(unit * 0.9)
                    .bg(mark)
            };
            return glyph
                .child(
                    div()
                        .absolute()
                        .left(unit)
                        .top(unit)
                        .size(unit * 12.)
                        .rounded(unit * 3.)
                        .bg(tone),
                )
                .child(stroke(3., 5.5))
                .child(stroke(9.2, 1.8));
        }
        glyph.children(BARS.into_iter().enumerate().map(|(index, (x, height))| {
            div()
                .absolute()
                .left(unit * x)
                .top(unit * (BASELINE - height))
                .w(unit * 2.5)
                .h(unit * height)
                .rounded(unit * 0.75)
                .bg(theme.colors.text_quaternary)
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .h(relative((filled - index as f32).clamp(0., 1.)))
                        .rounded(unit * 0.75)
                        .bg(tone),
                )
        }))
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
