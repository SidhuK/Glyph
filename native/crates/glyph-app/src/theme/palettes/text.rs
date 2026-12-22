use gpui::{Hsla, SharedString};

use crate::i18n::translate;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextColor {
    Gray,
    Brown,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Red,
}

impl TextColor {
    pub const ALL: [Self; 8] = [
        Self::Gray,
        Self::Brown,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Red,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Brown => "brown",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Red => "red",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.id() == id)
    }

    pub fn label(self) -> SharedString {
        translate(&format!("editor:colors.{}", self.id()), None, &[])
    }

    pub fn resolve(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Gray => colors.text_color_gray,
            Self::Brown => colors.text_color_brown,
            Self::Orange => colors.text_color_orange,
            Self::Yellow => colors.text_color_yellow,
            Self::Green => colors.text_color_green,
            Self::Blue => colors.text_color_blue,
            Self::Purple => colors.text_color_purple,
            Self::Red => colors.text_color_red,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightColor {
    Yellow,
    Blue,
    Green,
    Red,
}

impl HighlightColor {
    pub const ALL: [Self; 4] = [Self::Yellow, Self::Blue, Self::Green, Self::Red];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Red => "red",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.id() == id)
    }

    pub fn resolve(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Yellow => colors.highlight_yellow,
            Self::Blue => colors.highlight_blue,
            Self::Green => colors.highlight_green,
            Self::Red => colors.highlight_red,
        }
    }
}
