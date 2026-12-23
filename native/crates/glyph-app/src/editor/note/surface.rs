use gpui::{FontWeight, Pixels, px};

use crate::{
    editor::present::{HeadingLook, Metrics, leading},
    theme::Theme,
};

const TEXT_TOP: Pixels = px(18.);
const CARD_LEADING: f32 = 1.45;
const CARD_HEADING_LEADING: f32 = 1.4;
const CHAT_LEADING: f32 = 1.625;
const CHAT_STEP_LEADING: f32 = 1.5;
const PEEK_LEADING: f32 = 1.6;
const PEEK_SIDE: Pixels = px(20.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Pane,
    Embedded,
    Window,
    Draft,
    Inline,
    Excerpt,
    Chat,
    ChatStep,
    Card,
    Peek,
}

impl Surface {
    pub fn has_ribbon(self) -> bool {
        self == Self::Pane
    }

    pub fn has_front_matter(self) -> bool {
        matches!(self, Self::Pane | Self::Window)
    }

    pub fn shows_own_errors(self) -> bool {
        matches!(self, Self::Window | Self::Draft)
    }

    pub fn fits_content(self) -> bool {
        matches!(
            self,
            Self::Inline | Self::Excerpt | Self::Card | Self::Chat | Self::ChatStep
        )
    }

    pub(super) fn fit(self, metrics: Metrics, theme: &Theme) -> Metrics {
        match self {
            Self::Pane | Self::Embedded | Self::Window | Self::Draft => metrics,
            Self::Inline => metrics.flush(),
            Self::Excerpt => metrics.flush().sized(theme.scale.text.sm, CARD_LEADING),
            Self::Card => {
                let size = theme.scale.text.sm;
                let mut metrics = metrics.flush().sized(size, CARD_LEADING);
                metrics.headings = metrics.headings.map(|_| HeadingLook {
                    size,
                    line_height: leading(size, CARD_HEADING_LEADING),
                    weight: FontWeight::SEMIBOLD,
                    color: theme.colors.text_primary,
                });
                (metrics.heading_above, metrics.heading_below) = (px(10.), px(2.));
                metrics
            }
            Self::Chat => metrics.flush().sized(theme.scale.text.base, CHAT_LEADING),
            Self::ChatStep => metrics
                .flush()
                .sized(theme.scale.text.base, CHAT_STEP_LEADING),
            Self::Peek => {
                let mut metrics = metrics.flush().sized(theme.scale.text.base, PEEK_LEADING);
                (metrics.left, metrics.right) = (PEEK_SIDE, PEEK_SIDE);
                metrics
            }
        }
    }

    pub fn trailing(self) -> Pixels {
        match self {
            Self::Pane | Self::Embedded | Self::Window => px(40.),
            Self::Peek => px(20.),
            Self::Draft
            | Self::Inline
            | Self::Excerpt
            | Self::Card
            | Self::Chat
            | Self::ChatStep => px(0.),
        }
    }

    pub fn panel_top(self, height: Pixels) -> Pixels {
        match self {
            Self::Window => px(0.),
            _ => self.lead_in(height) - TEXT_TOP,
        }
    }

    pub fn lead_in(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane => height * 0.09 + TEXT_TOP,
            Self::Embedded => px(12.),
            Self::Window => px(6.),
            Self::Draft => px(15.),
            Self::Peek => px(18.),
            Self::Inline | Self::Excerpt | Self::Card | Self::Chat | Self::ChatStep => px(0.),
        }
    }

    pub fn lead_out(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane | Self::Window => height * 0.5,
            Self::Embedded | Self::Draft => px(12.),
            Self::Peek => px(40.),
            Self::Inline | Self::Excerpt | Self::Card | Self::Chat | Self::ChatStep => px(0.),
        }
    }
}
