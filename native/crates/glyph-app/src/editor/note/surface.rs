use gpui::{Pixels, px};

const TEXT_TOP: Pixels = px(18.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Pane,
    Embedded,
    Window,
    Draft,
    Inline,
    Chat,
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
        matches!(self, Self::Inline | Self::Chat)
    }

    pub fn trailing(self) -> Pixels {
        match self {
            Self::Pane | Self::Embedded | Self::Window => px(40.),
            Self::Draft | Self::Inline | Self::Chat => px(0.),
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
            Self::Inline | Self::Chat => px(0.),
        }
    }

    pub fn lead_out(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane | Self::Window => height * 0.5,
            Self::Embedded | Self::Draft => px(12.),
            Self::Inline | Self::Chat => px(0.),
        }
    }
}
