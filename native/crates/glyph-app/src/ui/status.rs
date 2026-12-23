use gpui::{
    App, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Window, div, prelude::*,
    px,
};

use super::{
    Icon,
    property_value::{custom_label, normalized},
};
use crate::{
    assets::IconName,
    i18n::translate,
    theme::{ActiveTheme as _, TextColor, Theme, tone_text},
};

const STATUS_STROKE: f32 = 1.8;
const VALUE_GLYPH: Pixels = px(12.);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Backlog,
    Todo,
    InProgress,
    InReview,
    Blocked,
    Waiting,
    Done,
    Canceled,
    Archived,
}

impl Status {
    pub const ALL: [Self; 9] = [
        Self::Backlog,
        Self::Todo,
        Self::InProgress,
        Self::InReview,
        Self::Blocked,
        Self::Waiting,
        Self::Done,
        Self::Canceled,
        Self::Archived,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::InReview => "in_review",
            Self::Blocked => "blocked",
            Self::Waiting => "waiting",
            Self::Done => "done",
            Self::Canceled => "canceled",
            Self::Archived => "archived",
        }
    }

    const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Backlog => &["backlog", "icebox", "later", "someday"],
            Self::Todo => &["todo", "to do", "not started", "open", "new", "unstarted"],
            Self::InProgress => &["in progress", "progress", "doing", "wip", "active"],
            Self::InReview => &["in review", "review", "reviewing"],
            Self::Blocked => &["blocked", "stuck"],
            Self::Waiting => &[
                "waiting",
                "pending",
                "submitted",
                "sent",
                "requested",
                "paused",
                "pause",
                "on hold",
                "hold",
                "deferred",
                "awaiting",
                "awaiting approval",
                "waiting for approval",
                "waiting for customer",
                "waiting for support",
            ],
            Self::Done => &[
                "done",
                "finished",
                "complete",
                "completed",
                "resolved",
                "closed",
                "success",
                "successful",
                "approved",
                "published",
                "won",
            ],
            Self::Canceled => &[
                "canceled",
                "cancelled",
                "rejected",
                "failed",
                "failure",
                "error",
                "expired",
                "wont do",
                "won't do",
                "wont fix",
                "won't fix",
                "duplicate",
                "could not reproduce",
                "lost",
            ],
            Self::Archived => &["archived", "archive"],
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        let value = normalized(value);
        Self::ALL
            .into_iter()
            .find(|status| status.aliases().contains(&value.as_str()))
    }

    pub fn label(self) -> SharedString {
        translate(&format!("collections.status.{}", self.id()), None, &[])
    }

    pub const fn icon(self) -> IconName {
        match self {
            Self::Backlog => IconName::DashedLineCircleIcon,
            Self::Todo => IconName::CircleIcon,
            Self::InProgress => IconName::PlayCircleIcon,
            Self::InReview => IconName::ViewIcon,
            Self::Blocked => IconName::UnavailableIcon,
            Self::Waiting => IconName::HourglassIcon,
            Self::Done => IconName::CheckmarkCircle02Icon,
            Self::Canceled => IconName::CancelCircleIcon,
            Self::Archived => IconName::Archive03Icon,
        }
    }

    pub const fn color(self) -> TextColor {
        match self {
            Self::Backlog | Self::Todo | Self::Archived => TextColor::Gray,
            Self::InProgress => TextColor::Blue,
            Self::InReview => TextColor::Yellow,
            Self::Blocked | Self::Canceled => TextColor::Red,
            Self::Waiting => TextColor::Orange,
            Self::Done => TextColor::Green,
        }
    }

    pub fn tone(self, theme: &Theme) -> Hsla {
        self.color().resolve(theme)
    }
}

#[derive(IntoElement)]
pub struct StatusGlyph {
    status: Option<Status>,
    color: Option<TextColor>,
    size: Option<Pixels>,
    is_vivid: bool,
}

impl StatusGlyph {
    pub fn new(status: Option<Status>) -> Self {
        Self {
            status,
            color: None,
            size: None,
            is_vivid: false,
        }
    }

    pub fn color(mut self, color: Option<TextColor>) -> Self {
        self.color = color;
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn vivid(mut self) -> Self {
        self.is_vivid = true;
        self
    }
}

impl RenderOnce for StatusGlyph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tone = self.color.or(self.status.map(Status::color));
        let tone = tone.map_or(theme.colors.text_tertiary, |color| color.resolve(theme));
        Icon::new(
            self.status
                .map_or(IconName::DashedLineCircleIcon, Status::icon),
        )
        .stroke(STATUS_STROKE)
        .size(self.size.unwrap_or(theme.scale.icon.sm))
        .color(match self.is_vivid {
            true => tone,
            false => tone_text(theme, tone),
        })
    }
}

#[derive(IntoElement)]
pub struct StatusValue {
    value: SharedString,
    quiet: bool,
    color: Option<TextColor>,
}

impl StatusValue {
    pub fn new(value: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            quiet: false,
            color: None,
        }
    }

    pub fn color(mut self, color: Option<TextColor>) -> Self {
        self.color = color;
        self
    }

    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
}

impl RenderOnce for StatusValue {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let status = Status::from_value(&self.value);
        let label = status.map_or_else(|| custom_label(&self.value), Status::label);
        let tone = self.color.or(status.map(Status::color));
        let tone = tone.map_or(theme.colors.text_tertiary, |color| color.resolve(theme));
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .text_size(theme.scale.text.sm)
            .text_color(tone_text(theme, tone))
            .child(StatusGlyph::new(status).color(self.color).size(VALUE_GLYPH))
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
    fn statuses_accept_common_spellings() {
        assert_eq!(
            Status::from_value(" In-Progress "),
            Some(Status::InProgress)
        );
        assert_eq!(Status::from_value("not_started"), Some(Status::Todo));
        assert_eq!(Status::from_value("Won't fix"), Some(Status::Canceled));
        assert_eq!(Status::from_value("Shipping"), None);
        for status in Status::ALL {
            assert_eq!(Status::from_value(status.id()), Some(status));
        }
    }
}
