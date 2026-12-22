use std::collections::BTreeMap;

use glyph_core::{api::DatabaseColumn, databases::board::EMPTY_LANE_ID};
use gpui::{AnyElement, App, Hsla, IntoElement, Pixels, SharedString, div, prelude::*, px};

use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, TextColor, Theme, database_value_tone, ring},
    ui::{Icon, Priority, PriorityGlyph, Status, status_color},
};

const STATUS_STROKE: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Status,
    Priority,
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub struct LaneIconSize {
    pub glyph: Pixels,
    pub dot: f32,
    pub margin: f32,
}

impl LaneKind {
    pub fn of(column: &DatabaseColumn) -> Self {
        match column.property_kind.as_deref() {
            Some("status") => Self::Status,
            Some("priority") => Self::Priority,
            _ => Self::Plain,
        }
    }

    pub fn label(self, label: &str) -> SharedString {
        let known = match self {
            Self::Status => Status::from_value(label).map(Status::label),
            Self::Priority => Priority::from_value(label).map(Priority::label),
            Self::Plain => None,
        };
        known.unwrap_or_else(|| label.to_owned().into())
    }

    pub fn tone(
        self,
        lane: &str,
        status_colors: &BTreeMap<String, String>,
        lane_colors: &BTreeMap<String, String>,
        theme: &Theme,
    ) -> Hsla {
        match self {
            Self::Status => status_tone(lane, status_colors, theme),
            Self::Priority => theme.colors.text_tertiary,
            Self::Plain => lane_colors
                .get(lane)
                .and_then(|color| TextColor::from_id(color))
                .map_or_else(
                    || database_value_tone(theme, lane),
                    |color| color.resolve(theme),
                ),
        }
    }

    pub fn icon(self, lane: &str, tone: Hsla, size: LaneIconSize, cx: &App) -> AnyElement {
        if lane == EMPTY_LANE_ID {
            let edge = cx.theme().colors.text_tertiary;
            return dot(size)
                .shadow(vec![ring(1.5, edge).inset()])
                .into_any_element();
        }
        match self {
            Self::Status => status_glyph(lane, tone, size.glyph).into_any_element(),
            Self::Priority => PriorityGlyph::new(Priority::from_value(lane))
                .size(size.glyph)
                .into_any_element(),
            Self::Plain => dot(size).bg(tone).into_any_element(),
        }
    }
}

fn dot(size: LaneIconSize) -> gpui::Div {
    div()
        .flex_none()
        .size(px(size.dot))
        .mx(px(size.margin))
        .rounded_full()
}

pub fn status_tone(value: &str, colors: &BTreeMap<String, String>, theme: &Theme) -> Hsla {
    let built_in = || Status::from_value(value).map(Status::color);
    status_color(value, colors)
        .or_else(built_in)
        .map_or(theme.colors.text_tertiary, |color| color.resolve(theme))
}

pub fn status_glyph(value: &str, tone: Hsla, size: Pixels) -> Icon {
    let icon = Status::from_value(value).map_or(IconName::DashedLineCircleIcon, Status::icon);
    Icon::new(icon).stroke(STATUS_STROKE).size(size).color(tone)
}
